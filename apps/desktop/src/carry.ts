// What a moved group takes along because it stands on it (the harbour
// rule, package 16): a furniture, an idle marker, an X marker or spawn
// marker, or a placed character comes along when its foot point lies within
// CARRY_REACH game units above a level surface of a moved model and no
// closer surface of something that stays (or the land) lies between. A
// marker to lean on beside a wall stays, a chair on a deck comes. Where
// nothing at all lies under the foot, a link to a moved object decides.
// Pure: the views bring the triangles as they stand in the world. The engine
// has the same rule in `mallet-analysis/src/carry.rs`, with the same numbers.

/** How far above a surface a foot may be and still stand on it, in game units (about 45 cm). */
export const CARRY_REACH = 32;
/** How far a foot may sink below the surface it stands on, in game units. */
export const CARRY_SINK = 8;
/** A surface is level enough to stand on from this share of its normal pointing up or down (60 degrees). */
export const LEVEL = 0.5;
/** Two surfaces closer than this are one, and the moved one wins. */
const SAME = 1;
/** Side of the squares triangles are sorted into, in game units. */
const SQUARE = 128;

/** A point in the world, east, north, up. */
export type Point = readonly [number, number, number];
/** A triangle in the world. */
export type Triangle = readonly [Point, Point, Point];

/** What a foot point stands on. */
export type Support = "moved" | "stays" | "nothing";

/** Whether a triangle is level enough to stand on. Meshes do not agree which way they wind, so the side it faces is not asked. */
export function isLevel(triangle: Triangle): boolean {
  const [a, b, c] = triangle;
  const u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]] as const;
  const v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]] as const;
  const normal = [
    u[1] * v[2] - u[2] * v[1],
    u[2] * v[0] - u[0] * v[2],
    u[0] * v[1] - u[1] * v[0],
  ] as const;
  const length = Math.hypot(...normal);
  return length > 1e-9 && Math.abs(normal[2]) / length >= LEVEL;
}

/** The height of a triangle's plane over (x, y), where the point lies inside it seen from above. */
export function heightAt(triangle: Triangle, x: number, y: number): number | null {
  const [a, b, c] = triangle;
  const det = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
  if (Math.abs(det) < 1e-9) {
    return null;
  }
  const l1 = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / det;
  const l2 = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / det;
  const l3 = 1 - l1 - l2;
  const edge = -0.01;
  return l1 >= edge && l2 >= edge && l3 >= edge ? l1 * a[2] + l2 * b[2] + l3 * c[2] : null;
}

const squareOf = (value: number) => Math.floor(value / SQUARE);

/** The level surfaces around a moved group, to ask what a point stands on. */
export class Surfaces {
  private readonly triangles: { triangle: Triangle; moved: boolean }[] = [];
  private readonly squares = new Map<string, number[]>();
  /** Triangles spanning more than 64 squares each way: asked for every foot point. */
  private readonly wide: number[] = [];

  /** Adds the triangles of one model as placed in the world; `moved` says whether it goes with the group. */
  add(triangles: Iterable<Triangle>, moved: boolean): void {
    for (const triangle of triangles) {
      if (!isLevel(triangle)) {
        continue;
      }
      const at = this.triangles.length;
      this.triangles.push({ triangle, moved });
      const xs = triangle.map((corner) => corner[0]);
      const ys = triangle.map((corner) => corner[1]);
      const x0 = squareOf(Math.min(...xs));
      const x1 = squareOf(Math.max(...xs));
      const y0 = squareOf(Math.min(...ys));
      const y1 = squareOf(Math.max(...ys));
      // A very wide triangle must not fill the table, and must not be forgotten either.
      if (x1 - x0 > 64 || y1 - y0 > 64) {
        this.wide.push(at);
        continue;
      }
      for (let x = x0; x <= x1; x++) {
        for (let y = y0; y <= y1; y++) {
          const key = `${x},${y}`;
          const list = this.squares.get(key);
          if (list === undefined) {
            this.squares.set(key, [at]);
          } else {
            list.push(at);
          }
        }
      }
    }
  }

  /**
   * What a foot point stands on: the highest surface, the land included,
   * at most CARRY_REACH below it and at most CARRY_SINK above it.
   */
  support(foot: Point, land: number | null): Support {
    const [x, y, z] = foot;
    let best: { height: number; moved: boolean } | null = null;
    const offer = (height: number, moved: boolean) => {
      if (height < z - CARRY_REACH || height > z + CARRY_SINK) {
        return;
      }
      if (best === null) {
        best = { height, moved };
      } else if (Math.abs(height - best.height) <= SAME) {
        best = { height: Math.max(best.height, height), moved: best.moved || moved };
      } else if (height > best.height) {
        best = { height, moved };
      }
    };
    if (land !== null) {
      offer(land, false);
    }
    const near = this.squares.get(`${squareOf(x)},${squareOf(y)}`) ?? [];
    for (const at of [...near, ...this.wide]) {
      const entry = this.triangles[at];
      const height = entry === undefined ? null : heightAt(entry.triangle, x, y);
      if (entry !== undefined && height !== null) {
        offer(height, entry.moved);
      }
    }
    const found = best as { height: number; moved: boolean } | null;
    return found === null ? "nothing" : found.moved ? "moved" : "stays";
  }

