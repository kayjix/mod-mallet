// Picking pieces of path in the 3D views (ADR 0095): with the edit target
// on paths, a click finds the triangle of the navigation mesh under the
// pointer, or one of its edges where it lands near one, never an object.
// Pure: the views hand in the meshes and their matrix, the tools of paths
// (`tool-registry.ts`) get the pieces picked.

import { inverse, type PickHow, through } from "./selection.ts";

/** How far above the triangles the paths are drawn, in game units (as `paths-layer.ts` draws them). */
export const PATH_LIFT = 6;

/**
 * Near an edge: a click within this share of the triangle from an edge picks
 * the edge, at most. The three edges together then take a little over a
 * quarter of the triangle, the rest picks the triangle.
 */
export const EDGE_SHARE = 0.05;

/** How close to an edge on the screen a click picks it, in pixels. */
export const EDGE_PIXELS = 6;

/** A triangle's corners where the view draws them, for {@link edgeShareOnScreen}. */
type Corners = readonly [readonly number[], readonly number[], readonly number[]];

/**
 * How near an edge a click has to land, as a share of the triangle, so
 * that it lies within {@link EDGE_PIXELS} of the edge on the screen, and
 * never more than {@link EDGE_SHARE}: a small triangle far away is mostly
 * picked whole, a big one near by along its edges too. `size` is the
 * view's size in pixels.
 */
export function edgeShareOnScreen(
  matrix: ArrayLike<number>,
  size: [number, number],
): (corners: Corners) => number {
  return (corners) => {
    const shown = corners.map((corner) => {
      const [x, y] = through(matrix, [corner[0] ?? 0, corner[1] ?? 0, corner[2] ?? 0]);
      return [((x + 1) / 2) * size[0], ((1 - y) / 2) * size[1]] as const;
    });
    const [a, b, c] = shown;
    if (a === undefined || b === undefined || c === undefined) {
      return 0;
    }
    const twiceArea = Math.abs((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]));
    const longest = Math.max(
      Math.hypot(b[0] - a[0], b[1] - a[1]),
      Math.hypot(c[0] - b[0], c[1] - b[1]),
      Math.hypot(a[0] - c[0], a[1] - c[1]),
    );
    // The least height of the triangle on the screen: a share of it is that many pixels.
    const height = longest === 0 ? 0 : twiceArea / longest;
    return height <= 0 ? 0 : Math.min(EDGE_SHARE, EDGE_PIXELS / height);
  };
}

/** The meshes as picking needs them: their corners and triangles, as the engine reads them. */
export interface PathMeshes {
  navmeshes: readonly {
    navmesh: string;
    /** Three whole game units per corner. */
    vertices: readonly number[];
    /** Three corner numbers per triangle. */
    triangles: readonly number[];
  }[];
}

/** A piece of path picked: a triangle, or one edge of it. */
export interface PathPiece {
  /** The mesh, as `plugin:number`. */
  navmesh: string;
  /** The triangle clicked, by its number in the mesh. */
  triangle: number;
  /** For an edge: its two corners by their numbers in the mesh, the smaller first; null for the triangle. */
  edge: [number, number] | null;
}

/** A piece's key: the same edge picked from either of its triangles is one piece. */
export function pieceKey(piece: PathPiece): string {
  return piece.edge === null
    ? `${piece.navmesh}#t${piece.triangle}`
    : `${piece.navmesh}#e${piece.edge[0]}-${piece.edge[1]}`;
}

/** A ray through the view: where it starts and which way it goes, in the view's own units. */
export interface Ray {
  origin: [number, number, number];
  direction: [number, number, number];
}

/** The ray through a point of the screen, `-1` to `1` across; null where the matrix has no inverse. */
export function rayAt(matrix: ArrayLike<number>, screen: [number, number]): Ray | null {
  const back = inverse(matrix);
  if (back === null) {
    return null;
  }
  const near = through(back, [screen[0], screen[1], -1]);
  const far = through(back, [screen[0], screen[1], 1]);
  return {
    origin: near,
    direction: [far[0] - near[0], far[1] - near[1], far[2] - near[2]],
  };
}

/**
 * A corner of a mesh where the views draw it: a game unit as `1 / unit`
 * of their own, heights raised `raise` times and lifted as the paths are.
 */
export function drawnAt(
  vertices: readonly number[],
  corner: number,
  unit: number,
  raise: number,
): [number, number, number] {
  return [
    (vertices[corner * 3] ?? 0) / unit,
    (vertices[corner * 3 + 1] ?? 0) / unit,
    (((vertices[corner * 3 + 2] ?? 0) + PATH_LIFT) / unit) * raise,
  ];
}

const sub = (a: readonly number[], b: readonly number[]): [number, number, number] => [
  (a[0] ?? 0) - (b[0] ?? 0),
  (a[1] ?? 0) - (b[1] ?? 0),
  (a[2] ?? 0) - (b[2] ?? 0),
];
const cross = (a: readonly number[], b: readonly number[]): [number, number, number] => [
  (a[1] ?? 0) * (b[2] ?? 0) - (a[2] ?? 0) * (b[1] ?? 0),
  (a[2] ?? 0) * (b[0] ?? 0) - (a[0] ?? 0) * (b[2] ?? 0),
  (a[0] ?? 0) * (b[1] ?? 0) - (a[1] ?? 0) * (b[0] ?? 0),
];
const dot = (a: readonly number[], b: readonly number[]) =>
  (a[0] ?? 0) * (b[0] ?? 0) + (a[1] ?? 0) * (b[1] ?? 0) + (a[2] ?? 0) * (b[2] ?? 0);

