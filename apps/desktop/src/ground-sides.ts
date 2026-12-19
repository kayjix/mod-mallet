// Seeing the land and the water from below: the camera may go under the
// water or under the ground, to look at what lies there (a sea floor, a
// net of paths buried under a harbour). What is seen from below must not
// shut the view: the top of the land and of the water is drawn as always,
// the underside faintly, in a pass of its own. The rules live here, the
// shaders of the layers carry them out.

/**
 * Which side of the land and the water a pass draws: both as they are
 * (the layers' own, as before), only the top (what is seen from above),
 * or only the underside, faintly.
 */
export type GroundSide = 0 | 1 | 2;

export const BOTH_SIDES: GroundSide = 0;
export const TOP_ONLY: GroundSide = 1;
export const UNDERSIDE_ONLY: GroundSide = 2;

/** How much of the picture the underside of land and of water keeps. */
export const UNDERSIDE_ALPHA = { land: 0.16, water: 0.28 } as const;

/**
 * Whether the camera is under a surface: at `eye` below the highest of the
 * surfaces' heights there (null where one is not known). Only then is a pass
 * for the undersides worth drawing.
 */
export function isBelowSurface(eye: number, surfaces: readonly (number | null)[]): boolean {
  return surfaces.some((height) => height !== null && Number.isFinite(height) && eye < height);
}
