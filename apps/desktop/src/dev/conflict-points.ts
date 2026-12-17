// The sample data's stand-in for the engine's `relay_conflict_points`
// command (`conflict_points` in `crates/mallet-engine/src/relay_proposal.rs`):
// the app asks the engine, the dev server has no engine. A test reads one
// file of cases (`crates/mallet-engine/tests/data/conflict-points.json`) with
// both, so that they cannot drift apart.

import type { PathConflict, PathStack } from "../generated/rendered-report";

/** How far from a move the paths conflicts of its cell are taken in (the engine's `CONFLICT_REACH`). */
export const CONFLICT_REACH = 2048;

type Location = PathConflict["location"];

const sameLocation = (a: Location, b: Location) =>
  a.type === "exterior"
    ? b.type === "exterior" && a.world === b.world && a.x === b.x && a.y === b.y
    : b.type === "interior" && a.cell === b.cell;

/** The points of the conflicts of `location` within {@link CONFLICT_REACH} of `around`. */
export function conflictPoints(
  location: Location,
  conflicts: readonly PathConflict[],
  stacks: readonly PathStack[],
  around: readonly [number, number],
): [number, number][] {
  const near = (x: number, y: number) => Math.hypot(x - around[0], y - around[1]) <= CONFLICT_REACH;
  const points: [number, number][] = [];
  for (const conflict of conflicts) {
    if (!sameLocation(conflict.location, location)) {
      continue;
    }
    for (const place of conflict.state?.type === "broken" ? (conflict.state.lost ?? []) : []) {
      const [x, y] = place.destination.position;
      if (near(x, y)) {
        points.push([x, y]);
      }
    }
  }
  for (const stack of stacks) {
    if (!sameLocation(stack.location, location)) {
      continue;
    }
    for (const corners of [...stack.firstTriangles, ...stack.secondTriangles]) {
      for (const [x, y] of corners) {
        if (near(x, y)) {
          points.push([x, y]);
        }
      }
    }
  }
  return points;
}
