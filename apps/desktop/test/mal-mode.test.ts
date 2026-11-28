// Tests of how present Mal is (ADR 0107): in the corner always, only with
// something to say, or hidden; and what a stored word means.

import assert from "node:assert/strict";
import { test } from "node:test";
import { malModeOf, malShown } from "../src/mal-mode.ts";

test("Mal is always there unless the user said otherwise", () => {
  assert.equal(malModeOf(null), "always");
  assert.equal(malModeOf("something old"), "always");
  assert.equal(malModeOf("needed"), "needed");
  assert.equal(malModeOf("hidden"), "hidden");
});

test("Mal shows as the user chose", () => {
  assert.equal(malShown("always", 0, false), true);
  assert.equal(malShown("needed", 0, false), false);
  assert.equal(malShown("needed", 2, false), true);
  assert.equal(malShown("hidden", 5, false), false);
});

test("what the user is looking at does not disappear", () => {
  assert.equal(malShown("needed", 0, true), true);
  assert.equal(malShown("hidden", 0, true), true);
});
