// What a run of "Mallet your world" covered and what it did not, as the
// strip under the run shows it: four sections of chips (judged, repaired,
// not judged, cannot repair yet), each chip a count and a tooltip. Pure: the
// numbers come from the run (`WorldCoverage`) and from what the user kept.

import type { WorldCoverage } from "./generated/world-module";
import type { PathsWorldCoverageTexts } from "./paths-world-coverage-texts";

export type CoverageTone = "neutral" | "info" | "ok" | "warning";

export interface CoverageChip {
  id: string;
  label: string;
  hint: string;
  tone: CoverageTone;
}

export interface CoverageSection {
  id: "judged" | "repaired" | "not-judged" | "cannot";
  label: string;
  hint: string;
  chips: CoverageChip[];
}

/** What the window knows of the run besides the coverage the engine counted. */
export interface CoverageInputs {
  coverage: WorldCoverage;
  /** Cells that could not be judged at all. */
  failed: number;
  /** Places whose repair is in the patch. */
  kept: number;
  /** Places with a repair that passed its check and is not kept yet. */
  offered: number;
}

/** The sections, each with the chips that have something to say. */
export function coverageSections(
  input: CoverageInputs,
  w: PathsWorldCoverageTexts,
): CoverageSection[] {
  const { coverage } = input;
  const found = (id: string, label: string, hint: string, value: number): CoverageChip[] =>
    value > 0 ? [{ id, label, hint, tone: "info" }] : [];
  const notLooked = Math.max(0, coverage.cellsWithPaths - coverage.cells);
  const judged: CoverageChip[] = [
    {
      id: "cells",
      label: w.cells(coverage.cells, coverage.cellsWithPaths),
      hint: w.cellsHint(coverage.triangles, Math.max(coverage.cellsWithPaths, coverage.cells)),
      tone: notLooked > 0 ? "warning" : "neutral",
    },
    ...found("buried", w.buried(coverage.buried), w.buriedHint, coverage.buried),
    ...found("floating", w.floating(coverage.floating), w.floatingHint, coverage.floating),
    ...found("slits", w.slits(coverage.slits), w.slitsHint, coverage.slits),
  ];
  const repaired: CoverageChip[] = [
    ...(input.kept > 0
      ? [{ id: "kept", label: w.kept(input.kept), hint: w.keptHint, tone: "ok" as const }]
      : []),
    ...(input.offered > 0
      ? [
          {
            id: "offered",
            label: w.offered(input.offered),
            hint: w.offeredHint,
            tone: "info" as const,
          },
        ]
      : []),
  ];
  const notJudged: CoverageChip[] = [
    ...(coverage.unread > 0
      ? [
          {
            id: "unread",
            label: w.unread(coverage.unread),
            hint: w.unreadHint,
            tone: "warning" as const,
          },
        ]
      : []),
    ...(notLooked > 0
      ? [
          {
            id: "not-looked",
            label: w.notLooked(notLooked),
            hint: w.notLookedHint,
            tone: "warning" as const,
          },
        ]
      : []),
    ...(input.failed > 0
      ? [
          {
            id: "failed",
            label: w.failed(input.failed),
            hint: w.failedHint,
            tone: "warning" as const,
          },
        ]
      : []),
    // Never done by a run yet: said every time, so that nobody believes the
    // whole game was looked at.
    { id: "other-worlds", label: w.otherWorlds, hint: w.otherWorldsHint, tone: "warning" },
    { id: "interiors", label: w.interiors, hint: w.interiorsHint, tone: "warning" },
    { id: "unbuilt", label: w.unbuilt, hint: w.unbuiltHint, tone: "warning" },
  ];
  const cannot: CoverageChip[] = [
    ...found("inside", w.inside(coverage.inside), w.insideHint, coverage.inside),
    ...found("islands", w.islands(coverage.islands), w.islandsHint, coverage.islands),
    ...found(
      "protected",
      w.protectedTriangles(coverage.protected),
      w.protectedHint,
      coverage.protected,
    ),
    ...found("game-own", w.gameOwn(coverage.gameOwn), w.gameOwnHint, coverage.gameOwn),
  ];
  return [
    { id: "judged", label: w.judged, hint: w.judgedHint, chips: judged },
    { id: "repaired", label: w.repaired, hint: w.repairedHint, chips: repaired },
    { id: "not-judged", label: w.notJudged, hint: w.notJudgedHint, chips: notJudged },
    { id: "cannot", label: w.cannot, hint: w.cannotHint, chips: cannot },
  ];
}
