// Moved objects follow the ground: the land under what stands on it, taken
// from the land the view has read (`land-layer.ts`), so that a move up a
// slope lifts a house with it instead of leaving it to sink, and a move
// down does not leave it hanging in the air. What floats (boats, what
// hangs over water) or is held by something else keeps its height.
//
// Pure, so that a script can test it without a view.

import type { AreaObject } from "./generated/area-objects";
import type { ObjectRef } from "./generated/rendered-report";
import { CELL } from "./map-places.ts";
import type { Move } from "./moves.ts";
import { matchKey } from "./patch.ts";
import { SharedValue } from "./shared-value.ts";

/** Points per side of a cell's land. */
const GRID = 33;
/** Game units between two points of the land. */
const STEP = CELL / (GRID - 1);
/** An object whose lowest point is this close above the land stands on it, in game units. */
export const ON_GROUND = 96;
/** Land this far below the water's surface is under water, in game units (as the engine's `DRAFT`). */
const DRAFT = 15;
/** The lowest point of what floats lies within this far below the surface, in game units. */
const FLOAT_BELOW = 250;
/** ... and within this far above it. */
const FLOAT_ABOVE = 300;
/** What floats clears the land by more than this; piles that reach the seabed do not. */
const CLEARS = 8;

/** Whether moved objects follow the ground: shared by every view's move mode, not kept beyond the window. */
export const followGround = new SharedValue<boolean>(true);

/** The land of the cells read, by `column.row`: 33 rows of 33 heights each, the southern row first. */
export type LandHeights = ReadonlyMap<string, Float32Array>;

/** The height of the land at a point, between the four points around it; null where it is not known. */
export function landHeightAt(cells: LandHeights, x: number, y: number): number | null {
  const column = Math.floor(x / CELL);
  const row = Math.floor(y / CELL);
  const values = cells.get(`${column}.${row}`);
  if (values === undefined || values.length < GRID * GRID) {
    return null;
  }
  const atX = Math.min(GRID - 1, Math.max(0, (x - column * CELL) / STEP));
  const atY = Math.min(GRID - 1, Math.max(0, (y - row * CELL) / STEP));
  const left = Math.min(GRID - 2, Math.floor(atX));
  const bottom = Math.min(GRID - 2, Math.floor(atY));
  const along = atX - left;
  const up = atY - bottom;
  const at = (dx: number, dy: number) => values[(bottom + dy) * GRID + left + dx] ?? 0;
  const south = at(0, 0) * (1 - along) + at(1, 0) * along;
  const north = at(0, 1) * (1 - along) + at(1, 1) * along;
  return south * (1 - up) + north * up;
}

/** The lowest point of a box in the world. */
export function lowestOf(box: {
  centre: [number, number, number];
  axes: [number, number, number][];
  half: [number, number, number];
}): number {
  const reach = box.axes.reduce(
    (sum, axis, index) => sum + Math.abs(axis[2] ?? 0) * (box.half[index] ?? 0),
    0,
  );
  return box.centre[2] - reach;
}

/** What follows the ground needs to know of the view. */
export interface GroundView {
  /** The height of the land at a point, null where it is not known. */
  heightAt: (x: number, y: number) => number | null;
  /** The height of the water's surface over a point, null where there is none or it is not known. */
  waterAt?: (x: number, y: number) => number | null;
  /** The lowest point of an object where it stands with `move`, null where its model is not read. */
  lowestOf: (object: AreaObject, move: Move | null) => number | null;
}

/**
 * Whether something floats: water covers the land under it, and its lowest
 * point lies near the surface and clear of the seabed. A boat or a dock
 * piece afloat in shallow water floats; a pier on piles that reach the
 * seabed does not (it stands on the land under the water).
 */
export function floatsAt(land: number, water: number | null, lowest: number): boolean {
  return (
    water !== null &&
    land < water - DRAFT &&
    lowest >= water - FLOAT_BELOW &&
    lowest <= water + FLOAT_ABOVE &&
    lowest > land + CLEARS
  );
}

/**
 * How far up the land goes where the moved group is set down: the mean of
 * the rises of the land under those of `moving` that stand on it. None
 * stands on it (a boat afloat, even in shallow water, what hangs in the air): nothing.
 */
export function groundLift(
  changes: { object: ObjectRef; move: Move }[],
  moving: AreaObject[],
  base: (object: AreaObject) => Move | null,
  ground: GroundView,
): number {
  const moves = new Map(changes.map(({ object, move }) => [matchKey(object), move]));
  const rises: number[] = [];
  for (const object of moving) {
    const move = moves.get(matchKey(object.id));
    const before = base(object);
    if (move === undefined) {
      continue;
    }
    const was = [object.position[0] + (before?.dx ?? 0), object.position[1] + (before?.dy ?? 0)];
    const now = [object.position[0] + move.dx, object.position[1] + move.dy];
    const old = ground.heightAt(was[0] ?? 0, was[1] ?? 0);
    const next = ground.heightAt(now[0] ?? 0, now[1] ?? 0);
    const lowest = ground.lowestOf(object, before);
    if (old === null || next === null || lowest === null || lowest > old + ON_GROUND) {
      continue;
    }
    if (floatsAt(old, ground.waterAt?.(was[0] ?? 0, was[1] ?? 0) ?? null, lowest)) {
      continue;
    }
    rises.push(next - old);
  }
  return rises.length === 0 ? 0 : rises.reduce((sum, rise) => sum + rise, 0) / rises.length;
}

/** The moves with the land's rise added to the height of every one, where the group stands on land. */
export function withGround(
  changes: { object: ObjectRef; move: Move }[],
  moving: AreaObject[],
  base: (object: AreaObject) => Move | null,
  ground: GroundView,
): { object: ObjectRef; move: Move }[] {
  const lift = Math.round(groundLift(changes, moving, base, ground));
  if (lift === 0) {
    return changes;
  }
  return changes.map(({ object, move }) => ({ object, move: { ...move, dz: move.dz + lift } }));
}
