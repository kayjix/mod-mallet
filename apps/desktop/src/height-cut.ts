// The height cut of the 3D views of rooms: everything above a chosen height
// is cut away like a section view, so that a roof or a floor stacked above
// does not hide what is below. The pure rules live here: metres and game
// units, the slider's bounds and steps, what a pick sets the cut to, and
// which hits a cut leaves out.

/** A metre is about this many game units. */
export const UNITS_PER_METRE = 70;

/** A pick sets the cut this many metres above the point picked. */
export const PICK_ABOVE_METRES = 2.5;

/** Whole metres a step of the arrow keys covers, and with Shift held. */
export const STEP_METRES = 1;
export const BIG_STEP_METRES = 5;

/** Game units to metres. */
export function unitsToMetres(units: number): number {
  return units / UNITS_PER_METRE;
}

/** Metres to game units. */
export function metresToUnits(metres: number): number {
  return metres * UNITS_PER_METRE;
}

/**
 * How many whole metres the slider spans for a place whose drawn parts
 * reach from `low` to `high` game units: at least one, so that a flat
 * place still has a slider to speak of.
 */
export function cutSpan(low: number, high: number): number {
  if (!Number.isFinite(low) || !Number.isFinite(high) || high <= low) {
    return 1;
  }
  return Math.max(1, Math.ceil(unitsToMetres(high - low)));
}

/** A cut in metres above the lowest point, kept within the slider (0 to `span`). */
export function clampMetres(metres: number, span: number): number {
  if (!Number.isFinite(metres)) {
    return span;
  }
  return Math.min(span, Math.max(0, metres));
}

/** Where the cut starts: just below the top, so that the roof is already away. */
export function startMetres(span: number): number {
  return Math.max(0, span - 1);
}

/** The height of the cut in game units, from its metres above the lowest point. */
export function cutHeight(metres: number, low: number): number {
  return low + metresToUnits(metres);
}

/**
 * The cut a pick on a point of height `pointZ` sets: `PICK_ABOVE_METRES`
 * above it, so that the floor picked and what stands on it stay.
 */
export function pickMetres(pointZ: number, low: number, span: number): number {
  return clampMetres(unitsToMetres(pointZ - low) + PICK_ABOVE_METRES, span);
}

/**
 * The cut after a key, or null where the key is not the slider's. Arrow up
 * and right go up a metre, down and left down one, with Shift five;
 * Page up and down go five; Home is the top, End the bottom.
 */
export function keyMetres(now: number, span: number, key: string, shift: boolean): number | null {
  const step = shift ? BIG_STEP_METRES : STEP_METRES;
  switch (key) {
    case "ArrowUp":
    case "ArrowRight":
      return clampMetres(now + step, span);
    case "ArrowDown":
    case "ArrowLeft":
      return clampMetres(now - step, span);
    case "PageUp":
      return clampMetres(now + BIG_STEP_METRES, span);
    case "PageDown":
      return clampMetres(now - BIG_STEP_METRES, span);
    case "Home":
      return span;
    case "End":
      return 0;
    default:
      return null;
  }
}

/** The cut after a turn of the wheel over the slider: up is up, a metre a notch. */
export function wheelMetres(now: number, span: number, deltaY: number, shift: boolean): number {
  if (deltaY === 0 || !Number.isFinite(deltaY)) {
    return now;
  }
  const step = shift ? BIG_STEP_METRES : STEP_METRES;
  return clampMetres(now + (deltaY < 0 ? step : -step), span);
}

/** The cut as words: whole metres without a decimal, else one. */
export function metresLabel(metres: number): string {
  const rounded = Math.round(metres * 10) / 10;
  return `${Number.isInteger(rounded) ? rounded : rounded.toFixed(1)} m`;
}

/** Whether a point at `z` is cut away by a cut at `cut` (none: nothing is). */
export function isCutAway(z: number, cut: number | null): boolean {
  return cut !== null && z > cut;
}

/**
 * The height the shaders compare with: a height far beyond any place where
 * there is no cut, as a uniform cannot hold infinity.
 */
export const NO_CUT = 1e9;

