// Tests of the paths overlay's opacity as one value of the tool (ADR
// 0104). Run by `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { pathsOpacity, storedOpacity } from "../src/paths-opacity.ts";

test("the paths overlay's opacity is one value for every view", () => {
  // Two views listen to the same value: a change in one shows in the other.
  let seen = 0;
  const stop = pathsOpacity.subscribe(() => {
    seen = pathsOpacity.get();
  });
  pathsOpacity.set(0.5);
  assert.equal(seen, 0.5);
  stop();
  pathsOpacity.set(1);
});

test("an opacity read back from storage is one of the tool's values", () => {
  assert.equal(storedOpacity("0.75"), 0.75);
  assert.equal(storedOpacity("0.3"), 1);
  assert.equal(storedOpacity(null), 1);
});
