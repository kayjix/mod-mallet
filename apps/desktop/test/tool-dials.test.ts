// Tests of the ring of tools and the dials of the 3D views (ADR 0095,
// 0104): the wheel's steps, one value shown alike everywhere.
// Run by `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { SharedValue } from "../src/shared-value.ts";
import {
  DEAD,
  DRAG_STEP,
  dialIndex,
  dialLine,
  dialStep,
  dragSteps,
  hintLine,
  ringIndex,
  WHEEL_STEP,
  wheelSteps,
} from "../src/tool-dials.ts";

test("a dial stands on its value or the nearest one", () => {
  assert.equal(dialIndex([3, 5, 10, 15], 10), 2);
  assert.equal(dialIndex([3, 5, 10, 15], 12), 2);
  assert.equal(dialIndex([3, 5, 10, 15], 100), 3);
  assert.equal(dialIndex([], 1), 0);
});

test("dragging up turns a level up, a step per stretch", () => {
  assert.equal(dragSteps(200, 200 - DRAG_STEP * 2 - 3), 2);
  assert.equal(dragSteps(200, 200 + DRAG_STEP), -1);
  assert.equal(dragSteps(200, 190), 0);
});

test("the ring points at its tools clockwise from the top", () => {
  assert.equal(ringIndex(0, -60, 8), 0);
  assert.equal(ringIndex(60, 0, 8), 2);
  assert.equal(ringIndex(0, 60, 8), 4);
  assert.equal(ringIndex(-60, 0, 8), 6);
  assert.equal(ringIndex(-5, -60, 8), 0);
  assert.equal(ringIndex(0, -(DEAD - 1), 8), null);
  assert.equal(ringIndex(10, 10, 0), null);
});

test("the wheel steps a notch at a time, away from you is more, small turns add up", () => {
  assert.deepEqual(wheelSteps(0, -WHEEL_STEP), { steps: 1, rest: 0 });
  assert.deepEqual(wheelSteps(0, WHEEL_STEP * 2), { steps: -2, rest: 0 });
  const first = wheelSteps(0, -40);
  assert.equal(first.steps, 0);
  const second = wheelSteps(first.rest, -40);
  assert.equal(second.steps, 0);
  assert.equal(wheelSteps(second.rest, -40).steps, 1);
  // With Shift held, some systems turn the wheel sideways.
  assert.equal(wheelSteps(0, 0, -WHEEL_STEP).steps, 1);
});

test("a dial steps through its values and stays at the ends", () => {
  const steps = [7, 35, 70, 350];
  assert.equal(dialStep(steps, 35, 1), 70);
  assert.equal(dialStep(steps, 35, -5), 7);
  assert.equal(dialStep(steps, 350, 3), 350);
  assert.equal(dialStep([], 5, 1), 5);
});

test("a value is said alike in the bar, the ring and the hint", () => {
  const said = "4 · This structure";
  assert.equal(dialLine("Level", said), "Level: 4 · This structure");
  assert.equal(hintLine("Magic wand", "Level", said), `Magic wand · ${dialLine("Level", said)}`);
  assert.equal(hintLine("Around", "Around", "40 m"), "Around · 40 m");
});

test("one shared value: what the ring turns, the bar and the hint show", () => {
  const level = new SharedValue(0);
  const seen: number[] = [];
  const bar = level.subscribe(() => seen.push(level.get()));
  const ring = level.subscribe(() => seen.push(level.get()));
  // The wheel over the wand in the ring: two notches away from you.
  const levels = [0, 1, 2, 3, 4, 5, 6];
  level.set((now) => dialStep(levels, now, wheelSteps(0, -2 * WHEEL_STEP).steps));
  assert.equal(level.get(), 2);
  assert.deepEqual(seen, [2, 2]);
  // Set to what it is: nobody is told.
  level.set(2);
  assert.deepEqual(seen, [2, 2]);
  bar();
  level.set(5);
  assert.deepEqual(seen, [2, 2, 5]);
  ring();
  level.set(1);
  assert.deepEqual(seen, [2, 2, 5]);
});
