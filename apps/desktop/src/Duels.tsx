import { useMemo, useState } from "react";
import { type Session, useSession } from "./Actions";
import { tallyOf, UNREACHABLE } from "./action-outcomes";
import type { RenderedOutcome } from "./generated/rendered-outcome";
import type {
  Action,
  DuelSide,
  ModDuel,
  RenderedDuel,
  RenderedFinding,
} from "./generated/rendered-report";
import "./assets.css";
import { chooseFinding, type PatchChoices, pairFor } from "./patch";
import { needsRestart } from "./restart-vortex";
import { useGuarded } from "./use-guarded";

/** Where the mods the user did not place stand in the ranking. */
export const OTHERS = "*";

/** The key a side has in the ranking. */
export function rankKey(side: DuelSide): string {
  return side.mod?.id ?? side.name;
}

/** The name the mod manager shows for a side. */
export function sideName(side: DuelSide, mods: Session["mods"]): string {
  const id = side.mod?.id;
  return (
    (id === undefined
      ? undefined
      : [...mods.values()].find((info) => info.mod.id === id)?.mod.name) ?? side.name
  );
}

/** Both names of a duel. */
export function duelNames(duel: ModDuel, mods: Session["mods"]): readonly [string, string] {
  return [sideName(duel.sides[0], mods), sideName(duel.sides[1], mods)];
}

/**
 * The side the ranking makes win, if it decides: the one higher in the
 * list. Mods not in it stand where the marker for the others is, or
 * below all that are when there is no marker.
 */
export function rankedSide(duel: ModDuel, ranking: string[]): 0 | 1 | null {
  const others = ranking.includes(OTHERS) ? ranking.indexOf(OTHERS) : ranking.length;
  const place = (side: DuelSide) => {
    const index = ranking.indexOf(rankKey(side));
    return index < 0 ? others : index;
  };
  const [a, b] = [place(duel.sides[0]), place(duel.sides[1])];
  if (a === b) {
    return null;
  }
  return a < b ? 0 : 1;
}

/** What picking a side did. */
export interface Applied {
  hidden: number;
  messages: string[];
  choices: PatchChoices;
  /** How many actions the mod manager did not carry out. */
  failed: number;
  /**
   * What the user is to do in a mod manager that takes no requests (Mod
   * Organizer, ADR 0064), one step each; these did not fail.
   */
  byHand: string[];
  /** Whether the mod manager cannot be reached, so that trying more is no use. */
  unreachable: boolean;
  /** Whether Vortex runs an older link, which a restart of Vortex replaces (ADR 0115). */
  restart: boolean;
  /**
   * Whether files were left out that wait for the mod manager to deploy:
   * only when the caller said it asks for that itself, after a batch.
   */
  toDeploy: boolean;
  /** Every request handed to the mod manager, with what became of it, for a journal (ADR 0116). */
  sent: { action: Action; status: RenderedOutcome["outcome"]["status"] }[];
}

/** How a side of a duel is made to win. */
export interface ResolveOptions {
  /**
   * What each of the duel's resolutions does, as the report words it
   * (`resolutionSteps`), for the steps a mod manager leaves to the user.
   */
  steps?: string[];
  /**
   * Whether the mod manager deploys after this duel's actions (the
   * default). A batch says no and asks once after the last duel.
   */
  deploy?: boolean;
  /**
   * Files that a choice of a version in Assets put into the game, in lower
   * case: the duel leaves them as chosen (ADR 0115). Null: they could not be
   * read, and no file override is sent.
   */
  chosen?: ReadonlySet<string> | null;
}

/** The words a finding of `duel` gives `action`, for doing it by hand. */
function describedAction(
  duel: ModDuel,
  byId: Map<string, RenderedFinding>,
  action: Action,
): string | undefined {
  const wanted = JSON.stringify(action);
  for (const id of duel.findings) {
    const found = byId
      .get(id)
      ?.actions.find((candidate) => JSON.stringify(candidate.action) === wanted);
    if (found !== undefined) {
      return found.description;
    }
  }
  return undefined;
}

/**
 * The files every choice of a version in Assets put into the game, in
 * lower case, for a duel to leave as chosen (ADR 0115). Null where they
 * could not be read: file overrides are then held back, since they might
 * replace a file the user chose.
 */
export async function chosenFiles(api: Session["api"]): Promise<ReadonlySet<string> | null> {
  try {
    const byThing = await api.assetChoiceFiles();
    return new Set(
      Object.values(byThing)
        .flat()
        .map((file) => file.toLowerCase()),
    );
  } catch {
    return null;
  }
}

/**
 * The actions that make `side` win, as the mod manager is to get them:
 * file overrides without the files a choice in Assets decided, which are
 * counted in `kept`. `index` is the resolution's place in the duel. Where
 * `chosen` is null (the choices could not be read) no file override is
 * sent, and each one held back is counted in `unknown`.
 */
