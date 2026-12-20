// The "checked in the game" marks on spots, passages, paths and places
// (package 9.1 and 7.3 of the plan): where the user stood in the game and
// found the place fine, the worklist says so and on which day. The marks
// come from the check list of the patch being edited (`game-check.ts`);
// nothing is written from them.

import { useMemo } from "react";
import { useSession } from "./Actions";
import { activePatch, tickedOf } from "./book";
import {
  type CheckRow,
  checkedDecisions,
  checkedPlaces,
  checkListOf,
  checksWanted,
} from "./game-check";
import {
  type NotFineMark,
  type NotFinePlace,
  notFineDecisions,
  notFinePlaces,
  testRows,
} from "./game-check-tests";
import type { BookPatch } from "./generated/patch-book";
import type { RenderedReport } from "./generated/rendered-report";
import { pairsOf } from "./patch";
import { writtenPatch } from "./patch-book";
import { modNamer } from "./patch-entries";

/** The check list of the patch being edited, with the patch. */
export interface ActiveChecks {
  patch: BookPatch;
  rows: CheckRow[];
}

/** The list last made for a report, by the inputs it was made from, so that every hook of a render shares one. */
const made = new WeakMap<
  RenderedReport,
  { ignored: unknown; patch: BookPatch; value: ActiveChecks }
>();

/** The check list for `patch`, made once for the same report, ignored set and patch. */
function activeChecksOf(
  report: RenderedReport,
  ignored: Parameters<typeof pairsOf>[1],
  patch: BookPatch,
): ActiveChecks {
  const before = made.get(report);
  if (before !== undefined && before.ignored === ignored && before.patch === patch) {
    return before.value;
  }
  const modOf = modNamer(report);
  const written = writtenPatch(report, pairsOf(report, ignored), patch, (plugin) => modOf(plugin));
  const value = { patch, rows: checkListOf(report, written, tickedOf(patch), modOf) };
  made.set(report, { ignored, patch, value });
  return value;
}

/**
 * The check list of the patch being edited. With `only` set to "checked" it is
 * worked out only where the patch has a result at all, as the list of every
 * place is not cheap to make; with "installed" only once the patch is in the
 * game, as nothing can be looked at before. Otherwise null.
 */
export function useActiveChecks(
  report: RenderedReport | null,
  only: "checked" | "installed",
): ActiveChecks | null {
  const { book, ignored } = useSession();
  const patch = book === null ? undefined : activePatch(book);
  const wanted = checksWanted(report, patch, only);
  return useMemo(() => {
    if (report === null || patch === undefined || !wanted) {
      return null;
    }
    return activeChecksOf(report, ignored, patch);
  }, [report, ignored, patch, wanted]);
}

/**
 * The decisions of the patch being edited that a visit in the game found
 * fine, by their key, with the day.
 */
export function useCheckedInGame(report: RenderedReport): ReadonlyMap<string, number> {
  const checks = useActiveChecks(report, "checked");
  return useMemo(
    () =>
      checks === null ? new Map<string, number>() : checkedDecisions(checks.rows, checks.patch),
    [checks],
  );
}

/**
 * The places of the patch being edited that a visit in the game found fine,
 * by place key, with the day.
 */
export function useCheckedPlaces(report: RenderedReport): ReadonlyMap<string, number> {
  const checks = useActiveChecks(report, "checked");
  return useMemo(
    () => (checks === null ? new Map<string, number>() : checkedPlaces(checks.rows, checks.patch)),
    [checks],
  );
}

/**
 * The places of the patch being edited that were not fine in the game: its
 * own and the test places. Empty until the patch has a result at all.
 */
export function useNotFinePlaces(report: RenderedReport | null): NotFinePlace[] {
  const checks = useActiveChecks(report, "checked");
  return useMemo(
    () => (checks === null ? [] : notFinePlaces([...checks.rows, ...testRows()], checks.patch)),
    [checks],
  );
}

/**
 * The decisions of the patch being edited at places that were not fine in
 * the game, by key, with the day and the note: pages mark them beside the
 * "fine" mark. Marking the place fine again, or deciding anew, ends the mark.
 */
export function useNotFineInGame(report: RenderedReport): ReadonlyMap<string, NotFineMark> {
  const places = useNotFinePlaces(report);
  return useMemo(() => notFineDecisions(places), [places]);
}
