// The arithmetic of the ring of tools and the dials of the 3D views (ADR
// 0095): which value a dial stands on, how far a drag or the wheel turns
// it, which tool of the ring the pointer points at, and the words of a
// value (ADR 0104), the same wherever it is shown. Pure, so that a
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

/** How much wheel makes one step of a dial: a notch of most mice. */
export const WHEEL_STEP = 100;

/**
 * The steps a turn of the wheel makes, with what is left over from turns
 * too small for a step (a touchpad's): rolling away from you is more.
 * With Shift held, some systems turn the wheel sideways, so `deltaX`
 * counts where `deltaY` is still.
 */
export function wheelSteps(
  rest: number,
  deltaY: number,
  deltaX = 0,
): { steps: number; rest: number } {
  const total = rest + (deltaY !== 0 ? deltaY : deltaX);
  const turned = Math.trunc(total / WHEEL_STEP);
  return { steps: turned === 0 ? 0 : -turned, rest: total - turned * WHEEL_STEP };
}

/** The value `by` steps from `value` among `values`, staying at the ends. */
export function dialStep(values: readonly number[], value: number, by: number): number {
  const index = Math.min(values.length - 1, Math.max(0, dialIndex(values, value) + by));
  return values[index] ?? value;
}

/**
 * A dial's value in words, the same in the bar, the ring and the hint
 * (ADR 0104): "Level: 4 · This structure".
 */
export function dialLine(name: string, said: string): string {
  return `${name}: ${said}`;
}

/** The hint over the view after a dial turned: the tool, then its dial as {@link dialLine} says it. */
export function hintLine(tool: string, name: string, said: string): string {
  return name === tool ? `${tool} · ${said}` : `${tool} · ${dialLine(name, said)}`;
}

/** How many times the gestures of the dials are explained over the view before they are known. */
export const GESTURE_TIPS = 3;