/**
 * How far above the line, in game units (3 m), what is faded instead of cut
 * away goes from whole to its faintest.
 */
export const FADE_RAMP = 210;

/** The share of an object that is left of it, at the faintest, above the line. */
export const FADE_LEAST = 0.15;

/** The height to give the shaders for a cut (or none). */
export function shaderCut(cut: number | null): number {
  return cut === null ? NO_CUT : cut;
}

// ---- the band: a lower end too, for the paths --------------------------------

/**
 * The cut and the band are one control: its upper end is the cut (in rooms
 * it also cuts away objects), its lower end is a second height below which
 * the paths are left out, so that a net buried deep under what is looked at
 * does not show. Outdoors both ends act on the paths only. Both are in
 * metres above the lowest point; a lower end at the bottom is no lower end.
 */
export interface Band {
  lower: number;
  upper: number;
}

/** The ends keep at least this far apart, in metres. */
export const MIN_GAP_METRES = 0.5;

/** A pick also sets the lower end this many metres below the point picked, where there is a lower end. */
export const PICK_BELOW_METRES = 1;

/** The upper end after it is set to `metres`: within the slider, above the lower end. */
export function clampUpper(metres: number, lower: number, span: number): number {
  return clampMetres(Math.max(metres, Math.min(span, lower + MIN_GAP_METRES)), span);
}

/** The lower end after it is set to `metres`: within the slider, below the upper end. */
export function clampLower(metres: number, upper: number, span: number): number {
  const most = Math.max(0, Math.min(upper - MIN_GAP_METRES, span));
  return Math.min(most, clampMetres(metres, span));
}

/** The band after a pick at height `pointZ`: the level is set as the cut is, and a lower end that is set goes with it. */
export function pickBand(pointZ: number, low: number, span: number, now: Band): Band {
  const upper = pickMetres(pointZ, low, span);
  if (now.lower <= 0) {
    return { lower: 0, upper };
  }
  return {
    lower: clampLower(unitsToMetres(pointZ - low) - PICK_BELOW_METRES, upper, span),
    upper,
  };
}

/**
 * The heights between which paths are shown, in game units; either end is
 * open where it is not set: the lower end at the bottom of the slider, the
 * upper where `upperActive` is false.
 */
export function bandSlice(band: Band, low: number, upperActive: boolean): [number, number] {
  return [
    band.lower <= 0 ? Number.NEGATIVE_INFINITY : cutHeight(band.lower, low),
    upperActive ? cutHeight(band.upper, low) : Number.POSITIVE_INFINITY,
  ];
}

/** The slice of the paths with a floor's slice: where both hold. */
export function intersect(
  a: readonly [number, number] | null,
  b: readonly [number, number] | null,
): [number, number] | null {
  if (a === null) {
    return b === null ? null : [b[0], b[1]];
  }
  if (b === null) {
    return [a[0], a[1]];
  }
  return [Math.max(a[0], b[0]), Math.min(a[1], b[1])];
}

/**
 * The lowest and highest height of corners, nine numbers (three corners)
 * a triangle, in game units; null where there are none. Several groups at
 * once are asked for with the same call.
 */
export function heightRangeOf(
  groups: readonly (ArrayLike<number> | undefined)[],
): [number, number] | null {
  let low = Number.POSITIVE_INFINITY;
  let high = Number.NEGATIVE_INFINITY;
  for (const corners of groups) {
    if (corners === undefined) {
      continue;
    }
    for (let at = 2; at < corners.length; at += 3) {
      const z = corners[at] ?? Number.NaN;
      if (Number.isFinite(z)) {
        low = Math.min(low, z);
        high = Math.max(high, z);
      }
    }
  }
  return low > high ? null : [low, high];
}

/** Two ranges as one: the lowest and the highest of both (either may be missing). */
export function joinRanges(
  a: readonly [number, number] | null,
  b: readonly [number, number] | null,
): [number, number] | null {
  if (a === null) {
    return b === null ? null : [b[0], b[1]];
  }
  if (b === null) {
    return [a[0], a[1]];
  }
  return [Math.min(a[0], b[0]), Math.max(a[1], b[1])];
}
