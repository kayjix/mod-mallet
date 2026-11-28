// The arithmetic of the ring of tools and the dials of the 3D views (ADR
// 0095): which value a dial stands on, how far a drag or the wheel turns
// it, and which tool of the ring the pointer points at. Pure, so that a
// test can run it.

/** The place of `value` among `values`, or of the nearest one. */
export function dialIndex(values: readonly number[], value: number): number {
  let best = 0;
  values.forEach((candidate, index) => {
    if (Math.abs(candidate - value) < Math.abs((values[best] ?? 0) - value)) {
      best = index;
    }
  });
  return best;
}

/** How many pixels of a drag up or down make one step of a level. */
export const DRAG_STEP = 28;

/** The steps a drag makes from where it started: up is more. */
export function dragSteps(startY: number, nowY: number): number {
  return Math.trunc((startY - nowY) / DRAG_STEP);
}

/** How far from the middle of the ring the pointer has to be to point at a tool, in pixels. */
export const DEAD = 24;

/**
 * The tool of a ring of `count` pointed at from its middle by `dx`, `dy`
 * (pixels, down positive), the first at the top and the rest clockwise;
 * null near the middle.
 */
export function ringIndex(dx: number, dy: number, count: number): number | null {
  if (count <= 0 || Math.hypot(dx, dy) < DEAD) {
    return null;
  }
  const angle = (Math.atan2(dx, -dy) + Math.PI * 2) % (Math.PI * 2);
  return Math.round(angle / ((Math.PI * 2) / count)) % count;
}
