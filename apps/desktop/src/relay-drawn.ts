// What the view of a place draws once its paths were laid anew ("Lay the
// paths of this place anew", package 2C): the triangles taken out and the
// new ones, the legend's two entries, and where to look. Pure, so that a
// test can run it.

import type { PathBuildCheck } from "./generated/path-build-check";
import type { PathsOverlay } from "./paths-layer.ts";
import type { RepairEntry } from "./paths-repair-legend";

/** What a laid-anew result gives the view of the place. */
export interface RelayDrawn {
  overlay: PathsOverlay;
  centre: [number, number, number] | null;
  entries: RepairEntry[];
}

/** The legend's words for the two parts. */
export interface RelayLegend {
  legendRemoved: string;
  legendAdded: string;
}

/**
 * What to draw for `check`, the result of laying a place's paths anew; null
 * before there is one, or where it was refused, so that the place is drawn
 * as it is.
 */
export function relayDrawn(check: PathBuildCheck | null, texts: RelayLegend): RelayDrawn | null {
  if (check === null || check.refusal != null) {
    return null;
  }
  const entries: RepairEntry[] = [];
  if (check.removedTriangles.length > 0) {
    entries.push({ kind: "removed", label: texts.legendRemoved });
  }
  if (check.addedTriangles.length > 0) {
    entries.push({ kind: "added", label: texts.legendAdded });
  }
  return {
    overlay: { removed: check.removedTriangles, added: check.addedTriangles },
    centre: middle(check.addedTriangles.length > 0 ? check.addedTriangles : check.removedTriangles),
    entries,
  };
}

function middle(triangles: PathBuildCheck["addedTriangles"]): [number, number, number] | null {
  const corners = triangles.flat();
  if (corners.length === 0) {
    return null;
  }
  const sum = corners.reduce(
    (total, corner) => [total[0] + corner[0], total[1] + corner[1], total[2] + corner[2]],
    [0, 0, 0],
  );
  return [sum[0] / corners.length, sum[1] / corners.length, sum[2] / corners.length];
}
