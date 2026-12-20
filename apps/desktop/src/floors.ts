// The floors of an interior, read from its paths (ADR 0106 amendment): the
// paths are drawn over everything, so those of the floor above and below a
// room show through its ceiling and floor. The view therefore shows one
// floor's paths at a time. Floors are not stored anywhere in a cell; they
// are where walkable ground gathers: a floor is a height at which a lot of
// path lies, the stairs between two floors hold little of it.

/** A point of path that says at what height ground lies, with how much ground. */
export interface HeightSample {
  /** Height, in game units. */
  z: number;
  /** How much ground it stands for; the area of a triangle, one for a mark. */
  weight: number;
}

/** How tall a band is that heights are gathered in, in game units. */
const BAND = 32;

/**
 * A band holds a floor when it has at least this share of the ground of
 * the band with the most. A stairway holds far less than a landing.
 */
const FLOOR_SHARE = 0.12;

/** Floors closer than this are one floor (a raised stage, a step, a slope), in game units. */
const LEAST_APART = 160;

/**
 * How far above the ground the camera's focus may be and still belong to
 * that floor: an object standing on it, a table, a lamp, a head.
 */
const REACH = 96;

/** A little room around a boundary, so that ground exactly on it is not lost, in game units. */
const EDGE = 8;

/** Where one floor ends and the next begins. */
export interface FloorLevels {
  /** The lowest height of each floor, from the lowest floor up; the first is the bottom of everything. */
  from: number[];
}

/** The horizontal area of a triangle of nine numbers, and the height of its middle. */
function triangleSample(corners: ArrayLike<number>, at: number): HeightSample | null {
  const [ax, ay, az, bx, by, bz, cx, cy, cz] = [0, 1, 2, 3, 4, 5, 6, 7, 8].map(
    (offset) => corners[at + offset] ?? Number.NaN,
  ) as [number, number, number, number, number, number, number, number, number];
  const weight = Math.abs((bx - ax) * (cy - ay) - (cx - ax) * (by - ay)) / 2;
  const z = (az + bz + cz) / 3;
  if (!Number.isFinite(weight) || !Number.isFinite(z)) {
    return null;
  }
  // A wall or a sliver stands for no ground; a tiny share keeps it from being nothing.
  return { z, weight: Math.max(weight, 1) };
}

/** The samples of triangles given as runs of nine numbers. */
export function samplesOfTriangles(runs: readonly ArrayLike<number>[]): HeightSample[] {
  const samples: HeightSample[] = [];
  for (const corners of runs) {
    for (let at = 0; at + 8 < corners.length; at += 9) {
      const sample = triangleSample(corners, at);
      if (sample !== null) {
        samples.push(sample);
      }
    }
  }
  return samples;
}

/** The samples of marks given as runs of three numbers. */
export function samplesOfPoints(runs: readonly ArrayLike<number>[]): HeightSample[] {
  const samples: HeightSample[] = [];
  for (const points of runs) {
    for (let at = 0; at + 2 < points.length; at += 3) {
      const z = points[at + 2] ?? Number.NaN;
      if (Number.isFinite(z)) {
        samples.push({ z, weight: 1 });
      }
    }
  }
  return samples;
}

/**
 * The floors of what the samples say: bands of height that hold a good
 * share of the ground, bands near each other counted as one floor. One
 * floor, or none, comes out as no floors at all (an empty list): there is
 * nothing to cut.
 */
export function floorLevels(
  samples: readonly HeightSample[],
  share: number = FLOOR_SHARE,
  landings = true,
): FloorLevels {
  const bands = new Map<number, number>();
  for (const { z, weight } of samples) {
    const band = Math.floor(z / BAND);
    bands.set(band, (bands.get(band) ?? 0) + weight);
  }
  const most = Math.max(0, ...bands.values());
  const strong = [...bands.entries()]
    .filter(
      ([band, weight]) =>
        weight >= most * share || (landings && isLanding(bands, band, weight, most)),
    )
    .map(([band]) => band)
    .sort((a, b) => a - b);
  const from: number[] = [];
  let last: number | null = null;
  for (const band of strong) {
    if (last === null || (band - last) * BAND > LEAST_APART) {
      from.push(band * BAND);
    }
    last = band;
  }
  return { from: from.length > 1 ? from : [] };
}

/** How many bands to each side a landing is compared with. */
const LANDING_REACH = 3;

/** The least share of the ground of the strongest band that a small landing holds. */
const LANDING_SHARE = 0.03;

/** How many times more ground a landing holds than the bands around it, on average. */
const LANDING_PEAK = 2.5;

/**
 * Whether a band that holds little ground next to the strongest is still a
 * floor: a landing, a gallery, a small upper room. It stands out from the
 * bands around it, as a stairway does not (its ground is spread evenly over
 * its heights). This keeps a small floor above a big one from being lost.
 */
function isLanding(
  bands: ReadonlyMap<number, number>,
  band: number,
  weight: number,
  most: number,
): boolean {
  if (weight < most * LANDING_SHARE) {
    return false;
  }
  let around = 0;
  for (let step = -LANDING_REACH; step <= LANDING_REACH; step++) {
    if (step !== 0) {
      around += bands.get(band + step) ?? 0;
    }
  }
  return weight >= (around / (2 * LANDING_REACH)) * LANDING_PEAK;
}

