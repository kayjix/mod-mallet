// The few questions that start "Fix my Skyrim" (package 5, ADR 0116): what
// Mod Mallet cannot decide by itself and the user can in a moment. They come
// before the run, at most ten however large the setup, in this order:
//
// - the mods that make the most trouble: remove, slim down or keep;
// - the pairs of mods whose places have no clear side, with their pictures;
// - bringing back the game's version where the safe default does not;
// - moving one side of a collision apart, as a question only;
// - paths the generator rated *okay* (never *experimental*, which is never
//   offered, and *good*, which the run takes).
//
// Each answer is carried out inside the run, so the run's journal holds it
// and one button takes it back. Pure but for the functions it is handed, so
// that a script can test it.

import { type ApartQuestion, type ApartSpot, canMoveApart, variantChanges } from "./apart.ts";
import type { Api } from "./api";
import { askedGameVersion, type GameVersionRestore, withGameVersion } from "./game-version.ts";
import type { PairRule } from "./generated/patch-book";
import type { ModTrouble, ObjectRef, RenderedReport } from "./generated/rendered-report";
import { withMoves } from "./moves.ts";
import type { NavmeshProposal } from "./navmesh-automation.ts";
import type { PairArea } from "./pair-areas.ts";
import { type RuleHit, ruleOf } from "./pair-rules.ts";
import { chooseSpot, decisionAt, matchKey, type PatchChoices, spotKey } from "./patch.ts";
import { withOffers } from "./path-repairs.ts";
import type { Cluster } from "./review-clusters";
import type { StageSegment } from "./segments";
import { placeSuggestion } from "./take-suggestions.ts";
import { gradeRank, placesOfMod, pluginMods } from "./trouble.ts";
import { type TakeEvery, takeWay } from "./trouble-run.ts";

/** How many questions a run asks at most. */
export const MAX_QUESTIONS = 10;

/** How many of the questions each kind may take before the rest is shared out. */
const QUOTA = { mod: 3, pair: 4, gameVersion: 1, apart: 1, navmesh: 1 } as const;

/** A pair needs this many places without a clear side to be worth a question. */
const HARD_AT_LEAST = 2;

/** One question. */
export type AutoQuestion =
  | { kind: "mod"; id: string; trouble: ModTrouble }
  | { kind: "pair"; id: string; group: PairArea; hard: number }
  | {
      kind: "game-version";
      id: string;
      cluster: Cluster;
      kept: 0 | 1;
      restores: GameVersionRestore[];
    }
  | { kind: "apart"; id: string; apart: ApartQuestion }
  | { kind: "navmesh"; id: string; proposal: NavmeshProposal };

/** An answer: mods "remove" | "slim" | "keep"; pairs "prefer:<mod>" | "both" | "later"; the rest "yes" | "no". */
export type Answer = string;

/** The answer a question has if the user changes nothing: nothing is done. */
export function defaultAnswer(question: AutoQuestion): Answer {
  switch (question.kind) {
    case "mod":
      return "keep";
    case "pair":
      return "later";
    default:
      return "no";
  }
}

/** What the planner looks at. */
export interface QuestionInput {
  report: RenderedReport;
  /** The pairs of mods and areas of the open places, the largest first. */
  groups: readonly PairArea[];
  /** The rules that already answer pairs: those pairs are not asked again. */
  hits: readonly RuleHit[];
  /** What was measured of the places. */
  survey: ReadonlyMap<string, StageSegment[]>;
  /** The open places, to look for the game's version. */
  clusters: readonly Cluster[];
  /** The collisions that can be moved apart, as the engine proposed. */
  apart: readonly ApartQuestion[];
  /** The generated paths, as proposed. */
  proposals: readonly NavmeshProposal[];
  /** The choices so far, to leave out what is decided. */
  choices: PatchChoices;
  /** The ids of questions the user answered before: not asked again. */
  answered?: ReadonlySet<string>;
}

/** The mods worth a question: the worst graded, worst first. */
function modQuestions(report: RenderedReport): AutoQuestion[] {
  const worst = gradeRank("notable");
  return (report.trouble?.mods ?? [])
    .filter((trouble) => gradeRank(trouble.grade) >= worst)
    .sort((a, b) => gradeRank(b.grade) - gradeRank(a.grade) || b.score - a.score)
    .map((trouble) => ({ kind: "mod", id: `mod:${trouble.mod.id}`, trouble }));
}

