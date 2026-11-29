// What the tools of paths (ADR 0098) make of the pieces picked in a 3D view
// (ADR 0095): the edges and triangles the engine is to work on, an outline
// around picked edges for Fill, the cell an edit is made in, and the doors
// worth offering. Pure, so that the tests read the pieces as the views do.

import type { ObjectRef } from "./generated/rendered-report";
import type { PathEdge, PathEditLocation, PathTool, PathTriangle } from "./path-edits.ts";
import type { PathMeshes, PathPiece } from "./path-picking.ts";

/** Game units per cell side. */
const CELL = 4096;

/** How far from what is picked a door is offered, in game units: about 30 metres. */
export const DOORS_WITHIN = 2048;

/** A point in game units. */
export type Point = [number, number, number];

/** A door that can be attached or led to. */
export interface OfferedDoor {
  door: ObjectRef;
  name: string | null;
  /**
   * Whether `name` is the one players see, not the editor's; unknown where
   * the engine did not say, and then guessed from a space in the name.
   */
  spoken?: boolean;
  position: Point;
}

function meshOf(paths: PathMeshes, navmesh: string) {
  return paths.navmeshes.find((mesh) => mesh.navmesh === navmesh) ?? null;
}

function vertexOf(vertices: readonly number[], index: number): Point | null {
  const x = vertices[index * 3];
  const y = vertices[index * 3 + 1];
  const z = vertices[index * 3 + 2];
  return x === undefined || y === undefined || z === undefined ? null : [x, y, z];
}

/** A picked edge as the engine names it: its triangle and which of its three edges. */
export function edgeOf(paths: PathMeshes, piece: PathPiece): PathEdge | null {
  if (piece.edge === null) {
    return null;
  }
  const mesh = meshOf(paths, piece.navmesh);
  if (mesh === null) {
    return null;
  }
  const corners = [0, 1, 2].map((at) => mesh.triangles[piece.triangle * 3 + at]);
  const [a, b] = piece.edge;
  for (const edge of [0, 1, 2] as const) {
    const from = corners[edge];
    const to = corners[(edge + 1) % 3];
    if ((from === a && to === b) || (from === b && to === a)) {
      return { navmesh: piece.navmesh, triangle: piece.triangle, edge };
    }
  }
  return null;
}

/** The picked triangles, as the engine names them. */
export function trianglesOf(pieces: readonly PathPiece[]): PathTriangle[] {
  return pieces
    .filter((piece) => piece.edge === null)
    .map((piece) => ({ navmesh: piece.navmesh, triangle: piece.triangle }));
}

/** The picked edges, as the engine names them. */
export function edgesOf(paths: PathMeshes, pieces: readonly PathPiece[]): PathEdge[] {
  return pieces.flatMap((piece) => {
    const edge = edgeOf(paths, piece);
    return edge === null ? [] : [edge];
  });
}

/** The corners of every picked piece: an edge's two, a triangle's three. */
export function cornersOf(paths: PathMeshes, pieces: readonly PathPiece[]): Point[] {
  const found: Point[] = [];
  for (const piece of pieces) {
    const mesh = meshOf(paths, piece.navmesh);
    if (mesh === null) {
      continue;
    }
    const numbers =
      piece.edge ?? [0, 1, 2].map((at) => mesh.triangles[piece.triangle * 3 + at] ?? -1);
    for (const number of numbers) {
      const corner = vertexOf(mesh.vertices, number);
      if (corner !== null) {
        found.push(corner);
      }
    }
  }
  return found;
}

/** The middle of the picked pieces; null for none. */
export function middleOf(paths: PathMeshes, pieces: readonly PathPiece[]): Point | null {
  const corners = cornersOf(paths, pieces);
  if (corners.length === 0) {
    return null;
  }
  const sum = corners.reduce<Point>(
    (total, corner) => [total[0] + corner[0], total[1] + corner[1], total[2] + corner[2]],
    [0, 0, 0],
  );
  return [sum[0] / corners.length, sum[1] / corners.length, sum[2] / corners.length];
}

/**
 * The outline Fill covers: around the corners of the picked edges (the
 * edges of the paths around a gap), seen from above, at their heights.
 * Null where they enclose nothing.
 */
export function outlineOf(paths: PathMeshes, pieces: readonly PathPiece[]): Point[] | null {
  const edges = pieces.filter((piece) => piece.edge !== null);
  const hull = convexHull(cornersOf(paths, edges));
  return hull.length >= 3 ? hull : null;
}

/** The corners around `points` seen from above, anticlockwise; fewer than three where they lie on a line. */
export function convexHull(points: readonly Point[]): Point[] {
  const unique = [...new Map(points.map((point) => [`${point[0]},${point[1]}`, point])).values()];
  const sorted = unique.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  if (sorted.length < 3) {
    return sorted;
  }
  const cross = (o: Point, a: Point, b: Point) =>
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const half = (list: Point[]) => {
    const kept: Point[] = [];
    for (const point of list) {
      while (kept.length >= 2) {
        const last = kept[kept.length - 1];
        const before = kept[kept.length - 2];
        if (last === undefined || before === undefined || cross(before, last, point) > 0) {
          break;
        }
        kept.pop();
      }
      kept.push(point);
    }
    kept.pop();
    return kept;
  };
  const hull = [...half(sorted), ...half([...sorted].reverse())];
  return hull.length >= 3 ? hull : [];
}

/** Where an edit is made: the interior cell, or outside the cell `point` lies in. */
export function locationOf(
  place: string,
  interior: boolean,
  point: Point | null,
): PathEditLocation | null {
  if (interior) {
    return { type: "interior", cell: place };
  }
  if (point === null) {
    return null;
  }
  return {
    type: "exterior",
    world: place,
    x: Math.floor(point[0] / CELL),
    y: Math.floor(point[1] / CELL),
  };
}

