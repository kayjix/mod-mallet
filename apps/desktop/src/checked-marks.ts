// The "checked in the game" marks on spots and passages (package 9.1 and
// 7.3 of the plan): where the user stood in the game and found the place
// fine, the worklist says so and on which day. The marks come from the
// check list of the patch being edited (`game-check.ts`); nothing is
// written from them.

import { useMemo } from "react";
import { useSession } from "./Actions";
import { activePatch, tickedOf } from "./book";
import { checkedDecisions, checkListOf } from "./game-check";
import type { RenderedReport } from "./generated/rendered-report";
import { pairsOf } from "./patch";
import { writtenPatch } from "./patch-book";
import { modNamer } from "./patch-entries";

/**
 * The decisions of the patch being edited that a visit in the game found
 * fine, by their key, with the day. Worked out only where the patch has a
 * check at all, as the list of every place is not cheap to make.
 */
export function useCheckedInGame(report: RenderedReport): ReadonlyMap<string, number> {
  const { book, ignored } = useSession();
  const patch = book === null ? undefined : activePatch(book);
  const any = patch !== undefined && Object.keys(patch.checks ?? {}).length > 0;
  return useMemo(() => {
    if (patch === undefined || !any) {
      return new Map<string, number>();
    }
    const modOf = modNamer(report);
    const written = writtenPatch(report, pairsOf(report, ignored), patch, (plugin) =>
      modOf(plugin),
    );
    return checkedDecisions(checkListOf(report, written, tickedOf(patch)), patch);
  }, [report, ignored, patch, any]);
}