/** The pairs with places where the suggestion is not clear, the most such places first. */
function pairQuestions(input: QuestionInput): AutoQuestion[] {
  const ruled = new Set(input.hits.map((hit) => hit.group.key));
  return input.groups
    .filter((group) => !ruled.has(group.key))
    .map((group) => ({
      group,
      hard: group.places.filter(
        (place) => placeSuggestion(place, input.survey.get(place.key)) === null,
      ).length,
    }))
    .filter(({ hard }) => hard >= HARD_AT_LEAST)
    .sort((a, b) => b.hard - a.hard || b.group.places.length - a.group.places.length)
    .map(({ group, hard }) => ({ kind: "pair", id: `pair:${group.key}`, group, hard }));
}

/** The places that have a side to keep and a game's version the safe default does not bring back. */
function gameVersionQuestions(input: QuestionInput): AutoQuestion[] {
  return input.clusters.flatMap((cluster): AutoQuestion[] => {
    const passage = cluster.passage?.passage;
    const side = placeSuggestion(cluster, input.survey.get(cluster.key))?.side;
    if (passage === undefined || side === undefined) {
      return [];
    }
    const restores = askedGameVersion(passage, side);
    return restores.length === 0
      ? []
      : [{ kind: "game-version", id: `game:${cluster.key}`, cluster, kept: side, restores }];
  });
}

/**
 * The questions of a run, at most {@link MAX_QUESTIONS}. Every kind gets its
 * share first (`QUOTA`); room a kind does not use goes to the kinds that
 * have more, pairs first.
 */
export function planQuestions(input: QuestionInput): AutoQuestion[] {
  const skip = (question: AutoQuestion) => input.answered?.has(question.id) === true;
  const pools: Record<keyof typeof QUOTA, AutoQuestion[]> = {
    mod: modQuestions(input.report),
    pair: pairQuestions(input),
    gameVersion: gameVersionQuestions(input),
    apart: input.apart.map((apart) => ({
      kind: "apart" as const,
      id: `apart:${apart.spotKey}`,
      apart,
    })),
    navmesh: input.proposals
      .filter(
        (proposal) =>
          proposal.takes === "ask" && input.choices[proposal.offer.decision.key] == null,
      )
      .map((proposal) => ({
        kind: "navmesh" as const,
        id: `navmesh:${proposal.offer.decision.key}`,
        proposal,
      })),
  };
  for (const name of Object.keys(pools) as (keyof typeof QUOTA)[]) {
    pools[name] = pools[name].filter((question) => !skip(question));
  }
  const taken: Record<keyof typeof QUOTA, AutoQuestion[]> = {
    mod: [],
    pair: [],
    gameVersion: [],
    apart: [],
    navmesh: [],
  };
  for (const name of Object.keys(QUOTA) as (keyof typeof QUOTA)[]) {
    taken[name] = pools[name].slice(0, QUOTA[name]);
  }
  const room = () =>
    MAX_QUESTIONS - Object.values(taken).reduce((sum, each) => sum + each.length, 0);
  for (const name of ["pair", "mod", "navmesh", "gameVersion", "apart"] as const) {
    taken[name] = pools[name].slice(0, taken[name].length + Math.max(0, room()));
  }
  return [
    ...taken.mod,
    ...taken.pair,
    ...taken.gameVersion,
    ...taken.apart,
    ...taken.navmesh,
  ].slice(0, MAX_QUESTIONS);
}

/** The collisions of `clusters` that can be moved apart, to ask the engine about, the largest first. */
export function apartSpotsOf(
  clusters: readonly Cluster[],
  worldOf: (cluster: Cluster) => string | null,
  limit: number,
): ApartSpot[] {
  return clusters
    .filter((cluster) => cluster.spots.some(({ item }) => item.state === "open"))
    .filter((cluster) => canMoveApart(cluster.kind, worldOf(cluster) !== null))
    .sort((a, b) => b.spots.length - a.spots.length)
    .slice(0, limit)
    .flatMap((cluster): ApartSpot[] => {
      const place = worldOf(cluster);
      if (place === null) {
        return [];
      }
      const sides = [0, 1].map((side) => {
        const plugin = cluster.plugins[side as 0 | 1];
        const parts = cluster.spots.flatMap(({ item }) =>
          (item.spot.parts ?? [])
            .filter((part) => part.plugin.toLowerCase() === plugin.toLowerCase())
            .map((part) => part.object),
        );
        return { plugin, parts, extra: [] };
      });
      return [
        {
          key: cluster.key,
          place,
          centre: [cluster.centre[0], cluster.centre[1]],
          kind: cluster.kind,
          sides,
        },
      ];
    });
}

