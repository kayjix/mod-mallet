// The paths carried along with a move (ADR 0096): what the move being made
// does to the paths characters walk on, and what the paths mode draws of
// it. The engine is asked by `useCarriedPaths` in `move-controls.tsx`.

import type { MovedPaths } from "./generated/moved-paths";
import type { ObjectMove, ObjectRef } from "./generated/rendered-report";
import type { Move } from "./moves";
import type { PathsOverlay } from "./paths-layer";

/** The moves as the engine takes them. */
export function objectMoves(changes: { object: ObjectRef; move: Move }[]): ObjectMove[] {
  return changes
    .filter(({ move }) => move.dx !== 0 || move.dy !== 0 || move.dz !== 0 || move.rz % 360 !== 0)
    .map(({ object, move }) => ({
      object,
      cell: move.cell,
      from: move.at,
      offset: [move.dx, move.dy, move.dz],
      turn: move.rz,
    }));
}

/** How many places characters can no longer reach after the move, and how many only by a long way. */
export function reachLost(paths: MovedPaths): { lost: number; longer: number } {
  const changes = paths.reach.changes;
  return {
    lost: changes.filter((change) => change.outcome !== "longer").length,
    longer: changes.filter((change) => change.outcome === "longer").length,
  };
}

/**
 * `overlay` with what the move does drawn on top: where the carried paths
 * were and what is taken out in red, where they now stand and what is laid
 * in green. Only while the paths mode draws (its groups are there).
 */
export function withCarried(
  overlay: PathsOverlay | null,
  paths: MovedPaths | null | undefined,
): PathsOverlay | null {
  if (overlay?.groups === undefined || paths === null || paths === undefined) {
    return overlay;
  }
  const meshes = paths.navmeshes;
  return {
    ...overlay,
    removed: [...overlay.removed, ...meshes.flatMap((mesh) => mesh.removed)],
    added: [...overlay.added, ...meshes.flatMap((mesh) => [...mesh.added, ...(mesh.moved ?? [])])],
  };
}
