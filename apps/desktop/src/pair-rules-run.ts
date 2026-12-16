// Carrying out the answers kept as rules (phase 1's pair rules, wired into
// Step by step): the open places of a scan whose pair of mods
// and region a rule answers are decided in one batch, through the same
// careful function the questions and *Take suggestions* use. The guided
// questions and the automatic run both call this, so a rule means the same
// in both. Pure but for the function it is handed, so that a script can
// test it.

import type { Api } from "./api";
import type { RenderedReport } from "./generated/rendered-report";
import { sideOfMod } from "./pair-areas.ts";
import { preferredIn, type RuleHit } from "./pair-rules.ts";
import { chooseSpot, decisionAt, type PatchChoices, spotKey } from "./patch.ts";
import type { Cluster } from "./review-clusters";
import type { StageSegment } from "./segments";
import type { TakeResult } from "./take-suggestions.ts";

/** Both sides kept at every open spot of the places: each spot decided to keep both. */
export function keepBothAt(choices: PatchChoices, places: readonly Cluster[]): PatchChoices {
  let next = choices;
  for (const cluster of places) {
    for (const { item } of cluster.spots) {
      const key = spotKey(item.spot);
      if (
        key !== null &&
        decisionAt(next, item.spot.finding, key, item.spot.parts ?? []) === undefined
      ) {
        next = chooseSpot(next, key, null);
      }
    }
  }
  return next;
}

/** `takeEverySuggestion`, handed in so that this file can be tested without the window. */
export type TakeWithSide = (
  api: Api,
  input: {
    choices: PatchChoices;
    clusters: readonly Cluster[];
    survey: ReadonlyMap<string, StageSegment[]>;
    worlds: RenderedReport["map"]["worlds"];
    keep: (cluster: Cluster) => 0 | 1 | null;
    onProgress?: (done: number, total: number) => void;
  },
) => Promise<TakeResult>;

/** What applying rules did. */
export interface RulesApplied {
  /** The choices after the rules. */
  choices: PatchChoices;
  /** Places decided by a preferred mod. */
  places: number;
  /** Rules that keep both sides. */
  kept: number;
  /** The results of the batches, for a note of what was left. */
  results: TakeResult[];
}

/**
 * Applies `hits` one after the other to `choices`. A rule that prefers a
 * mod decides the open places of its region by that side; one that keeps
 * both decides every open spot there to keep both.
 */
export async function applyPairRules(
  api: Api,
  take: TakeWithSide,
  input: {
    choices: PatchChoices;
    hits: readonly RuleHit[];
    survey: ReadonlyMap<string, StageSegment[]>;
    worlds: RenderedReport["map"]["worlds"];
    modOf: (plugin: string) => string;
    /** Told after each rule: how many of how many. */
    onProgress?: (done: number, total: number) => void;
  },
): Promise<RulesApplied> {
  let choices = input.choices;
  let places = 0;
  let kept = 0;
  const results: TakeResult[] = [];
  let done = 0;
  input.onProgress?.(0, input.hits.length);
  for (const hit of input.hits) {
    const mod = preferredIn(hit);
    if (mod === null) {
      choices = keepBothAt(choices, hit.group.places);
      kept += 1;
    } else {
      const result = await take(api, {
        choices,
        clusters: hit.group.places,
        survey: input.survey,
        worlds: input.worlds,
        keep: (cluster) => sideOfMod(cluster, mod, input.modOf),
      });
      places += result.taken.length;
      choices = result.choices;
      results.push(result);
    }
    done += 1;
    input.onProgress?.(done, input.hits.length);
  }
  return { choices, places, kept, results };
}