/** What carrying out the answers did, for the run to keep and say. */
export interface AnswersApplied {
  /** The choices after the answers. */
  choices: PatchChoices;
  /** The rules to keep in the patch book: pairs answered for their region. */
  rules: PairRule[];
  /** The mods to remove, to be handed to the mod manager. */
  removes: ModTrouble["mod"][];
  /** How many of each were carried out, for the report. */
  counts: {
    removed: number;
    slimmed: number;
    rules: number;
    restored: number;
    moved: number;
    paths: number;
  };
}

/**
 * Carries out `answers` to `questions`. A pair's answer becomes a rule of
 * its region, which the run applies in its places step (the same function
 * the guided questions call); a mod to slim down is decided the careful way
 * (`takeWay`); a mod to remove is only listed, for the mod manager. Nothing
 * here installs anything.
 */
export async function applyAnswers(
  api: Api,
  input: {
    report: RenderedReport;
    questions: readonly AutoQuestion[];
    answers: Readonly<Record<string, Answer>>;
    choices: PatchChoices;
    clusters: readonly Cluster[];
    survey: ReadonlyMap<string, StageSegment[]>;
    takeEvery: TakeEvery;
  },
): Promise<AnswersApplied> {
  let choices = input.choices;
  const rules: PairRule[] = [];
  const removes: ModTrouble["mod"][] = [];
  const counts = { removed: 0, slimmed: 0, rules: 0, restored: 0, moved: 0, paths: 0 };
  const owner = pluginMods(input.report);
  for (const question of input.questions) {
    const answer = input.answers[question.id] ?? defaultAnswer(question);
    switch (question.kind) {
      case "mod": {
        if (answer === "remove") {
          removes.push(question.trouble.mod);
          counts.removed += 1;
        } else if (answer === "slim") {
          const id = question.trouble.mod.id;
          const plugins = (input.report.loadOrder ?? [])
            .filter((plugin) => plugin.provider?.id === id)
            .map((plugin) => plugin.name);
          const places = placesOfMod(input.clusters, id, owner);
          const way = await takeWay(
            api,
            {
              way: "trim",
              report: input.report,
              plugins,
              places,
              choices,
              survey: input.survey,
            },
            input.takeEvery,
          );
          // A slimming that changed nothing is not counted as done.
          if (way.choices !== choices) {
            counts.slimmed += 1;
          }
          choices = way.choices;
        }
        break;
      }
      case "pair": {
        // Only a clear answer makes a rule; anything else (later, unknown) is skipped.
        const prefer = answer === "both" ? null : preferredBy(answer);
        if (answer !== "both" && prefer === null) {
          break;
        }
        rules.push(ruleOf(question.group, prefer));
        counts.rules += 1;
        break;
      }
      case "game-version":
        if (answer === "yes") {
          choices = withGameVersion(choices, question.restores);
          counts.restored += question.restores.length;
        }
        break;
      case "apart":
        if (answer === "yes") {
          choices = keepBothAtMoved(
            withMoves(choices, variantChanges(question.apart.best)),
            input.clusters,
            variantChanges(question.apart.best),
          );
          counts.moved += question.apart.best.moves.length;
        }
        break;
      case "navmesh":
        if (answer === "yes") {
          choices = withOffers(choices, [question.proposal.offer]);
          counts.paths += 1;
        }
        break;
    }
  }
  return { choices, rules, removes, counts };
}

/**
 * What the Map's collisions panel does when it moves objects apart
 * (`decisions.move`): every open spot that holds a moved object is decided
 * as "keep both", so that no step after it hides one side of what was moved.
 */
export function keepBothAtMoved(
  choices: PatchChoices,
  clusters: readonly Cluster[],
  changes: readonly { object: ObjectRef; move: unknown }[],
): PatchChoices {
  const moved = new Set(
    changes.filter((change) => change.move !== null).map((change) => matchKey(change.object)),
  );
  let next = choices;
  for (const cluster of clusters) {
    for (const { item } of cluster.spots) {
      const key = spotKey(item.spot);
      const parts = item.spot.parts ?? [];
      if (
        key !== null &&
        parts.some((part) => moved.has(matchKey(part.object))) &&
        decisionAt(next, item.finding, key, parts) === undefined
      ) {
        next = chooseSpot(next, key, null);
      }
    }
  }
  return next;
}

/** The mod a pair's answer prefers, or null for both or later. */
export function preferredBy(answer: Answer): string | null {
  const name = answer.startsWith("prefer:") ? answer.slice("prefer:".length) : "";
  return name === "" ? null : name;
}
