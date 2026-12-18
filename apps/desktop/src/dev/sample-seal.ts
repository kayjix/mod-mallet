// The sample's results of the check list for the game say which changes they
// were made for. Those texts come from the engine's own check list, so a
// change of the sample's spots or decisions cannot leave a mark standing on
// a stale text: after each scan the book's results are matched to the list.

import { activePatch, tickedOf } from "../book";
import { checkListOf } from "../game-check";
import type { PatchBook } from "../generated/patch-book";
import type { RenderedReport } from "../generated/rendered-report";
import { pairsOf } from "../patch";
import { writtenPatch } from "../patch-book";
import { modNamer } from "../patch-entries";

/**
 * The book with the changes text of every result set to what the check list
 * of the report says for its place. A result for a place the list does not
 * have is reported once in the console and left as it is.
 */
export function sealedBook(
  book: PatchBook,
  report: RenderedReport,
  ignored: Set<string>,
): PatchBook {
  const patch = activePatch(book);
  if (patch === undefined) {
    return book;
  }
  const modOf = modNamer(report);
  const written = writtenPatch(report, pairsOf(report, ignored), patch, (plugin) => modOf(plugin));
  const signatures = new Map(
    checkListOf(report, written, tickedOf(patch), modOf).map((row) => [row.key, row.signature]),
  );
  const checks = Object.fromEntries(
    Object.entries(patch.checks ?? {}).map(([key, check]) => {
      const signature = signatures.get(key);
      if (signature === undefined) {
        console.warn(`The sample's result for ${key} has no place in the check list.`);
        return [key, check];
      }
      return [key, { ...check, changes: signature }];
    }),
  );
  return { ...book, patches: book.patches.map((p) => (p.id === patch.id ? { ...p, checks } : p)) };
}