export function sideActions(
  duel: ModDuel,
  side: 0 | 1,
  chosen: ReadonlySet<string> | null = new Set(),
): { actions: { action: Action; index: number }[]; kept: number; unknown: number } {
  const actions: { action: Action; index: number }[] = [];
  let kept = 0;
  let unknown = 0;
  for (const [index, resolution] of duel.resolutions.entries()) {
    if (resolution.side !== side) {
      continue;
    }
    const { action } = resolution;
    if (action.type === "file-overrides" && chosen === null) {
      unknown += 1;
      continue;
    }
    if (action.type !== "file-overrides" || chosen === null || chosen.size === 0) {
      actions.push({ action, index });
      continue;
    }
    const files = action.files.filter((file) => !chosen.has(file.toLowerCase()));
    kept += action.files.length - files.length;
    if (files.length > 0) {
      actions.push({ action: { ...action, files }, index });
    }
  }
  return { actions, kept, unknown };
}

/**
 * Makes one side of a duel win: the other side's objects go into the
 * patch, everything else is asked of the mod manager in one go, which
 * then deploys (ADR 0115). Changes nothing itself; the caller keeps the
 * choices and the decision.
 */
export async function resolveDuel(
  session: Session,
  duel: ModDuel,
  byId: Map<string, RenderedFinding>,
  side: 0 | 1,
  choices: PatchChoices,
  options: ResolveOptions = {},
): Promise<Applied> {
  const { t, api, lang, spots } = session;
  const deploy = options.deploy ?? true;
  const messages: string[] = [];
  const loser = duel.sides[side === 0 ? 1 : 0];
  let next = { ...choices };
  let hidden = 0;
  let failed = 0;
  const byHand: string[] = [];
  let unreachable = false;
  let restart = false;
  let overridden = false;
  const sent: Applied["sent"] = [];
  for (const id of duel.findings) {
    const finding = byId.get(id);
    if (finding === undefined) {
      continue;
    }
    const pair = pairFor(id, finding.headline, spots.get(id) ?? []);
    const target = pair?.sides.find((candidate) =>
      (loser.plugins ?? []).some(
        (plugin) => plugin.toLowerCase() === candidate.plugin.toLowerCase(),
      ),
    );
    if (pair !== null && target !== undefined) {
      next = chooseFinding(next, pair, target.plugin);
      hidden += target.objects.length;
    }
  }
  if (hidden > 0) {
    messages.push(t.duelPatchChosen(hidden));
  }
  const chosen = options.chosen ?? (await chosenFiles(api));
  const { actions, kept, unknown } = sideActions(duel, side, chosen);
  if (kept > 0) {
    messages.push(t.duelKeptChosen(kept));
  }
  if (unknown > 0) {
    // Not known which files the user chose: none is replaced, and the duel is not settled.
    messages.push(t.duelChosenUnknown(unknown));
    failed += unknown;
  }
  if (actions.length > 0) {
    try {
      const outcomes = await api.runActions(
        actions.map(({ action }) => action),
        deploy,
        lang,
      );
      for (const [at, outcome] of outcomes.entries()) {
        // One outcome per action; the deployment's comes last.
        const planned = actions[at];
        const { status } = outcome.outcome;
        if (planned !== undefined) {
          sent.push({ action: planned.action, status });
        }
        const tally = tallyOf(status);
        if (tally === "by-hand" && planned !== undefined) {
          // The answer says to do it "as described": the description is
          // the duel's, which this answer does not repeat.
          const step =
            options.steps?.[planned.index] ?? describedAction(duel, byId, planned.action);
          if (step !== undefined) {
            byHand.push(step);
            messages.push(step);
          }
        } else if (tally === "failed") {
          failed += 1;
        }
        if (planned?.action.type === "file-overrides" && status === "applied") {
          overridden = true;
        }
        messages.push(outcome.message);
        unreachable ||= UNREACHABLE.has(status);
        restart ||= needsRestart(status);
      }
    } catch (error: unknown) {
      messages.push(String(error));
      failed += 1;
    }
  }
  return {
    hidden,
    messages: [...new Set(messages)],
    choices: next,
    failed,
    byHand: [...new Set(byHand)],
    unreachable,
    restart,
    toDeploy: !deploy && overridden,
    sent,
  };
}

/** Picking a side of one duel, with what became of it. */
export function usePick(
  rendered: RenderedDuel,
  byId: Map<string, RenderedFinding>,
  onDecided?: () => void,
) {
  const session = useSession();
  const action = useGuarded();
  const [applied, setApplied] = useState<Applied | null>(null);
  const { duel } = rendered;
  const pick = async (side: 0 | 1) => {
    // A failure leaves the duel undecided and says why; busy ends either way.
    await action.run(async () => {
      const result = await resolveDuel(session, duel, byId, side, session.patchChoices, {
        steps: rendered.resolutionSteps,
      });
      if (result.hidden > 0) {
        session.setPatchChoices(result.choices);
      }
      onDecided?.();
      // A duel not carried out (a failed action, files held back) can be picked again.
      if (result.failed === 0) {
        session.decide(duel.id, side);
      }
      setApplied(result);
    });
  };
  return { busy: action.busy, applied, error: action.error, pick };
}

/** The findings of a report by identity. */
export function useFindings(findings: RenderedFinding[]): Map<string, RenderedFinding> {
  return useMemo(
    () => new Map(findings.map((rendered) => [rendered.finding.id, rendered])),
    [findings],
  );
}
