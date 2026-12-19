// Free flight in the 3D views: a camera that is not on an orbit around a
// point but goes where the user sends it, to look at what is hidden, buried
// or under water. The pure rules live here: how the orbiting camera and the
// flying one stand for each other, how the mouse looks and the keys move,
// how the wheel sets the speed, and where the point in front of the camera
// is when the user goes back to orbiting. Distances are in the cells of the
// views, heights as drawn. The keys and the drawing are in `flight.tsx`.

/** A point in the views: east, north, up. */
export type Point = [number, number, number];

/** The camera the views orbit with: it looks at `target` from `distance` away. */
export interface OrbitCamera {
  target: Point;
  distance: number;
  /** Turned from north, clockwise. */
  yaw: number;
  /** Raised above the horizon; below it the camera looks up from under. */
  pitch: number;
}

/** The flying camera: where it is and which way it looks. */
export interface FlyPose {
  position: Point;
  /** Turned from north, clockwise, as the orbit's. */
  yaw: number;
  /** Looking up (positive) or down (negative); the orbit's pitch the other way round. */
  look: number;
}

/** The farthest up or down the camera looks, short of straight. */
export const LOOK_LIMIT = 1.5;

/** How far a pixel of the mouse turns the view, in radians. */
export const LOOK_PER_PIXEL = 0.0045;

/** What a view does with the keys of the flight: one action each. */
export type FlyAction =
  "fly.forward" | "fly.back" | "fly.left" | "fly.right" | "fly.up" | "fly.down";

/** The flight's actions, in the order the settings list them. */
export const FLY_ACTIONS: readonly FlyAction[] = [
  "fly.forward",
  "fly.back",
  "fly.left",
  "fly.right",
  "fly.up",
  "fly.down",
];

/** The speed at the start, in cells a second, for every cell of distance the orbit had. */
export const SPEED_PER_DISTANCE = 0.4;

/** How much faster the camera goes while the fast key is held. */
export const FAST_FACTOR = 4;

/** The speed may be this much slower or faster than at the start. */
export const SPEED_RANGE = 1000;

/** A notch of the wheel changes the speed by this factor. */
export const SPEED_NOTCH = 1.25;

/** The camera is moved by at most this long a frame, so that a stall does not throw it far. */
export const LONGEST_FRAME = 0.1;

function clamp(value: number, low: number, high: number): number {
  return Math.min(high, Math.max(low, value));
}

/** The way the camera looks, as a unit vector. */
export function lookDirection(yaw: number, look: number): Point {
  const level = Math.cos(look);
  return [Math.sin(yaw) * level, Math.cos(yaw) * level, Math.sin(look)];
}

/** Where an orbiting camera stands, and so where the flying one starts. */
export function poseOfOrbit(camera: OrbitCamera): FlyPose {
  const look = -camera.pitch;
  const [dx, dy, dz] = lookDirection(camera.yaw, look);
  return {
    position: [
      camera.target[0] - dx * camera.distance,
      camera.target[1] - dy * camera.distance,
      camera.target[2] - dz * camera.distance,
    ],
    yaw: camera.yaw,
    look: clamp(look, -LOOK_LIMIT, LOOK_LIMIT),
  };
}

/**
 * The orbit that looks at the point `reach` in front of the camera: the
 * flying camera seen as an orbiting one, which is what the views draw and
 * what they go back to when the flight ends.
 */
export function orbitOfPose(pose: FlyPose, reach: number): OrbitCamera {
  const [dx, dy, dz] = lookDirection(pose.yaw, pose.look);
  return {
    target: [
      pose.position[0] + dx * reach,
      pose.position[1] + dy * reach,
      pose.position[2] + dz * reach,
    ],
    distance: reach,
    yaw: pose.yaw,
    pitch: -pose.look,
  };
}

/** The start speed for an orbit of `distance`. */
export function startSpeed(distance: number): number {
  return Math.max(1e-6, distance * SPEED_PER_DISTANCE);
}

/** The slowest and the fastest the wheel sets, round the speed the flight started with. */
export function speedBounds(start: number): [number, number] {
  return [start / SPEED_RANGE, start * SPEED_RANGE];
}

/** The speed after `deltaY` of the wheel: scrolling up is faster; held within the bounds. */
export function speedAfterWheel(speed: number, deltaY: number, start: number): number {
  if (deltaY === 0 || !Number.isFinite(deltaY)) {
    return speed;
  }
  const [slowest, fastest] = speedBounds(start);
  // One notch of a mouse wheel is about 100; a trackpad gives smaller steps.
  const notches = clamp(-deltaY / 100, -5, 5);
  return clamp(speed * SPEED_NOTCH ** notches, slowest, fastest);
}

