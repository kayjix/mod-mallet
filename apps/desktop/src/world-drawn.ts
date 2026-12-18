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
}

/** The words the legend uses for the parts. */
export interface WorldLegend {
  legendCut: string;
  legendBack: (mod: string) => string;
  legendBackMany: string;
  legendSlits: string;
}

type Triangles = NonNullable<WorldCheck["grafts"][number]["added"]>;

/**
 * What to draw for the steps of `choice` at the place of `check`: the
 * triangles of the dissolving and of each graft, and the legend's entries.
 * Null where the steps draw nothing.
 */
export function worldDrawn(
  check: WorldCheck | null,
  steps: WorldChoice["steps"] | null,
  texts: WorldLegend,
): WorldDrawn | null {
  if (check === null || steps === null) {
    return null;
  }
  const removed: Triangles = [];
  const added: Triangles = [];
  const mods: string[] = [];
  const slits: Triangles = [];
  for (const step of steps) {
    if (step.type === "dissolve") {
      for (const count of check.buried) {
        removed.push(...(count.cut ?? []));
      }
    } else if (step.type === "slits") {
      slits.push(...(check.slits?.laid ?? []));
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
  if (removed.length === 0 && added.length === 0 && slits.length === 0) {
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
  return {
    overlay: { removed, added },
    centre: middleOf(added.length > 0 ? [...removed, ...added] : removed),
    entries,
  };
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