/**
 * The floors of a place from whatever says where its ground is, all nets
 * and marks together, never one net that a display mode leaves: the paths
 * of every plugin and of a repair, and where they show fewer than two floors the
 * heights the objects stand at (a stricter share, for ceilings and chandeliers hang
 * among them).
 */
export function floorsOfPlace(
  paths: readonly HeightSample[],
  objects: readonly HeightSample[],
): FloorLevels {
  const fromPaths = floorLevels(paths);
  if (floorCount(fromPaths) > 0) {
    return fromPaths;
  }
  // Paths on one floor, or none: a room whose objects stand on several
  // floors still has them (a repair net below, nothing above).
  const fromObjects = floorLevels(objects, OBJECT_SHARE, false);
  return floorCount(fromObjects) > 0 ? fromObjects : fromPaths;
}

/** The share of objects a height needs to count as a floor, where objects are all there is. */
const OBJECT_SHARE = 0.2;

/** The samples of objects, by their heights: one each. */
export function samplesOfHeights(heights: Iterable<number>): HeightSample[] {
  const samples: HeightSample[] = [];
  for (const z of heights) {
    if (Number.isFinite(z)) {
      samples.push({ z, weight: 1 });
    }
  }
  return samples;
}

/**
 * The floors of the old paths of a place that a new net leaves bare, from
 * 0: floors where triangles were taken out and none was laid. Triangles are
 * three corners of three numbers. Where the old paths lay on one floor: floor 0 if nothing at all was laid, else none.
 */
export function unlaidFloors(
  removed: readonly (readonly (readonly number[])[])[],
  added: readonly (readonly (readonly number[])[])[],
): number[] {
  const flat = (triangles: readonly (readonly (readonly number[])[])[]) =>
    triangles.map((triangle) =>
      triangle.slice(0, 3).flatMap((corner) => [corner[0] ?? 0, corner[1] ?? 0, corner[2] ?? 0]),
    );
  const old = samplesOfTriangles(flat(removed));
  const levels = floorLevels(old);
  const count = floorCount(levels);
  if (count < 2) {
    // One floor: bare only where the relay laid nothing at all.
    return removed.length > 0 && added.length === 0 ? [0] : [];
  }
  const fresh = samplesOfTriangles(flat(added));
  const bare: number[] = [];
  for (let floor = 0; floor < count; floor++) {
    const [low, high] = floorSlice(levels, floor);
    const within = (sample: HeightSample) => sample.z >= low && sample.z < high;
    if (old.some(within) && !fresh.some(within)) {
      bare.push(floor);
    }
  }
  return bare;
}

/** How many floors there are to look at; 0 where there is nothing to choose from. */
export function floorCount(levels: FloorLevels): number {
  return levels.from.length;
}

/** The floor, from 0, that a height belongs to: the highest whose ground is not above it. */
export function floorAt(levels: FloorLevels, z: number): number {
  let found = 0;
  levels.from.forEach((from, index) => {
    if (z + REACH >= from) {
      found = index;
    }
  });
  return found;
}

/**
 * What a floor shows, as the heights it spans: from its own ground up to
 * the ground of the next floor, so that the stairs up are part of it. The
 * lowest floor reaches down to nothing, the highest up to nothing.
 */
export function floorSlice(levels: FloorLevels, floor: number): [number, number] {
  const from = floor <= 0 ? undefined : levels.from[floor];
  const next = levels.from[floor + 1];
  return [
    from === undefined ? Number.NEGATIVE_INFINITY : from - EDGE,
    next === undefined ? Number.POSITIVE_INFINITY : next - EDGE,
  ];
}

/** Where the camera looks when a floor is chosen: just above its ground, in game units. */
export function floorFocus(levels: FloorLevels, floor: number): number {
  return (levels.from[floor] ?? 0) + REACH / 2;
}

/** A floor one up or down, kept among the floors. */
export function neighbour(levels: FloorLevels, floor: number, step: 1 | -1): number {
  return Math.min(floorCount(levels) - 1, Math.max(0, floor + step));
}

/** What a paths overlay is made of, as far as floors are concerned. */
export interface FloorSource {
  /** Groups of triangles, nine numbers each. */
  groups?: readonly { corners: ArrayLike<number> }[];
  /** Triangles of a repair, three corners of three numbers. */
  removed: readonly (readonly (readonly number[])[])[];
  added: readonly (readonly (readonly number[])[])[];
  /** Marks, three numbers each. */
  marks?: readonly { points: ArrayLike<number> }[];
}

/**
 * The samples of an overlay: its triangles where it has any, else its marks
 * (the ways characters walk are drawn as lines, with marks for the doors).
 */
export function samplesOfOverlay(overlay: FloorSource | null): HeightSample[] {
  if (overlay === null) {
    return [];
  }
  const repair = [...overlay.removed, ...overlay.added].map((triangle) =>
    triangle.slice(0, 3).flatMap((corner) => [corner[0] ?? 0, corner[1] ?? 0, corner[2] ?? 0]),
  );
  const triangles = samplesOfTriangles([
    ...(overlay.groups ?? []).map((group) => group.corners),
    ...repair,
  ]);
  return triangles.length > 0
    ? triangles
    : samplesOfPoints((overlay.marks ?? []).map((kind) => kind.points));
}