  /** Whether a thing with its foot at `foot` comes along. */
  carries(foot: Point, land: number | null, linkedToMoved: boolean): boolean {
    const support = this.support(foot, land);
    return support === "moved" || (support === "nothing" && linkedToMoved);
  }
}

/** The level triangles of a model's shapes, nine numbers each, in the model's own space. */
export function levelTriangles(
  shapes: readonly { positions: Float32Array; indices: Uint32Array }[],
): Float32Array {
  const out: number[] = [];
  for (const { positions, indices } of shapes) {
    for (let at = 0; at + 2 < indices.length; at += 3) {
      const first = (indices[at] ?? 0) * 3;
      const second = (indices[at + 1] ?? 0) * 3;
      const third = (indices[at + 2] ?? 0) * 3;
      const ax = positions[first] ?? 0;
      const ay = positions[first + 1] ?? 0;
      const az = positions[first + 2] ?? 0;
      const bx = positions[second] ?? 0;
      const by = positions[second + 1] ?? 0;
      const bz = positions[second + 2] ?? 0;
      const cx = positions[third] ?? 0;
      const cy = positions[third + 1] ?? 0;
      const cz = positions[third + 2] ?? 0;
      // As `isLevel` has it, without the arrays.
      const ux = bx - ax;
      const uy = by - ay;
      const uz = bz - az;
      const vx = cx - ax;
      const vy = cy - ay;
      const vz = cz - az;
      const nx = uy * vz - uz * vy;
      const ny = uz * vx - ux * vz;
      const nz = ux * vy - uy * vx;
      const length = Math.hypot(nx, ny, nz);
      if (length > 1e-9 && Math.abs(nz) / length >= LEVEL) {
        out.push(ax, ay, az, bx, by, bz, cx, cy, cz);
      }
    }
  }
  return new Float32Array(out);
}

/** The triangles of a model as `matrix` (column by column, with scale) places them. */
export function placedTriangles(tops: Float32Array, matrix: ArrayLike<number>): Triangle[] {
  const m = (index: number) => matrix[index] ?? 0;
  const place = (at: number): Point => {
    const x = tops[at] ?? 0;
    const y = tops[at + 1] ?? 0;
    const z = tops[at + 2] ?? 0;
    return [
      m(0) * x + m(4) * y + m(8) * z + m(12),
      m(1) * x + m(5) * y + m(9) * z + m(13),
      m(2) * x + m(6) * y + m(10) * z + m(14),
    ];
  };
  const out: Triangle[] = [];
  for (let at = 0; at + 8 < tops.length; at += 9) {
    out.push([place(at), place(at + 3), place(at + 6)]);
  }
  return out;
}

/** A thing that goes with what it stands on, where the view draws it. */
export interface Carryable {
  /** The key the views know it by. */
  key: string;
  /** Its foot point. */
  foot: Point;
  /** The keys of the objects it is linked to. */
  links: readonly string[];
}

/** The box (west, south, east, north, low, high) around the points of some triangles. */
export interface Box {
  low: Point;
  high: Point;
}

/** Whether a point lies over a box, a little beside it allowed, and not higher than the box plus what a foot may stand above a surface. */
export function overBox(point: Point, box: Box, beside = 16): boolean {
  return (
    point[0] >= box.low[0] - beside &&
    point[0] <= box.high[0] + beside &&
    point[1] >= box.low[1] - beside &&
    point[1] <= box.high[1] + beside &&
    point[2] >= box.low[2] - CARRY_REACH &&
    point[2] <= box.high[2] + CARRY_REACH
  );
}

/**
 * The keys of the `things` that stand on the moved group: `moved` are the
 * keys of the group's objects (a thing that is one of them is not asked),
 * `surfaces` hold the level surfaces around it, moved and staying alike,
 * `land` gives the land's height. Things linked to a moved object that
 * stand on nothing come along as well.
 */
export function carriedKeys(
  things: readonly Carryable[],
  moved: ReadonlySet<string>,
  surfaces: Surfaces,
  land: ((x: number, y: number) => number | null) | null,
): string[] {
  return things
    .filter((thing) => {
      if (moved.has(thing.key)) {
        return false;
      }
      const linked = thing.links.some((link) => moved.has(link));
      return surfaces.carries(thing.foot, land?.(thing.foot[0], thing.foot[1]) ?? null, linked);
    })
    .map((thing) => thing.key);
}
