// Tests of where the level of detail leaves its reduced objects out up
// close (ADR 0101), with a made-up place. Run by
// `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { clearedSquare } from "../src/real-tops.ts";

const place = { centre: [70000, 46000] as [number, number], radius: 4096 };

test("once every model is there, the whole square read is cleared", () => {
  assert.deepEqual(clearedSquare(place, { done: 12, total: 12 }), [65904, 41904, 74096, 50096]);
});

test("while models are on their way, nothing is cleared as a whole", () => {
  assert.equal(clearedSquare(place, { done: 11, total: 12 }), null);
});

test("a place without models clears its square at once", () => {
  assert.deepEqual(clearedSquare(place, { done: 0, total: 0 }), [65904, 41904, 74096, 50096]);
});
