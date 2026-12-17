// What keeps an installed patch from working as written, in words (ADR
// 0116). Each thing is one sentence in player words; the names and numbers
// are kept apart as the details behind an (i).

import type { BookPatch } from "./generated/patch-book";
import type { Action, RenderedReport } from "./generated/rendered-report";
import { type PatchCareTexts, someNames } from "./patch-care-words.ts";
import { loadedAfter, loadLastAction, staleness } from "./patch-housekeeping.ts";
import { stateOf } from "./patch-names.ts";

/** What there is to care about for an installed patch, in words. */
export interface Care {
  /** The setup changed since it was written: one sentence. */
  stale: string | null;
  /** What changed, for the (i) of that sentence. */
  staleDetails: string | null;
  /** Plugins load after its own: one sentence. */
  notLast: string | null;
  /** Which, for the (i) of that sentence. */
  notLastDetails: string | null;
  /** The request that loads it last. */
  last: Action | null;
}

/** What keeps `patch` from working as written; nothing for one that is not installed or is off. */
export function careOf(report: RenderedReport, patch: BookPatch, c: PatchCareTexts): Care {
  const none: Care = {
    stale: null,
    staleDetails: null,
    notLast: null,
    notLastDetails: null,
    last: null,
  };
  if (patch.off === true || stateOf(report, patch) !== "in-game") {
    return none;
  }
  const after = loadedAfter(report, patch);
  const last = loadLastAction(report, patch);
  const stale = staleness(report, patch);
  const changes =
    stale === null
      ? []
      : [
          stale.added.length > 0 ? c.staleAdded(stale.added.length) : null,
          stale.removed.length > 0 ? c.staleRemoved(stale.removed.length) : null,
          stale.moved.length > 0 ? c.staleMoved(stale.moved.length) : null,
          ...stale.mods.map((mod) => c.staleMod(mod.name, mod.was, mod.now)),
        ].filter((line): line is string => line !== null);
  return {
    stale: stale === null ? null : c.stale,
    staleDetails: stale === null ? null : `${changes.join(" · ")}.`,
    notLast: last === null ? null : c.notLast(after.length),
    notLastDetails: last === null ? null : c.notLastDetails(someNames(after)),
    last,
  };
}
