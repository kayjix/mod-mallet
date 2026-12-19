// What the view of a place draws for a repair of "Mallet your world": red
// (removed) for the paths cut out, green (added) for the paths an earlier
// mod's version brings back. Pure, so that a test can run it.

import type { WorldCheck, WorldChoice } from "./generated/world-check";
import type { PathsOverlay } from "./paths-layer.ts";
import type { RepairEntry } from "./paths-repair-legend.tsx";

/** What the view of the place gets. */
export interface WorldDrawn {
  overlay: PathsOverlay;
  centre: [number, number, number] | null;
  entries: RepairEntry[];
  /** Whether this is what the patch keeps (after "Do it"), not what Mal only shows. */
  kept?: boolean;
}

/** The words the legend uses for the parts. */
export interface WorldLegend {
  legendCut: string;
  legendBack: (mod: string) => string;
  legendBackMany: string;
  legendSlits: string;
  legendSlitsOpen: string;
  legendLaid: string;
}

/** Yellow rings, as the places lost are marked: holes in roads that stay. */
const OPEN_RING: [number, number, number, number] = [0.94, 0.89, 0.26, 1];

type Triangles = NonNullable<WorldCheck["grafts"][number]["added"]>;

/**
 * What to draw for the steps of `choice` at the place of `check`: the
 * triangles of the dissolving and of each graft, and the legend's entries.
 * `around` are the cells beside the place whose buried paths are cut out
 * with it: their cut triangles are drawn as removed too. Null where the
 * steps draw nothing.
 */
export function worldDrawn(
  check: WorldCheck | null,
  steps: WorldChoice["steps"] | null,
  texts: WorldLegend,
  around: readonly WorldCheck[] = [],
): WorldDrawn | null {
  if (check === null) {
    return null;
  }
  steps ??= [];
  const removed: Triangles = [];
  const added: Triangles = [];
  const mods: string[] = [];
  const slits: Triangles = [];
  const laid: Triangles = [];
  for (const beside of around) {
    for (const count of beside.buried) {
      removed.push(...(count.cut ?? []));
    }
  }
  for (const step of steps) {
    if (step.type === "dissolve") {
      for (const count of check.buried) {
        removed.push(...(count.cut ?? []));
      }
    } else if (step.type === "slits") {
      slits.push(...(check.slits?.laid ?? []));
    } else if (step.type === "relay") {
      // What the region takes out besides the cut is drawn as removed, what it lays as laid.
      removed.push(...(check.relay?.check.removedTriangles ?? []));
      laid.push(...(check.relay?.check.addedTriangles ?? []));
    } else {
      const graft = check.grafts.find(
        (known) =>
          known.navmesh === step.navmesh &&
          known.fix.type === "graft" &&
          known.fix.loser === step.loser,
      );
      if (graft !== undefined) {
        removed.push(...(graft.removed ?? []));
        added.push(...(graft.added ?? []));
        mods.push(step.loser);
      }
    }
  }
  const open = check.slits?.leftAt ?? [];
  if (
    removed.length === 0 &&
    added.length === 0 &&
    slits.length === 0 &&
    laid.length === 0 &&
    open.length === 0
  ) {
    return null;
  }
  const entries: RepairEntry[] = [];
  if (removed.length > 0) {
    entries.push({ kind: "removed", label: texts.legendCut });
  }
  if (added.length > 0) {
    entries.push({
      kind: "added",
      label:
        mods.length === 1 && mods[0] !== undefined
          ? texts.legendBack(mods[0])
          : texts.legendBackMany,
    });
  }
  // The triangles that close slits are paths laid new: green, like paths brought back.
  if (slits.length > 0) {
    entries.push({ kind: "added", label: texts.legendSlits });
    added.push(...slits);
  }
  // Paths laid anew are green, like paths brought back, with a legend of their own.
  if (laid.length > 0) {
    entries.push({ kind: "added", label: texts.legendLaid });
    added.push(...laid);
  }
  // The holes over roads that stay open are only shown, with a ring each.
  const marks =
    open.length > 0
      ? [
          {
            points: new Float32Array(open.flat()),
            colour: OPEN_RING,
            shape: "ring" as const,
            size: 22,
          },
        ]
      : undefined;
  if (open.length > 0) {
    entries.push({ kind: "open", label: texts.legendSlitsOpen });
  }
  const shown = added.length > 0 ? [...removed, ...added] : removed;
  return {
    overlay: marks === undefined ? { removed, added } : { removed, added, marks },
    centre: middleOf(shown.length > 0 ? shown : open.map((at) => [at])),
    entries,
  };
}

/**
 * Two things to draw as one: the triangles and marks of both, each entry of
 * the legend once, and the middle of the first that has one. Null where
 * both are.
 */
export function mergeDrawn(first: WorldDrawn | null, second: WorldDrawn | null): WorldDrawn | null {
  if (first === null || second === null) {
    return first ?? second;
  }
  const entries = [...first.entries];
  for (const entry of second.entries) {
    if (!entries.some((known) => known.kind === entry.kind && known.label === entry.label)) {
      entries.push(entry);
    }
  }
  const marks = [...(first.overlay.marks ?? []), ...(second.overlay.marks ?? [])];
  const overlay: PathsOverlay = {
    removed: [...first.overlay.removed, ...second.overlay.removed],
    added: [...first.overlay.added, ...second.overlay.added],
  };
  if (marks.length > 0) {
    overlay.marks = marks;
  }
  return { overlay, centre: first.centre ?? second.centre, entries };
}

/** The middle of the corners of `triangles`. */
export function middleOf(triangles: readonly number[][][]): [number, number, number] | null {
  const corners = triangles.flat();
  if (corners.length === 0) {
    return null;
  }
  const sum = corners.reduce<[number, number, number]>(
    (total, corner) => [
      total[0] + (corner[0] ?? 0),
      total[1] + (corner[1] ?? 0),
      total[2] + (corner[2] ?? 0),
    ],
    [0, 0, 0],
  );
  return [sum[0] / corners.length, sum[1] / corners.length, sum[2] / corners.length];
}
