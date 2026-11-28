// Tests of how the window counts what became of an action.

import assert from "node:assert/strict";
import { test } from "node:test";
import { tallyOf, UNREACHABLE } from "../src/action-outcomes.ts";

test("a step Mod Organizer leaves to the user is neither failed nor handed on", () => {
  assert.equal(tallyOf("by-hand"), "by-hand");
  assert.equal(UNREACHABLE.has("by-hand"), false);
});

test("what the mod manager took counts as handed on, everything else as failed", () => {
  for (const status of ["started", "installing", "applied"]) {
    assert.equal(tallyOf(status), "handed-on", status);
  }
  for (const status of ["failed", "unsupported", "unknown-mod", "link-missing", "no-answer"]) {
    assert.equal(tallyOf(status), "failed", status);
  }
});
