// Tests of the ring of tools and the dials of the 3D views (ADR 0095).
// Run by `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { DEAD, DRAG_STEP, dialIndex, dragSteps, ringIndex } from "../src/tool-dials.ts";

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
