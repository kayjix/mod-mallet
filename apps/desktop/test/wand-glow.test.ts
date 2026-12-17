import assert from "node:assert/strict";
import { test } from "node:test";
import { cornersOf } from "../src/wand-glow.ts";

test("a box has eight distinct corners at its half sizes", () => {
  const corners = cornersOf({
    centre: [10, 20, 30],
    axes: [
      [1, 0, 0],
      [0, 1, 0],
      [0, 0, 1],
    ],
    half: [1, 2, 3],
  });
  assert.equal(corners.length, 8);
  assert.equal(new Set(corners.map((c) => c.join())).size, 8);
  assert.deepEqual(corners[0], [9, 18, 27]);
  assert.deepEqual(corners[7], [11, 22, 33]);
});
