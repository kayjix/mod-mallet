// Tests of how the window counts what became of an action.

import assert from "node:assert/strict";
import { test } from "node:test";
import { isHandedOn, linkRepair, tallyOf, UNREACHABLE } from "../src/action-outcomes.ts";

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

test("an extension too old for a request is updated first, then Vortex restarted", () => {
  // Vortex still runs 0.9 and the new extension is not installed yet.
  assert.equal(linkRepair("unsupported", { installed: false, restartNeeded: false }), "update");
  // Installed, but Vortex has not loaded it.
  assert.equal(linkRepair("unsupported", { installed: true, restartNeeded: true }), "restart");
  // Current and loaded: nothing to offer.
  assert.equal(linkRepair("unsupported", { installed: true, restartNeeded: false }), null);
  // Other outcomes have their own offers, or none.
  assert.equal(linkRepair("link-missing", { installed: false, restartNeeded: false }), null);
  assert.equal(linkRepair("started", { installed: true, restartNeeded: true }), null);
});

test("an outcome the manager has in hand counts as handed on, a failure does not", () => {
  for (const status of ["started", "installing", "applied", "deploying"]) {
    assert.equal(isHandedOn(status), true, status);
  }
  for (const status of ["by-hand", "no-answer", "failed"]) {
    assert.equal(isHandedOn(status), false, status);
  }
});
