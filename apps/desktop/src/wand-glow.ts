// What the magic wand of a mod's column took stays lit in that mod's colour:
// the boxes of its objects are drawn over the 3D view, one colour per mod.

import type { PlacedBox } from "./boxes.ts";

/** Where a point in game units shows on the view, or null where it does not. */
type ToScreen = (point: [number, number, number]) => { x: number; y: number } | null;

/** The twelve edges of a box, as pairs of corner numbers (bits: x, y, z). */
const EDGES: [number, number][] = [
  [0, 1],
  [2, 3],
  [4, 5],
  [6, 7],
  [0, 2],
  [1, 3],
  [4, 6],
  [5, 7],
  [0, 4],
  [1, 5],
  [2, 6],
  [3, 7],
];

/** The eight corners of a placed box. */
export function cornersOf(box: PlacedBox): [number, number, number][] {
  const corners: [number, number, number][] = [];
  for (let bits = 0; bits < 8; bits++) {
    const point: [number, number, number] = [...box.centre];
    for (let axis = 0; axis < 3; axis++) {
      const sign = (bits >> axis) & 1 ? 1 : -1;
      const direction = box.axes[axis] ?? [0, 0, 0];
      const length = (box.half[axis] ?? 0) * sign;
      point[0] += direction[0] * length;
      point[1] += direction[1] * length;
      point[2] += direction[2] * length;
    }
    corners.push(point);
  }
  return corners;
}

/** Draws the outline of `box` in `colour`, an edge at a time where both ends show. */
export function paintGlowBox(
  context: CanvasRenderingContext2D,
  toScreen: ToScreen,
  box: PlacedBox,
  colour: string,
) {
  const shown = cornersOf(box).map((corner) => toScreen(corner));
  context.save();
  context.strokeStyle = colour;
  context.lineWidth = 2;
  context.lineJoin = "round";
  context.shadowColor = colour;
  context.shadowBlur = 6;
  context.beginPath();
  for (const [from, to] of EDGES) {
    const start = shown[from];
    const end = shown[to];
    if (start != null && end != null) {
      context.moveTo(start.x, start.y);
      context.lineTo(end.x, end.y);
    }
  }
  context.stroke();
  context.restore();
}

/**
 * What glows for each side of a spot: only the column whose knob was turned
 * last (`active`, its plugin in lower case), so that the other mod's column,
 * which shares the one level, never lights up with it.
 */
export function glowGroups<T>(
  sides: readonly { plugin: string }[],
  objectsOf: (plugin: string) => readonly T[],
  active: string | null,
): { at: number; objects: readonly T[] }[] {
  return sides.map((side, at) => ({
    at,
    objects: side.plugin.toLowerCase() === active ? objectsOf(side.plugin.toLowerCase()) : [],
  }));
}

/**
 * The column whose objects glow: the one whose knob was turned last
 * (`chosen`, its plugin in lower case) while it is still a side of the spot,
 * else the first side that has objects taken, so that a level left over from
 * elsewhere never shows a count without an outline. Null when none takes any.
 */
export function glowSide(
  chosen: string | null,
  sides: readonly { plugin: string }[],
  countOf: (plugin: string) => number,
): string | null {
  const plugins = sides.map((side) => side.plugin.toLowerCase());
  if (chosen !== null && plugins.includes(chosen)) {
    return chosen;
  }
  return plugins.find((plugin) => countOf(plugin) > 0) ?? null;
}
