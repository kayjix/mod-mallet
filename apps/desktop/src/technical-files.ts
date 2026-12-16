// Technical files of a duel and what can be decided about them without
// anyone's taste (package 7.7): menu texts, settings, scripts and DLLs.
// The name-based rules come from the engine (`DuelFile.technical`, see
// `crates/mallet-analysis/src/technical.rs`); what needs the files' bytes
// (identical copies, the DLL that fits the game) is worked out here from
// the comparison.

import { isPictured, kindOf, sameOnBothSides, sideVersions } from "./compare-files.ts";
import type { FileKind } from "./compare-files-texts";
import type { FileComparison } from "./generated/file-comparison";
import type { DuelFile, ModDuel } from "./generated/rendered-report";

/** The kinds of file that are plumbing, not something to look at. */
const TECHNICAL: ReadonlySet<FileKind> = new Set<FileKind>([
  "script",
  "source",
  "menu",
  "menuText",
  "questStart",
  "animation",
  "extender",
  "plugin",
  "lip",
  "faceShapes",
  "material",
  "settings",
  "extenderSettings",
]);

/** Whether a file is a technical one: nothing a person chooses by looking at it. */
export function isTechnicalFile(path: string): boolean {
  return !isPictured(path) && TECHNICAL.has(kindOf(path));
}

/** What decides a technical file. */
export type FileVerdict =
  /** Both mods bring the same bytes. */
  | { kind: "identical" }
  /** A name-based rule of the engine: the plugin it belongs to, or the load order. */
  | { kind: "rule"; rule: "menu-text" | "mcm-settings" | "script"; side: 0 | 1 }
  /** Only one side's DLL is accepted by the script extender in the game's version. */
  | { kind: "dll"; side: 0 | 1 }
  /** Nothing clear; `recommend` is the side the game takes it from now, if known. */
  | { kind: "open"; recommend: 0 | 1 | null };

const asSide = (side: number | null | undefined): 0 | 1 | null =>
  side === 0 || side === 1 ? side : null;

/**
 * What decides `file`: identical bytes first, then the engine's rule, then
 * the DLL that fits the game; otherwise it is open, with the side the game
 * takes it from now as the recommendation.
 */
export function fileVerdict(
  duel: ModDuel,
  file: DuelFile,
  comparison: FileComparison | null | undefined,
): FileVerdict {
  if (comparison != null && sameOnBothSides(duel, comparison) === true) {
    return { kind: "identical" };
  }
  const ruled = asSide(file.technical?.side);
  if (file.technical != null && ruled !== null) {
    return { kind: "rule", rule: file.technical.rule, side: ruled };
  }
  if (comparison != null && file.path.toLowerCase().endsWith(".dll")) {
    const [a, b] = sideVersions(duel, comparison);
    if (a?.own === true && b?.own === true) {
      if (a.version.fitsGame === true && b.version.fitsGame === false) {
        return { kind: "dll", side: 0 };
      }
      if (b.version.fitsGame === true && a.version.fitsGame === false) {
        return { kind: "dll", side: 1 };
      }
    }
  }
  const winning = duel.topics.find((topic) => topic.topic === "files")?.winning;
  return { kind: "open", recommend: asSide(winning) };
}

/** What can be said about a duel as a whole. */
export type DuelVerdict =
  /** Something in it is a matter of taste, or no clear answer, or not all files are known. */
  | { kind: "open" }
  /** Every file is the same in both mods: nothing to decide. */
  | { kind: "identical" }
  /** Every file is technical and the clear rules agree on one side. */
  | {
      kind: "decided";
      side: 0 | 1;
      reasons: ReadonlyArray<"identical" | "menu-text" | "mcm-settings" | "script" | "dll">;
    };

/**
 * Whether a whole duel can be settled by the clear rules: every file it is
 * about is a listed technical file that is the same or has a rule, and the
 * rules agree on one side.
 */
export function duelVerdict(
  duel: ModDuel,
  files: readonly DuelFile[],
  comparisons: readonly FileComparison[] | null | undefined,
): DuelVerdict {
  const count = duel.topics.reduce((sum, topic) => sum + topic.count, 0);
  if (
    files.length === 0 ||
    files.length < count ||
    files.some((file) => !isTechnicalFile(file.path))
  ) {
    return { kind: "open" };
  }
  const reasons = new Set<"identical" | "menu-text" | "mcm-settings" | "script" | "dll">();
  const sides = new Set<0 | 1>();
  for (const file of files) {
    const comparison = comparisons?.find((found) => found.path === file.path);
    const verdict = fileVerdict(duel, file, comparison);
    if (verdict.kind === "open") {
      return { kind: "open" };
    }
    reasons.add(verdict.kind === "rule" ? verdict.rule : verdict.kind);
    if (verdict.kind !== "identical") {
      sides.add(verdict.side);
    }
  }
  if (sides.size === 0) {
    return { kind: "identical" };
  }
  const [side, ...others] = [...sides];
  if (side === undefined || others.length > 0) {
    return { kind: "open" };
  }
  return { kind: "decided", side, reasons: [...reasons] };
}
