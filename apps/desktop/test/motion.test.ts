// Tests of motion in the 3D views where the system asks for less of it.
// Run by `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { FLIGHT_MS, flightShare, glowPhase } from "../src/motion.ts";

test("with reduced motion the camera is there at once and the glow stays lit", () => {
  assert.equal(flightShare(0, true), 1);
  assert.equal(flightShare(0, false), 0);
  assert.ok(flightShare(FLIGHT_MS / 2, false) < 1);
  assert.equal(flightShare(FLIGHT_MS * 2, false), 1);
  // Steady: the same phase at every moment, at full glow (sin = 1).
  assert.equal(glowPhase(0, true), glowPhase(1234, true));
  assert.equal(Math.sin(glowPhase(777, true)), 1);
  assert.notEqual(glowPhase(0, false), glowPhase(125, false));
});
