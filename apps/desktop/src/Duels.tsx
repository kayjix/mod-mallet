import { useMemo, useState } from "react";
import { type Session, useSession } from "./Actions";
import { tallyOf, UNREACHABLE } from "./action-outcomes";
import type { DuelSide, ModDuel, RenderedFinding } from "./generated/rendered-report";
import "./assets.css";
import { chooseFinding, type PatchChoices, pairFor } from "./patch";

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
}

/** The words a finding of `duel` gives `action`, for doing it by hand. */
function describedAction(
  duel: ModDuel,
  byId: Map<string, RenderedFinding>,
  action: ModDuel["resolutions"][number]["action"],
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
 * Makes one side of a duel win: the other side's objects go into the
 * patch, everything else is asked of the mod manager. Changes nothing
 * itself; the caller keeps the choices and the decision.
 */
export async function resolveDuel(
  session: Session,
  duel: ModDuel,
  byId: Map<string, RenderedFinding>,
  side: 0 | 1,
  choices: PatchChoices,
): Promise<Applied> {
  const { t, api, lang, spots } = session;
  const messages: string[] = [];
  const loser = duel.sides[side === 0 ? 1 : 0];
  let next = { ...choices };
  let hidden = 0;
  let failed = 0;
  const byHand: string[] = [];
  let unreachable = false;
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
  for (const resolution of duel.resolutions.filter((candidate) => candidate.side === side)) {
    try {
      const outcome = await api.runAction(resolution.action, lang);
      const tally = tallyOf(outcome.outcome.status);
      if (tally === "by-hand") {
        // The answer says to do it "as described": the description is the
        // finding's, which this page does not show.
        const step = describedAction(duel, byId, resolution.action);
        if (step !== undefined) {
          byHand.push(step);
          messages.push(step);
        }
      } else if (tally === "failed") {
        failed += 1;
      }
      messages.push(outcome.message);
      if (UNREACHABLE.has(outcome.outcome.status)) {
        unreachable = true;
        break;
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
  };
}

/** Picking a side of one duel, with what became of it. */
export function usePick(duel: ModDuel, byId: Map<string, RenderedFinding>, onDecided?: () => void) {
  const session = useSession();
  const [busy, setBusy] = useState(false);
  const [applied, setApplied] = useState<Applied | null>(null);
  const pick = async (side: 0 | 1) => {
    setBusy(true);
    const result = await resolveDuel(session, duel, byId, side, session.patchChoices);
    if (result.hidden > 0) {
      session.setPatchChoices(result.choices);
    }
    onDecided?.();
    session.decide(duel.id, side);
    setApplied(result);
    setBusy(false);
  };
  return { busy, applied, pick };
}

/** The findings of a report by identity. */
export function useFindings(findings: RenderedFinding[]): Map<string, RenderedFinding> {
  return useMemo(
    () => new Map(findings.map((rendered) => [rendered.finding.id, rendered])),
    [findings],
  );
}