/**
 * Where `ray` meets the triangle `a`, `b`, `c` (Möller–Trumbore): how far
 * along it, and the shares of `b` and `c` in the point met; null where it
 * misses. Both sides count, as paths are seen from above and below.
 */
export function meet(
  ray: Ray,
  a: readonly number[],
  b: readonly number[],
  c: readonly number[],
): { t: number; u: number; v: number } | null {
  const ab = sub(b, a);
  const ac = sub(c, a);
  const p = cross(ray.direction, ac);
  const det = dot(ab, p);
  if (Math.abs(det) < 1e-15) {
    return null;
  }
  const s = sub(ray.origin, a);
  const u = dot(s, p) / det;
  if (u < 0 || u > 1) {
    return null;
  }
  const q = cross(s, ab);
  const v = dot(ray.direction, q) / det;
  if (v < 0 || u + v > 1) {
    return null;
  }
  const t = dot(ac, q) / det;
  return t < 0 ? null : { t, u, v };
}

/**
 * The piece of path under `ray`: the nearest triangle it meets, or its
 * edge where the point met lies within {@link EDGE_SHARE} of one. Paths
 * are drawn on top of everything, so nothing in front hides them.
 */
export function pickPiece(
  meshes: PathMeshes,
  ray: Ray,
  unit: number,
  raise: number,
  edgeShare: number | ((corners: Corners) => number) = EDGE_SHARE,
  top: number | null = null,
): PathPiece | null {
  let best: { t: number; piece: PathPiece } | null = null;
  for (const mesh of meshes.navmeshes) {
    const { vertices, triangles } = mesh;
    for (let triangle = 0; triangle * 3 + 2 < triangles.length; triangle++) {
      const corners = [0, 1, 2].map((at) => triangles[triangle * 3 + at] ?? 0);
      const [i0 = 0, i1 = 0, i2 = 0] = corners;
      const drawn: Corners = [
        drawnAt(vertices, i0, unit, raise),
        drawnAt(vertices, i1, unit, raise),
        drawnAt(vertices, i2, unit, raise),
      ];
      const found = meet(ray, drawn[0], drawn[1], drawn[2]);
      if (found === null || (best !== null && found.t >= best.t)) {
        continue;
      }
      // A point above the height cut is cut away, so it is not picked.
      if (top !== null) {
        const z = (j: number) => vertices[j * 3 + 2] ?? 0;
        const at = (1 - found.u - found.v) * z(i0) + found.u * z(i1) + found.v * z(i2);
        if (at > top) {
          continue;
        }
      }
      const share = typeof edgeShare === "number" ? edgeShare : edgeShare(drawn);
      // The shares of the three corners: an edge lies opposite the smallest.
      const shares = [1 - found.u - found.v, found.u, found.v];
      const least = Math.min(...shares);
      const opposite = shares.indexOf(least);
      let edge: [number, number] | null = null;
      if (least < share) {
        const ends = [i0, i1, i2].filter((_, at) => at !== opposite);
        const [one = 0, two = 0] = ends;
        edge = one < two ? [one, two] : [two, one];
      }
      best = { t: found.t, piece: { navmesh: mesh.navmesh, triangle, edge } };
    }
  }
  return best?.piece ?? null;
}

/**
 * The pieces picked after a click on `hit` (null: on nothing) with `how`,
 * as objects are picked (ADR 0094): a plain click picks it alone or
 * nothing, Shift adds, Ctrl takes it in or out.
 */
export function pickPieces(
  picked: readonly PathPiece[],
  hit: PathPiece | null,
  how: PickHow,
): PathPiece[] {
  if (hit === null) {
    return how === "only" ? [] : [...picked];
  }
  if (how === "only") {
    return [hit];
  }
  const key = pieceKey(hit);
  const inside = picked.some((piece) => pieceKey(piece) === key);
  if (how === "add") {
    return inside ? [...picked] : [...picked, hit];
  }
  return inside ? picked.filter((piece) => pieceKey(piece) !== key) : [...picked, hit];
}

/** The corners of a mesh's triangle, nine numbers in game units; null where it has none. */
export function triangleCorners(
  meshes: PathMeshes,
  navmesh: string,
  triangle: number,
): number[] | null {
  const mesh = meshes.navmeshes.find((one) => one.navmesh === navmesh);
  if (mesh === undefined || triangle * 3 + 2 >= mesh.triangles.length) {
    return null;
  }
  return [0, 1, 2].flatMap((at) => {
    const corner = mesh.triangles[triangle * 3 + at] ?? 0;
    return [0, 1, 2].map((axis) => mesh.vertices[corner * 3 + axis] ?? 0);
  });
}

/** The two ends of an edge, six numbers in game units; null where the mesh lacks them. */
export function edgeEnds(
  meshes: PathMeshes,
  navmesh: string,
  edge: [number, number],
): number[] | null {
  const mesh = meshes.navmeshes.find((one) => one.navmesh === navmesh);
  if (mesh === undefined) {
    return null;
  }
  const corners = edge.flatMap((corner) =>
    [0, 1, 2].map((axis) => mesh.vertices[corner * 3 + axis]),
  );
  return corners.every((value) => value !== undefined) ? (corners as number[]) : null;
}

/** How many triangles and edges are among `pieces`. */
export function countPieces(pieces: readonly PathPiece[]): { triangles: number; edges: number } {
  const edges = pieces.filter((piece) => piece.edge !== null).length;
  return { triangles: pieces.length - edges, edges };
}