/** The camera turned by a movement of the mouse, `dx` right and `dy` down, in pixels. */
export function lookBy(pose: FlyPose, dx: number, dy: number): FlyPose {
  return {
    position: pose.position,
    yaw: pose.yaw + dx * LOOK_PER_PIXEL,
    look: clamp(pose.look - dy * LOOK_PER_PIXEL, -LOOK_LIMIT, LOOK_LIMIT),
  };
}

/** What the keys held ask for, each from -1 to 1. */
export interface FlyInput {
  forward: number;
  right: number;
  up: number;
}

/** The movement the keys held ask for. */
export function inputOf(held: ReadonlySet<FlyAction>): FlyInput {
  const axis = (positive: FlyAction, negative: FlyAction) =>
    (held.has(positive) ? 1 : 0) - (held.has(negative) ? 1 : 0);
  return {
    forward: axis("fly.forward", "fly.back"),
    right: axis("fly.right", "fly.left"),
    up: axis("fly.up", "fly.down"),
  };
}

/** Whether the keys ask for any movement at all. */
export function moving(input: FlyInput): boolean {
  return input.forward !== 0 || input.right !== 0 || input.up !== 0;
}

/**
 * The camera after `seconds` of `input` at `speed` (cells a second):
 * forward goes the way it looks, sideways stays level, up and down are
 * straight up and down whatever way it looks. Going in two directions at
 * once is not faster than in one.
 */
export function flyStep(
  pose: FlyPose,
  input: FlyInput,
  speed: number,
  seconds: number,
  fast: boolean,
): FlyPose {
  if (!moving(input)) {
    return pose;
  }
  const length = Math.hypot(input.forward, input.right, input.up) || 1;
  const reach = speed * (fast ? FAST_FACTOR : 1) * Math.min(LONGEST_FRAME, Math.max(0, seconds));
  const ahead = lookDirection(pose.yaw, pose.look);
  const side: Point = [Math.cos(pose.yaw), -Math.sin(pose.yaw), 0];
  const go = (axis: 0 | 1 | 2) =>
    (pose.position[axis] ?? 0) +
    ((ahead[axis] * input.forward + side[axis] * input.right + (axis === 2 ? input.up : 0)) /
      length) *
      reach;
  return { ...pose, position: [go(0), go(1), go(2)] };
}

/**
 * How far along a ray (from `origin`, `direction` a unit vector) the ground
 * is: where the ray first crosses it, found by going along it in growing
 * steps of about `step` and then narrowing down. `groundAt` gives the height
 * of the ground at a point (null where it is not known, which ends the
 * search); null where the ray never crosses the ground within `most`. From
 * under the ground it is the way up to the surface.
 */
export function hitAlongRay(
  origin: Point,
  direction: Point,
  groundAt: (x: number, y: number) => number | null,
  step: number,
  most: number,
): number | null {
  const [dx, dy, dz] = direction;
  const above = (distance: number): number | null => {
    const ground = groundAt(origin[0] + dx * distance, origin[1] + dy * distance);
    return ground === null ? null : origin[2] + dz * distance - ground;
  };
  const first = above(0);
  if (first === null || first === 0) {
    return null;
  }
  let before = 0;
  let long = Math.max(1e-4, step);
  for (let guard = 0; guard < 400 && before < most; guard++) {
    const next = Math.min(most, before + long);
    const height = above(next);
    if (height === null) {
      return null;
    }
    if (Math.sign(height) !== Math.sign(first)) {
      let low = before;
      let high = next;
      for (let round = 0; round < 12; round++) {
        const middle = (low + high) / 2;
        const there = above(middle);
        if (there !== null && Math.sign(there) === Math.sign(first)) {
          low = middle;
        } else {
          high = middle;
        }
      }
      return (low + high) / 2;
    }
    before = next;
    long *= 1.06;
  }
  return null;
}

/**
 * How far ahead the camera the surface is: where the line of sight first
 * crosses the ground; `fallback` is the distance where it never does within
 * `most` or the ground is not known. From under the ground it is the way up
 * to the surface.
 */
export function reachAhead(
  pose: FlyPose,
  groundAt: (x: number, y: number) => number | null,
  fallback: number,
  most: number,
): number {
  return (
    hitAlongRay(pose.position, lookDirection(pose.yaw, pose.look), groundAt, fallback / 64, most) ??
    fallback
  );
}
