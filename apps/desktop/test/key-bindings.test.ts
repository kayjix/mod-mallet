// Tests of the keys of the 3D views (ADR 0095): chords, the actions they
// find with the step modifiers, conflicts, storage and directions. Run by
// `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  COARSE,
  chordOf,
  conflictsOf,
  DEFAULT_KEYS,
  FINE,
  type KeyPress,
  keysOf,
  modifiersClash,
  moveKeyOf,
  NO_CHANGES,
  nextStep,
  parseBindings,
  splitChord,
  stepOnGround,
  viewKeyOf,
  withKeys,
  withModifier,
} from "../src/key-bindings.ts";

const press = (key: string, extra: Partial<KeyPress> = {}): KeyPress => ({
  key,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...extra,
});

test("a press becomes a chord with its modifiers in one order", () => {
  assert.equal(chordOf(press("ArrowUp")), "ArrowUp");
  assert.equal(chordOf(press("q")), "Q");
  assert.equal(chordOf(press("Q", { shiftKey: true })), "Shift+Q");
  assert.equal(chordOf(press("z", { ctrlKey: true })), "Ctrl+Z");
  assert.equal(chordOf(press("z", { metaKey: true })), "Ctrl+Z");
  assert.equal(
    chordOf(press("x", { shiftKey: true, altKey: true, ctrlKey: true })),
    "Ctrl+Alt+Shift+X",
  );
  assert.equal(chordOf(press(" ")), "Space");
  // A sign already says Shift.
  assert.equal(chordOf(press("+", { shiftKey: true })), "+");
  // The number block by its code, with Num Lock on or off.
  assert.equal(chordOf(press("8", { code: "Numpad8", location: 3 })), "Numpad8");
  assert.equal(chordOf(press("ArrowUp", { code: "Numpad8", location: 3 })), "Numpad8");
  assert.equal(chordOf(press("Shift", { shiftKey: true })), null);
});

test("the move mode finds its action with the step modifiers held", () => {
  assert.deepEqual(moveKeyOf(NO_CHANGES, press("ArrowUp")), { action: "move.forward", scale: 1 });
  assert.deepEqual(moveKeyOf(NO_CHANGES, press("ArrowUp", { shiftKey: true })), {
    action: "move.forward",
    scale: COARSE,
  });
  assert.deepEqual(moveKeyOf(NO_CHANGES, press("e", { altKey: true })), {
    action: "move.turnRight",
    scale: FINE,
  });
  // Ctrl+Z is bound as it is: no step modifier is taken off it.
  assert.deepEqual(moveKeyOf(NO_CHANGES, press("z", { ctrlKey: true })), {
    action: "move.undo",
    scale: 1,
  });
  assert.equal(moveKeyOf(NO_CHANGES, press("x")), null);
  assert.equal(moveKeyOf(NO_CHANGES, press("x", { shiftKey: true })), null);
});

test("view keys are found outside the move mode", () => {
  assert.equal(viewKeyOf(NO_CHANGES, press("Escape")), "view.pickNothing");
  assert.equal(viewKeyOf(NO_CHANGES, press(" ")), "view.toolMenu");
  assert.equal(viewKeyOf(NO_CHANGES, press("ArrowUp")), null);
});

test("rebinding keeps only changes and finds conflicts within a group", () => {
  assert.deepEqual(conflictsOf(NO_CHANGES), new Map());
  const changed = withKeys(NO_CHANGES, "move.turnLeft", ["E"]);
  assert.deepEqual(keysOf(changed, "move.turnLeft"), ["E"]);
  assert.deepEqual(conflictsOf(changed).get("E"), ["move.turnLeft", "move.turnRight"]);
  // Back as it came: no change kept.
  const back = withKeys(changed, "move.turnLeft", [...DEFAULT_KEYS["move.turnLeft"]]);
  assert.deepEqual(back.keys, {});
  // Esc leaves the move mode first, then picks nothing: no conflict across groups.
  assert.equal(conflictsOf(NO_CHANGES).has("Escape"), false);
  assert.equal(modifiersClash(NO_CHANGES), false);
  assert.equal(modifiersClash(withModifier(NO_CHANGES, "move.fine", "Shift")), true);
  assert.deepEqual(withModifier(NO_CHANGES, "move.coarse", "Shift").modifiers, {});
});

test("stored bindings keep only what is known and well formed", () => {
  assert.deepEqual(parseBindings(null), NO_CHANGES);
  assert.deepEqual(
    parseBindings({
      keys: { "move.forward": ["W", "ArrowUp", "Numpad8"], unknown: ["X"], "move.back": [3] },
      modifiers: { "move.fine": "Ctrl", "move.coarse": "Hyper" },
    }),
    { keys: { "move.forward": ["W", "ArrowUp"] }, modifiers: { "move.fine": "Ctrl" } },
  );
});

test("steps go along the view or by the compass", () => {
  const near = (a: [number, number], b: [number, number]) =>
    assert.ok(Math.abs(a[0] - b[0]) < 1e-9 && Math.abs(a[1] - b[1]) < 1e-9, `${a} ≠ ${b}`);
  // Looking north, forward is north either way.
  near(stepOnGround("view", 0, 1, 0), [0, 1]);
  near(stepOnGround("compass", 0, 1, 0), [0, 1]);
  // Looking east, forward goes east along the view but still north by the compass.
  near(stepOnGround("view", Math.PI / 2, 1, 0), [1, 0]);
  near(stepOnGround("compass", Math.PI / 2, 1, 0), [0, 1]);
  near(stepOnGround("view", Math.PI / 2, 0, 1), [0, -1]);
  near(stepOnGround("compass", Math.PI / 2, 0, 1), [1, 0]);
});

test("step sizes go up and down and stay at the ends", () => {
  const steps = [7, 35, 70, 350];
  assert.equal(nextStep(steps, 35, 1), 70);
  assert.equal(nextStep(steps, 35, -1), 7);
  assert.equal(nextStep(steps, 7, -1), 7);
  assert.equal(nextStep(steps, 350, 1), 350);
  assert.equal(nextStep(steps, 12, 1), 7);
});

test("a chord comes apart into its modifiers and its key", () => {
  assert.deepEqual(splitChord("Ctrl+Shift+Z"), { modifiers: ["Ctrl", "Shift"], key: "Z" });
  assert.deepEqual(splitChord("+"), { modifiers: [], key: "+" });
  assert.deepEqual(splitChord("Ctrl++"), { modifiers: ["Ctrl"], key: "+" });
  assert.deepEqual(splitChord("Shift"), { modifiers: [], key: "Shift" });
});
