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

/** The hits a cut leaves: those at or below it, in their order. */
export function hitsBelowCut<T>(
  hits: readonly T[],
  heightOf: (hit: T) => number,
  cut: number | null,
): T[] {
  return hits.filter((hit) => !isCutAway(heightOf(hit), cut));
}

/**
 * The height the shaders compare with: a height far beyond any place where
 * there is no cut, as a uniform cannot hold infinity.
 */
export const NO_CUT = 1e9;

/** The height to give the shaders for a cut (or none). */
export function shaderCut(cut: number | null): number {
  return cut === null ? NO_CUT : cut;
}
