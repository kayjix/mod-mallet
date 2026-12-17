// The paths of a place laid anew after the patch (package 2C): one choice
// `pathbuild:relay|<place>` per place, the value the JSON of the build with
// its relay. The world after the patch (what it hides and moves) is not kept
// in the choice: the plugin of paths takes it from the patch when it is
// written, and the check before takes it from the decisions as they are.
// Pure, so that the tests and every page read it alike.

import type {
  ObjectMove,
  ObjectRef,
  PathBuild,
  PathBuildCheck,
} from "./generated/path-build-check";
import type { LostPlace, PathConflict, PathStack } from "./generated/rendered-report";
import { objectMovesOf } from "./moves.ts";
import { objectsOf, type Pair, type PatchChoices } from "./patch.ts";

/** How far the generator can be trusted with a result. */
export type Tier = NonNullable<PathBuildCheck["quality"]>["tier"];

/**
 * How far around the objects or places of a conflict the region reaches, in
 * game units. The engine's number (`AROUND_PLACES` in `relay_proposal.rs`).
 */
export const RELAY_MARGIN = 512;

/** Where a region lies: the place and what says where. */
export interface RelayArea {
  location: PathBuild["location"];
  /** The objects in conflict there, whose place and size say where the region is. */
  objects?: ObjectRef[];
  /** Points (east, north) that belong to the region too: the places that were lost. */
  points?: [number, number][];
}

/** The box (west, south, east, north) around `points` and `margin` more on each side; null without points. */
export function boxAround(
  points: readonly (readonly [number, number])[],
  margin: number,
): [number, number, number, number] | null {
  if (points.length === 0) {
    return null;
  }
  let west = Number.POSITIVE_INFINITY;
  let south = Number.POSITIVE_INFINITY;
  let east = Number.NEGATIVE_INFINITY;
  let north = Number.NEGATIVE_INFINITY;
  for (const [x, y] of points) {
    west = Math.min(west, x);
    south = Math.min(south, y);
    east = Math.max(east, x);
    north = Math.max(north, y);
  }
  return [
    Math.floor(west - margin),
    Math.floor(south - margin),
    Math.ceil(east + margin),
    Math.ceil(north + margin),
  ];
}

/** The build that lays the paths of `area` anew. Without `world`, as it is kept in a choice. */
export function relayBuild(
  area: RelayArea,
  world?: { hidden: ObjectRef[]; moves: ObjectMove[] },
): PathBuild {
  const within = boxAround(area.points ?? [], RELAY_MARGIN);
  return {
    location: area.location,
    plugin: "",
    objects: [...(area.objects ?? [])].sort(
      (a, b) => a.plugin.localeCompare(b.plugin) || a.localId - b.localId,
    ),
    relay: {
      ...(world === undefined ? {} : { hidden: world.hidden, moves: world.moves }),
      ...(within === null ? {} : { within }),
    },
  };
}

/** What the decisions hide and move: the world the paths are laid for. */
export function worldOf(pairs: Pair[], choices: PatchChoices) {
  return { hidden: objectsOf(pairs, choices), moves: objectMovesOf(choices) };
}

/** The region of a stacked place: both sides' triangles that lie over each other. */
export function stackArea(stack: PathStack): RelayArea {
  const corners = [...stack.firstTriangles, ...stack.secondTriangles].flat();
  return {
    location: stack.location,
    points: corners.map(([x, y]) => [x, y]),
  };
}

/** The region of a mesh where places were lost: those places. */
export function lostArea(location: PathBuild["location"], lost: readonly LostPlace[]): RelayArea {
  return {
    location,
    points: lost.map((place) => [place.destination.position[0], place.destination.position[1]]),
  };
}

/** The tier of a check, when the generator rated it. */
export function tierOf(check: PathBuildCheck): Tier | null {
  return check.quality?.tier ?? null;
}

/**
 * The region of a place file: the objects in its collisions, the places lost
 * on its broken meshes and the triangles of its stacked paths. Null where
 * nothing says where.
 */
export function placeArea(file: {
  place: PathBuild["location"];
  spots: readonly { spot: { parts?: readonly { object: ObjectRef }[] } }[];
  conflicts: readonly { state?: { type: string; lost?: readonly LostPlace[] } | null }[];
  stacks: readonly PathStack[];
}): RelayArea | null {
  const objects = file.spots.flatMap((entry) =>
    (entry.spot.parts ?? []).map((part) => part.object),
  );
  const points: [number, number][] = [
    ...file.stacks.flatMap((stack) => stackArea(stack).points ?? []),
    ...file.conflicts.flatMap((conflict) =>
      conflict.state?.type === "broken"
        ? (conflict.state.lost ?? []).map((place): [number, number] => [
            place.destination.position[0],
            place.destination.position[1],
          ])
        : [],
    ),
  ];
  if (objects.length === 0 && points.length === 0) {
    return null;
  }
  return { location: file.place, objects, points };
}

/**
 * How far from a move the paths conflicts of its cell are taken into the
 * region, in game units (about 29 m). The engine owns this rule
 * (`conflict_points`, `CONFLICT_REACH` in `relay_proposal.rs`); the window
 * keeps a copy because a choice is a key it must make at once, and a test
 * reads one file of cases (`crates/mallet-engine/tests/data/conflict-points.json`)
 * with both, so that they cannot drift apart.
 */
export const CONFLICT_REACH = 2048;

const sameLocation = (a: PathBuild["location"], b: PathBuild["location"]) =>
  a.type === "exterior"
    ? b.type === "exterior" && a.world === b.world && a.x === b.x && a.y === b.y
    : b.type === "interior" && a.cell === b.cell;

/**
 * The points of the paths conflicts of a cell near a move (package 16): the
 * places lost on its broken meshes and the corners of its stacked
 * triangles, within {@link CONFLICT_REACH} of `around`. The region of the
 * moved objects takes them in, so that laying the paths anew joins what
 * the two mods laid there, not only what lies under the objects.
 */
export function conflictPoints(
  location: PathBuild["location"],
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
    for (const [x, y] of stackArea(stack).points ?? []) {
      if (near(x, y)) {
        points.push([x, y]);
      }
    }
  }
  return points;
}
