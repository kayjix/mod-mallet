// The physics of the loose hammer (the logo's mallet after it was hit too
// often): falling, bouncing off the edges of the window, being thrown.
// Pure functions, so that the throw can be tested without a window.

/** Pixels per second squared the hammer falls with. */
export const GRAVITY = 2400;
/** How much speed is left after hitting the floor, a wall or the ceiling. */
export const FLOOR_BOUNCE = 0.45;
export const WALL_BOUNCE = 0.6;
/** Below this speed the hammer counts as lying still. */
export const RESTING = 30;
/** The fastest throw, in pixels per second. */
export const MAX_THROW = 3200;
/** Only what the pointer did in this long decides the throw. */
export const VELOCITY_WINDOW_MS = 80;
/** A pointer that has not moved for this long is at rest. */
export const POINTER_REST_MS = 50;

/** One place the pointer carried the hammer to. */
export interface Sample {
  t: number;
  x: number;
  y: number;
}

/** The hammer's state: offsets from where the logo is, an angle in degrees. */
export interface Body {
  x: number;
  y: number;
  vx: number;
  vy: number;
  angle: number;
  spin: number;
}

/** Where the logo's box is, how large it is, and how large the window. */
export interface Frame {
  left: number;
  top: number;
  size: number;
  width: number;
  height: number;
}

/** The hammer's outline in the logo's 512 box, as it is drawn (see `Hammer`). */
const OUTLINE: readonly [number, number][] = [
  [-122, -56],
  [122, -56],
  [131.5, 0],
  [122, 56],
  [-122, 56],
  [-131.5, 0],
  [-17, 80],
  [17, 80],
  [-25, 321],
  [25, 321],
  [0, 346],
];
const HAMMER_SCALE = 0.9341;
const HAMMER_ROTATION = Math.PI / 4;
const HAMMER_ORIGIN: [number, number] = [307.2, 204.8];

/** How far the hammer reaches from the centre of its box in each direction. */
export interface Extent {
  left: number;
  right: number;
  up: number;
  down: number;
}

/** The reach of the rotated hammer, in pixels, for a box of `size` pixels. */
export function extentOf(angleDegrees: number, size: number): Extent {
  const turn = (angleDegrees * Math.PI) / 180;
  const cos = Math.cos(turn);
  const sin = Math.sin(turn);
  const k = size / 512;
  let left = 0;
  let right = 0;
  let up = 0;
  let down = 0;
  for (const [px, py] of OUTLINE) {
    // Into the logo's box, relative to its centre.
    const r = Math.cos(HAMMER_ROTATION);
    const s = Math.sin(HAMMER_ROTATION);
    const bx = (px * r - py * s) * HAMMER_SCALE + HAMMER_ORIGIN[0] - 256;
    const by = (px * s + py * r) * HAMMER_SCALE + HAMMER_ORIGIN[1] - 256;
    // Then turned with the box.
    const x = (bx * cos - by * sin) * k;
    const y = (bx * sin + by * cos) * k;
    // A pixel of margin for the strokes and the antialiasing.
    left = Math.max(left, -x);
    right = Math.max(right, x);
    up = Math.max(up, -y);
    down = Math.max(down, y);
  }
  return { left: left + 1, right: right + 1, up: up + 1, down: down + 1 };
}

/** The offsets the hammer may have so that it stays wholly inside the window. */
export interface Bounds {
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
}

function between(low: number, high: number): [number, number] {
  // A window smaller than the hammer: it sits in the middle.
  return low <= high ? [low, high] : [(low + high) / 2, (low + high) / 2];
}

/** The window's edges as offsets, from the rotated hammer's real reach. */
export function boundsOf(angleDegrees: number, frame: Frame): Bounds {
  const reach = extentOf(angleDegrees, frame.size);
  const cx = frame.left + frame.size / 2;
  const cy = frame.top + frame.size / 2;
  const [minX, maxX] = between(reach.left - cx, frame.width - cx - reach.right);
  const [minY, maxY] = between(reach.up - cy, frame.height - cy - reach.down);
  return { minX, maxX, minY, maxY };
}

/** Keeps a position inside the window's edges. */
export function clampInside(
  body: Pick<Body, "x" | "y" | "angle">,
  frame: Frame,
): { x: number; y: number } {
  const b = boundsOf(body.angle, frame);
  return {
    x: Math.min(b.maxX, Math.max(b.minX, body.x)),
    y: Math.min(b.maxY, Math.max(b.minY, body.y)),
  };
}

function limit(value: number): number {
  return Math.max(-MAX_THROW, Math.min(MAX_THROW, value));
}

/**
 * The speed a released hammer flies away with, from the last moments of
 * the drag only. A pointer that rested before the release throws nothing,
 * however fast it moved before.
 */
export function releaseVelocity(
  samples: readonly Sample[],
  now: number,
): { vx: number; vy: number } {
  const recent = samples.filter((sample) => now - sample.t <= VELOCITY_WINDOW_MS);
  const first = recent[0];
  const last = recent[recent.length - 1];
  if (first === undefined || last === undefined || now - last.t > POINTER_REST_MS) {
    return { vx: 0, vy: 0 };
  }
  // One sample is not a movement; a very short span would blow tiny jitter up.
  const seconds = Math.max(last.t - first.t, 16) / 1000;
  if (recent.length < 2) {
    return { vx: 0, vy: 0 };
  }
  return { vx: limit((last.x - first.x) / seconds), vy: limit((last.y - first.y) / seconds) };
}

/** Adds a sample and drops those too old to matter. */
export function pushSample(samples: readonly Sample[], sample: Sample): Sample[] {
  return [...samples.filter((old) => sample.t - old.t <= VELOCITY_WINDOW_MS), sample];
}

/** Whether the hammer lies still on the floor. */
export function isResting(body: Body, frame: Frame): boolean {
  const b = boundsOf(body.angle, frame);
  return (
    body.y >= b.maxY - 0.5 &&
    Math.hypot(body.vx, body.vy) <= RESTING &&
    Math.abs(body.spin) <= RESTING
  );
}

/** One step of the fall. Returns a new body; at rest it returns the body unmoved. */
export function stepBody(body: Body, dt: number, frame: Frame): Body {
  let { x, y, vx, vy, angle, spin } = body;
  vy += GRAVITY * dt;
  x += vx * dt;
  y += vy * dt;
  angle += spin * dt;
  const b = boundsOf(angle, frame);
  let floor = false;
  if (y >= b.maxY) {
    y = b.maxY;
    vy = Math.abs(vy) < RESTING * 4 ? 0 : -vy * FLOOR_BOUNCE;
    vx *= 0.8;
    spin *= 0.6;
    floor = true;
  }
  if (y < b.minY) {
    y = b.minY;
    vy = -vy * WALL_BOUNCE;
  }
  if (x < b.minX || x > b.maxX) {
    x = Math.min(b.maxX, Math.max(b.minX, x));
    vx = -vx * WALL_BOUNCE;
    spin = -spin * 0.7;
  }
  if (floor && vy === 0) {
    // Lying on the floor: it slides to a stop.
    const friction = 0.0015 ** dt;
    vx *= friction;
    spin *= friction;
  }
  const next = { x, y, vx, vy, angle, spin };
  if (floor && vy === 0 && Math.hypot(vx, vy) <= RESTING && Math.abs(spin) <= RESTING) {
    // It has come to rest: nothing moves any more.
    return { ...next, vx: 0, vy: 0, spin: 0 };
  }
  return next;
}
