// Tests of the rules of free flight in the 3D views.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  FAST_FACTOR,
  type FlyAction,
  type FlyPose,
  flyStep,
  inputOf,
  LONGEST_FRAME,
  LOOK_LIMIT,
  lookBy,
  lookDirection,
  moving,
  type OrbitCamera,
  orbitOfPose,
  poseOfOrbit,
  reachAhead,
  speedAfterWheel,
  speedBounds,
  startSpeed,
} from "../src/fly-camera.ts";

const near = (a: number, b: number, within = 1e-9) =>
  assert.ok(Math.abs(a - b) <= within, `${a} is not ${b}`);

test("the look direction runs from north round to east", () => {
  const [x, y, z] = lookDirection(0, 0);
  near(x, 0);
  near(y, 1);
  near(z, 0);
  const [east] = lookDirection(Math.PI / 2, 0);
  near(east, 1);
  const [, , up] = lookDirection(0, Math.PI / 2);
  near(up, 1);
});

test("an orbit and the flying camera at its place are the same view", () => {
  const orbit: OrbitCamera = { target: [10, 20, 1], distance: 4, yaw: 0.7, pitch: 0.5 };
  const pose = poseOfOrbit(orbit);
  // The orbit's eye is above and behind the target; the camera looks down at it.
  assert.ok(pose.position[2] > 1);
  assert.ok(pose.look < 0);
  const back = orbitOfPose(pose, orbit.distance);
  near(back.target[0], 10);
  near(back.target[1], 20);
  near(back.target[2], 1);
  near(back.yaw, 0.7);
  near(back.pitch, 0.5);
  near(back.distance, 4);
});

test("an orbit from under the ground becomes a camera looking up", () => {
  const orbit: OrbitCamera = { target: [0, 0, 0], distance: 2, yaw: 0, pitch: -0.4 };
  const pose = poseOfOrbit(orbit);
  assert.ok(pose.position[2] < 0);
  assert.ok(pose.look > 0);
});

test("the mouse looks right and down as it moves, and never past straight up or down", () => {
  const start: FlyPose = { position: [0, 0, 0], yaw: 0, look: 0 };
  const right = lookBy(start, 100, 0);
  assert.ok(right.yaw > 0);
  const down = lookBy(start, 0, 100);
  assert.ok(down.look < 0);
  assert.equal(lookBy(start, 0, 1e6).look, -LOOK_LIMIT);
  assert.equal(lookBy(start, 0, -1e6).look, LOOK_LIMIT);
  assert.deepEqual(lookBy(start, 5, 5).position, start.position);
});

test("keys held make a movement, opposite keys cancel", () => {
  const held = new Set<FlyAction>(["fly.forward", "fly.left"]);
  assert.deepEqual(inputOf(held), { forward: 1, right: -1, up: 0 });
  assert.equal(moving(inputOf(held)), true);
  const both = new Set<FlyAction>(["fly.up", "fly.down"]);
  assert.equal(moving(inputOf(both)), false);
  assert.equal(moving(inputOf(new Set())), false);
});

test("forward goes the way the camera looks, sideways stays level, up is straight up", () => {
  const pose: FlyPose = { position: [0, 0, 0], yaw: 0, look: Math.PI / 4 };
  const ahead = flyStep(pose, { forward: 1, right: 0, up: 0 }, 1, 1, false);
  near(ahead.position[1], Math.SQRT1_2 * 0.1);
  near(ahead.position[2], Math.SQRT1_2 * 0.1);
  const aside = flyStep(pose, { forward: 0, right: 1, up: 0 }, 1, 1, false);
  assert.ok(aside.position[0] > 0);
  near(aside.position[2], 0);
  const up = flyStep(pose, { forward: 0, right: 0, up: 1 }, 1, 1, false);
  near(up.position[0], 0);
  near(up.position[2], 0.1);
});

test("a frame is at most a tenth of a second long, and going on a slant is not faster", () => {
  const pose: FlyPose = { position: [0, 0, 0], yaw: 0, look: 0 };
  const stalled = flyStep(pose, { forward: 1, right: 0, up: 0 }, 10, 5, false);
  near(stalled.position[1], 10 * LONGEST_FRAME);
  const slant = flyStep(pose, { forward: 1, right: 1, up: 0 }, 10, 0.1, false);
  near(Math.hypot(slant.position[0], slant.position[1]), 1);
  assert.equal(flyStep(pose, { forward: 0, right: 0, up: 0 }, 10, 1, false), pose);
});

test("the fast key multiplies the speed", () => {
  const pose: FlyPose = { position: [0, 0, 0], yaw: 0, look: 0 };
  const slow = flyStep(pose, { forward: 1, right: 0, up: 0 }, 2, 0.05, false);
  const fast = flyStep(pose, { forward: 1, right: 0, up: 0 }, 2, 0.05, true);
  near(fast.position[1], slow.position[1] * FAST_FACTOR);
});

test("the wheel sets the speed: up is faster, within bounds round the start", () => {
  const start = startSpeed(10);
  const [slowest, fastest] = speedBounds(start);
  assert.ok(speedAfterWheel(start, -100, start) > start);
  assert.ok(speedAfterWheel(start, 100, start) < start);
  assert.equal(speedAfterWheel(start, 0, start), start);
  assert.equal(speedAfterWheel(start, Number.NaN, start), start);
  assert.equal(speedAfterWheel(start, 1e9, start), start * 1.25 ** -5);
  let speed = start;
  for (let notch = 0; notch < 500; notch++) {
    speed = speedAfterWheel(speed, -100, start);
  }
  assert.equal(speed, fastest);
  for (let notch = 0; notch < 500; notch++) {
    speed = speedAfterWheel(speed, 100, start);
  }
  assert.equal(speed, slowest);
});

test("the point in front is where the line of sight meets the ground", () => {
  const flat = () => 0;
  // Looking down at 45 degrees from a height of 2: the ground is 2 * sqrt 2 away.
  const pose: FlyPose = { position: [0, 0, 2], yaw: 0, look: -Math.PI / 4 };
  near(reachAhead(pose, flat, 5, 100), 2 * Math.SQRT2, 1e-3);
  // Looking at the horizon it never meets it: the fallback.
  assert.equal(reachAhead({ ...pose, look: 0 }, flat, 5, 100), 5);
  // Looking up from above the ground, also never.
  assert.equal(reachAhead({ ...pose, look: 0.5 }, flat, 5, 100), 5);
  // Where the ground is not known, the fallback.
  assert.equal(
    reachAhead(pose, () => null, 5, 100),
    5,
  );
});

test("from under the ground the point in front is the surface above", () => {
  const flat = () => 0;
  const under: FlyPose = { position: [0, 0, -3], yaw: 0, look: Math.PI / 2 - 0.0001 };
  near(reachAhead(under, flat, 9, 100), 3, 1e-2);
});

test("the point in front follows a hill", () => {
  const hill = (x: number) => (x > 4 ? 3 : 0);
  const pose: FlyPose = { position: [0, 0, 1], yaw: Math.PI / 2, look: 0 };
  // Level at the height 1, the hill's edge at x = 4 is met.
  near(reachAhead(pose, hill, 50, 100), 4, 1e-2);
});
