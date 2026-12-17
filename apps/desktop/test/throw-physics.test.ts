// Tests of the thrown hammer: the speed of a throw comes from the last
// moments only, the hammer never leaves the window, and it comes to rest.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  type Body,
  boundsOf,
  clampInside,
  extentOf,
  type Frame,
  isResting,
  MAX_THROW,
  pushSample,
  releaseVelocity,
  type Sample,
  stepBody,
} from "../src/throw-physics.ts";

const frame: Frame = { left: 20, top: 20, size: 34, width: 1280, height: 720 };

test("a throw takes its speed from the last 80 ms", () => {
  const samples: Sample[] = [
    { t: 0, x: 0, y: 0 },
    { t: 20, x: 10, y: 0 },
    { t: 40, x: 20, y: 0 },
  ];
  const { vx, vy } = releaseVelocity(samples, 45);
  assert.ok(Math.abs(vx - 500) < 1);
  assert.equal(vy, 0);
});

test("a pointer that rested before the release throws nothing", () => {
  // Dragged fast, then held still for a quarter of a second.
  const samples: Sample[] = [
    { t: 0, x: 0, y: 0 },
    { t: 16, x: 80, y: 0 },
    { t: 32, x: 160, y: 0 },
  ];
  assert.deepEqual(releaseVelocity(samples, 300), { vx: 0, vy: 0 });
  // Even a brief rest counts.
  assert.deepEqual(releaseVelocity(samples, 120), { vx: 0, vy: 0 });
});

test("one sample, or none, is no movement", () => {
  assert.deepEqual(releaseVelocity([], 10), { vx: 0, vy: 0 });
  assert.deepEqual(releaseVelocity([{ t: 5, x: 3, y: 3 }], 10), { vx: 0, vy: 0 });
});

test("a throw is never faster than the limit", () => {
  const samples: Sample[] = [
    { t: 0, x: 0, y: 0 },
    { t: 16, x: 5000, y: -5000 },
  ];
  const { vx, vy } = releaseVelocity(samples, 20);
  assert.equal(vx, MAX_THROW);
  assert.equal(vy, -MAX_THROW);
});

test("pushing a sample drops the old ones", () => {
  let samples: Sample[] = [];
  for (let t = 0; t <= 400; t += 16) {
    samples = pushSample(samples, { t, x: t, y: 0 });
  }
  assert.ok(samples.length <= 6);
  assert.ok(samples.every((sample) => 400 - sample.t <= 80));
});

test("the reach grows with the turn and is symmetric for a half turn", () => {
  const upright = extentOf(0, 100);
  const half = extentOf(180, 100);
  assert.ok(Math.abs(upright.left - half.right) < 1e-9);
  assert.ok(Math.abs(upright.up - half.down) < 1e-9);
  const turned = extentOf(33, 100);
  assert.ok(turned.left > 0 && turned.right > 0 && turned.up > 0 && turned.down > 0);
});

test("the hammer stays wholly inside the window at every angle", () => {
  for (let angle = 0; angle < 360; angle += 15) {
    const b = boundsOf(angle, frame);
    const reach = extentOf(angle, frame.size);
    const cx = frame.left + frame.size / 2;
    const cy = frame.top + frame.size / 2;
    assert.ok(cx + b.minX - reach.left >= -1e-9);
    assert.ok(cx + b.maxX + reach.right <= frame.width + 1e-9);
    assert.ok(cy + b.minY - reach.up >= -1e-9);
    assert.ok(cy + b.maxY + reach.down <= frame.height + 1e-9);
  }
});

test("clamping keeps a dragged hammer inside", () => {
  const spot = clampInside({ x: 99999, y: -99999, angle: 40 }, frame);
  const b = boundsOf(40, frame);
  assert.equal(spot.x, b.maxX);
  assert.equal(spot.y, b.minY);
});

test("a thrown hammer never leaves the window and comes to rest", () => {
  let body: Body = { x: 0, y: 0, vx: 3000, vy: -2500, angle: 0, spin: 1800 };
  let rested = -1;
  for (let step = 0; step < 60 * 40; step += 1) {
    body = stepBody(body, 1 / 60, frame);
    const b = boundsOf(body.angle, frame);
    assert.ok(body.x >= b.minX - 1e-6 && body.x <= b.maxX + 1e-6);
    assert.ok(body.y >= b.minY - 1e-6 && body.y <= b.maxY + 1e-6);
    if (rested < 0 && isResting(body, frame)) {
      rested = step;
      break;
    }
  }
  assert.ok(rested >= 0, "it came to rest within forty seconds");
});

test("a hammer at rest stays where it is", () => {
  let body: Body = { x: 0, y: 0, vx: 0, vy: 0, angle: 20, spin: 0 };
  for (let step = 0; step < 600; step += 1) {
    body = stepBody(body, 1 / 60, frame);
  }
  const still = body;
  assert.ok(isResting(still, frame));
  const later = stepBody(still, 1 / 60, frame);
  assert.deepEqual(later, still);
});

test("a window smaller than the hammer does not break the bounds", () => {
  const tiny: Frame = { left: 0, top: 0, size: 200, width: 50, height: 50 };
  const b = boundsOf(10, tiny);
  assert.ok(Number.isFinite(b.minX) && b.minX <= b.maxX);
  assert.ok(Number.isFinite(b.minY) && b.minY <= b.maxY);
});
