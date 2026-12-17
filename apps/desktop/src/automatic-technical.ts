// What automatic mode adds to the duels it decides once the files' bytes
// are known (package 7.7): a duel whose files are all the same in both
// mods, or all technical with the DLL that fits the game, which the
// name-based rules of the engine cannot see. Pure apart from the call that
// compares the files, which is handed in so that a script can test it.

import type { DuelPick, LeftItem } from "./automatic-plan.ts";
import { isPictured } from "./compare-files.ts";
import type { FileComparison } from "./generated/file-comparison";
import type { RenderedDuel } from "./generated/rendered-report";
import { duelVerdict } from "./technical-files.ts";

/** How many duels are compared at most: each reads the files of both mods. */
const MAX_DUELS = 60;

/** Compares the files at `paths` of the mods in `mods`; null where that is not possible. */
export type CompareFiles = (paths: string[], mods: string[]) => Promise<FileComparison[] | null>;

/**
 * The duels among `left` that the files' bytes settle: every file the same
 * in both mods (the side the game takes now keeps winning, nothing
 * changes), or every file technical and the clear rules, among them the DLL
 * the script extender accepts, agree on one side. Returns the picks, and
 * `left` without the duels that were picked.
 */
export async function bytePicks(
  compare: CompareFiles,
  duels: readonly RenderedDuel[],
  left: readonly LeftItem[],
): Promise<{ picks: DuelPick[]; left: LeftItem[] }> {
  const picks: DuelPick[] = [];
  const kept: LeftItem[] = [];
  let asked = 0;
  for (const item of left) {
    const rendered = item.why === "taste" ? duels.find((each) => each.duel.id === item.id) : null;
    const files = rendered?.duel.files ?? [];
    if (
      rendered == null ||
      files.length === 0 ||
      asked >= MAX_DUELS ||
      files.some((file) => isPictured(file.path))
    ) {
      kept.push(item);
      continue;
    }
    asked += 1;
    const { duel } = rendered;
    const folders = duel.sides.flatMap((side) => (side.mod == null ? [] : [side.mod.id]));
    const comparisons = await compare(
      files.map((file) => file.path),
      folders,
    ).catch(() => null);
    const verdict = duelVerdict(duel, files, comparisons);
    if (verdict.kind === "decided") {
      picks.push({ duel, side: verdict.side, why: "technical-files" });
    } else if (verdict.kind === "identical") {
      // The same files either way: the side that wins now keeps winning. When
      // no topic says which side that is, nothing is decided here.
      const now =
        duel.topics.find((topic) => topic.topic === "files")?.winning ??
        duel.topics.find((topic) => topic.winning != null)?.winning;
      if (now === 0 || now === 1) {
        picks.push({ duel, side: now, why: "identical-files" });
      } else {
        kept.push(item);
      }
    } else {
      kept.push(item);
    }
  }
  return { picks, left: kept };
}
