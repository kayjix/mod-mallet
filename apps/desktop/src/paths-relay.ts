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
import type { LostPlace, PathStack } from "./generated/rendered-report";
import { objectMovesOf } from "./moves.ts";
import { objectsOf, type Pair, type PatchChoices } from "./patch.ts";
import type { JointsWhy } from "./paths-relay-texts.ts";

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

/**
 * The tooltip of a tier chip: what the tier means and, where some of what
 * proves the reach rests on old paths the repair put back, that too. Then, where there were corners
 * where paths met at a point only, what was done about them.
 */
export function tierTitle(
  hint: string,
  quality: PathBuildCheck["quality"],
  leansOnOld: string,
  jointsNote = "",
): string {
  const lean = (quality?.leansOnOld ?? 0) > 0 ? `${hint} ${leansOnOld}` : hint;
  return jointsNote === "" ? lean : `${lean} ${jointsNote}`;
}

/** What was done about corners where new paths met others at a point only; empty where there were none. */
export function jointsNote(
  joints: PathBuildCheck["joints"],
  say: (joined: number, left: number, why: JointsWhy) => string,
): string {
  if (joints === undefined || joints === null || joints.found === 0) {
    return "";
  }
  const left = Math.min(joints.left, joints.found);
  return say(joints.found - left, left, joints);
}

/** A tier's tooltip with the line about old paths put back, where `count` is above 0, and the one about corner gaps. */
export function leanTitle(
  hint: string,
  leansOnOld: string,
  count: number | undefined,
  jointsLine = "",
): string {
  const lean = (count ?? 0) > 0 ? `${hint} ${leansOnOld}` : hint;
  return jointsLine === "" ? lean : `${lean} ${jointsLine}`;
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