/** Whether an edit's location is in the place a view shows. */
export function inPlace(location: PathEditLocation, place: string | null, interior: boolean) {
  if (place === null) {
    return false;
  }
  return interior
    ? location.type === "interior" && location.cell.toLowerCase() === place.toLowerCase()
    : location.type === "exterior" && location.world.toLowerCase() === place.toLowerCase();
}

/** The doors to offer near `at`, nearest first, each once, at most `most`. */
export function doorsNear(
  doors: readonly OfferedDoor[],
  at: Point | null,
  most = 5,
): OfferedDoor[] {
  const seen = new Set<string>();
  const distance = (door: OfferedDoor) =>
    at === null ? 0 : Math.hypot(door.position[0] - at[0], door.position[1] - at[1]);
  return [...doors]
    .filter((door) => at === null || distance(door) <= DOORS_WITHIN)
    .sort((a, b) => distance(a) - distance(b))
    .filter((door) => {
      const key = `${door.door.plugin.toLowerCase()}|${door.door.localId}`;
      if (seen.has(key)) {
        return false;
      }
      seen.add(key);
      return true;
    })
    .slice(0, most);
}

/** Why a tool cannot work on what is picked, by the key of its words. */
export type NotReady =
  | "pickEdges"
  | "pickEdgeOrDoor"
  | "pickTriangles"
  | "pickAround"
  | "chooseDoor";

/** The ids of the tools of paths. */
export type PathToolKind = "connect" | "block" | "fill" | "door";

/**
 * What the tool `kind` would do with the `pieces` picked and the `door`
 * chosen, or why it cannot.
 */
export function toolOf(
  kind: PathToolKind,
  paths: PathMeshes,
  pieces: readonly PathPiece[],
  door: ObjectRef | null,
): PathTool | NotReady {
  switch (kind) {
    case "connect": {
      const edges = edgesOf(paths, pieces);
      const [from, to] = edges;
      if (from !== undefined && to !== undefined && edges.length === 2) {
        return { type: "connect", from, to: { type: "edge", edge: to } };
      }
      if (from !== undefined && edges.length === 1 && door !== null) {
        return { type: "connect", from, to: { type: "door", door } };
      }
      return door === null ? "pickEdges" : "pickEdgeOrDoor";
    }
    case "block": {
      const triangles = trianglesOf(pieces);
      return triangles.length === 0 ? "pickTriangles" : { type: "block", triangles };
    }
    case "fill": {
      const outline = outlineOf(paths, pieces);
      return outline === null
        ? "pickAround"
        : {
            type: "fill",
            outline: outline.map((point) => point.map(Math.round) as Point),
          };
    }
    case "door": {
      if (door === null) {
        return "chooseDoor";
      }
      const triangles = trianglesOf(pieces);
      return {
        type: "attach-door",
        door,
        triangle: triangles.length === 1 ? (triangles[0] ?? null) : null,
      };
    }
  }
}

/** A door as a key: the plugin that placed it and its number there. */
export function doorKey(door: ObjectRef): string {
  return `${door.plugin.toLowerCase()}|${door.localId}`;
}

/** Whether two offered doors are the same placed door. */
export function sameDoor(a: OfferedDoor | null, b: OfferedDoor | null): boolean {
  return a !== null && b !== null && doorKey(a.door) === doorKey(b.door);
}

/**
 * A door's name as a player reads it, and the internal name beside it,
 * as the engine says which it is ("Dragonsreach", "WHIntDoor01"); where it
 * does not, a name with a space is taken for one a player reads ("Palace
 * of the Kings") and one without for the editor's, shown only as the
 * second line.
 */
export function doorWords(door: OfferedDoor): { spoken: string | null; internal: string | null } {
  const name = door.name?.trim() ?? "";
  if (name === "") {
    return { spoken: null, internal: null };
  }
  const spoken = door.spoken ?? /\s/u.test(name);
  return spoken ? { spoken: name, internal: null } : { spoken: null, internal: name };
}

/** Game units per metre. */
const UNITS_PER_METRE = 70;

/** How far apart two points are, in whole metres. */
export function metresBetween(a: Point, b: Point): number {
  return Math.round(Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]) / UNITS_PER_METRE);
}

/** The doors that kept edits attach or lead a strip to, by {@link doorKey}. */
export function doorsEdited(tools: readonly PathTool[]): Set<string> {
  const keys = new Set<string>();
  for (const tool of tools) {
    if (tool.type === "attach-door") {
      keys.add(doorKey(tool.door));
    } else if (tool.type === "connect" && tool.to.type === "door") {
      keys.add(doorKey(tool.to.door));
    }
  }
  return keys;
}

/**
 * The doors to list, and how many there are in all: those near `near`
 * (what is picked, or where the page points) as {@link doorsNear} finds
 * them, else every door, nearest to `looking` (where the view looks)
 * first; without those `left` as they are or `edited` by a kept edit.
 */
export function doorsToOffer(
  doors: readonly OfferedDoor[],
  near: Point | null,
  looking: Point | null,
  hidden: ReadonlySet<string>,
  most = 5,
): { shown: OfferedDoor[]; total: number } {
  const found = doorsNear(doors, near, Number.POSITIVE_INFINITY).filter(
    (door) => !hidden.has(doorKey(door.door)),
  );
  const sorted =
    near !== null || looking === null
      ? found
      : [...found].sort(
          (a, b) => unitsBetween(a.position, looking) - unitsBetween(b.position, looking),
        );
  return { shown: sorted.slice(0, most), total: sorted.length };
}

function unitsBetween(a: Point, b: Point): number {
  return Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
}
