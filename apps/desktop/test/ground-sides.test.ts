// Tests of the rules for seeing the land and the water from below.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  BOTH_SIDES,
  isBelowSurface,
  TOP_ONLY,
  UNDERSIDE_ALPHA,
  UNDERSIDE_ONLY,
} from "../src/ground-sides.ts";

test("the passes are told apart by number, and the underside is faint", () => {
  assert.deepEqual([BOTH_SIDES, TOP_ONLY, UNDERSIDE_ONLY], [0, 1, 2]);
  for (const alpha of Object.values(UNDERSIDE_ALPHA)) {
    assert.ok(alpha > 0 && alpha < 0.5);
  }
});

test("the camera is below a surface when it is lower than any of them", () => {
  assert.equal(isBelowSurface(5, [10, null]), true);
  assert.equal(isBelowSurface(5, [null, 3]), false);
  assert.equal(isBelowSurface(5, [3, 8]), true);
  assert.equal(isBelowSurface(5, []), false);
  assert.equal(isBelowSurface(5, [null, null]), false);
  assert.equal(isBelowSurface(5, [Number.NaN]), false);
  // On the surface itself is not below it.
  assert.equal(isBelowSurface(5, [5]), false);
});
