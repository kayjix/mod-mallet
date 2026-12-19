// Tests of the keys of the window (ADR 0095, 0104): chords, the actions they
// find with the step modifiers, conflicts, the move mode taking the keys
// alone, storage and directions. Run by
// `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  COARSE,
  chordOf,
  conflictsOf,
  DEFAULT_KEYS,
  FINE,
  groupKeyOf,
  groupOf,
  KEY_GROUPS,
  type KeyPress,
  keysOf,
  markMoveModeOpen,
  modifiersClash,
  moveKeyOf,
  moveModeOpen,
  NO_CHANGES,
  nextStep,
  pageKeyOf,
  parseBindings,
  splitChord,
  stepOnGround,
  together,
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

test("the paths switch has a key of its own, W as it comes, and can be bound anew", () => {
  assert.equal(viewKeyOf(NO_CHANGES, press("w")), "view.paths");
  assert.equal(groupOf("view.paths"), "view");
  const moved = withKeys(NO_CHANGES, "view.paths", ["K"]);
  assert.equal(viewKeyOf(moved, press("k")), "view.paths");
  assert.equal(viewKeyOf(moved, press("w")), null);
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
      keys: { "move.forward": ["W", "ArrowUp", "Numpad8", "Q"], unknown: ["X"], "move.back": [3] },
      modifiers: { "move.fine": "Ctrl", "move.coarse": "Hyper" },
    }),
    { keys: { "move.forward": ["W", "ArrowUp", "Numpad8"] }, modifiers: { "move.fine": "Ctrl" } },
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

test("every key of the window is listed with keys as it comes, and none conflict", () => {
  for (const { actions } of KEY_GROUPS) {
    for (const action of actions) {
      assert.ok(DEFAULT_KEYS[action].length > 0, action);
    }
  }
  assert.deepEqual(conflictsOf(NO_CHANGES), new Map());
});

test("keys of the view, the spots and the window conflict; the move mode only within itself", () => {
  // The arrows move objects and go through the spots: the move mode takes them alone.
  assert.equal(conflictsOf(NO_CHANGES).has("ArrowLeft"), false);
  assert.equal(together("move", "spots"), false);
  assert.equal(together("view", "spots"), true);
  const onN = withKeys(NO_CHANGES, "view.moveMode", ["N"]);
  assert.deepEqual(conflictsOf(onN).get("N"), ["view.moveMode", "spots.nextOpen"]);
  const back = withKeys(NO_CHANGES, "spots.markings", ["Alt+ArrowLeft"]);
  assert.deepEqual(conflictsOf(back).get("Alt+ArrowLeft"), ["spots.markings", "window.back"]);
  const moveOnV = withKeys(NO_CHANGES, "move.directions", ["V"]);
  assert.equal(conflictsOf(moveOnV).has("V"), false);
  assert.equal(groupOf("spots.next"), "spots");
  assert.equal(groupOf("window.back"), "window");
});

test("the spots and the window find their keys, digits on the number block too", () => {
  assert.equal(groupKeyOf(NO_CHANGES, press("ArrowLeft"), "spots"), "spots.previous");
  assert.equal(groupKeyOf(NO_CHANGES, press("ArrowDown"), "spots"), "spots.next");
  assert.equal(groupKeyOf(NO_CHANGES, press("n"), "spots"), "spots.nextOpen");
  assert.equal(groupKeyOf(NO_CHANGES, press("f"), "spots"), "spots.fastForward");
  assert.equal(groupKeyOf(NO_CHANGES, press("1"), "spots"), "spots.hideFirst");
  assert.equal(
    groupKeyOf(NO_CHANGES, press("1", { code: "Numpad1", location: 3 }), "spots"),
    "spots.hideFirst",
  );
  assert.equal(groupKeyOf(NO_CHANGES, press("0"), "spots"), "spots.keepBoth");
  // Alt+← is the window's, not a spot's.
  assert.equal(groupKeyOf(NO_CHANGES, press("ArrowLeft", { altKey: true }), "spots"), null);
  assert.equal(
    groupKeyOf(NO_CHANGES, press("ArrowLeft", { altKey: true }), "window"),
    "window.back",
  );
  // Rebound, the old key does nothing.
  const rebound = withKeys(NO_CHANGES, "spots.next", ["L"]);
  assert.equal(groupKeyOf(rebound, press("ArrowRight"), "spots"), null);
  assert.equal(groupKeyOf(rebound, press("l"), "spots"), "spots.next");
});

test("while a move mode is open, the arrows only move and nothing goes to another spot or page", () => {
  assert.equal(moveModeOpen(), false);
  assert.equal(pageKeyOf(NO_CHANGES, press("ArrowLeft"), "spots"), "spots.previous");
  const close = markMoveModeOpen();
  try {
    assert.equal(moveModeOpen(), true);
    assert.equal(pageKeyOf(NO_CHANGES, press("ArrowLeft"), "spots"), null);
    assert.equal(pageKeyOf(NO_CHANGES, press("ArrowRight"), "spots"), null);
    assert.equal(pageKeyOf(NO_CHANGES, press("1"), "spots"), null);
    assert.equal(pageKeyOf(NO_CHANGES, press("ArrowLeft", { altKey: true }), "window"), null);
    // The same keys move the objects, Alt+← a small step.
    assert.deepEqual(moveKeyOf(NO_CHANGES, press("ArrowLeft")), { action: "move.left", scale: 1 });
    assert.deepEqual(moveKeyOf(NO_CHANGES, press("ArrowLeft", { altKey: true })), {
      action: "move.left",
      scale: FINE,
    });
    // A second view's move mode keeps the keys still after the first closes.
    const second = markMoveModeOpen();
    close();
    assert.equal(pageKeyOf(NO_CHANGES, press("ArrowLeft"), "spots"), null);
    second();
  } finally {
    close();
  }
  assert.equal(moveModeOpen(), false);
  assert.equal(pageKeyOf(NO_CHANGES, press("ArrowRight"), "spots"), "spots.next");
});

test("rebindings of the spots are kept and read back", () => {
  assert.deepEqual(parseBindings({ keys: { "spots.nextOpen": ["J"], "window.back": ["Alt+B"] } }), {
    keys: { "spots.nextOpen": ["J"], "window.back": ["Alt+B"] },
    modifiers: {},
  });
});

test("T switches the names of the objects in every 3D view, and clashes with nothing (ADR 0121)", () => {
  assert.equal(viewKeyOf(NO_CHANGES, press("t")), "view.names");
  assert.equal(viewKeyOf(NO_CHANGES, press("T")), "view.names");
  assert.deepEqual(keysOf(NO_CHANGES, "view.names"), ["T"]);
  assert.equal(groupOf("view.names"), "view");
  assert.equal(conflictsOf(NO_CHANGES).size, 0);
});

test("J and K go through the spots beside the arrows, and N goes to the next open one", () => {
  assert.equal(groupKeyOf(NO_CHANGES, press("j"), "spots"), "spots.next");
  assert.equal(groupKeyOf(NO_CHANGES, press("k"), "spots"), "spots.previous");
  assert.equal(groupKeyOf(NO_CHANGES, press("n"), "spots"), "spots.nextOpen");
  // They can still be rebound, and an action keeps up to three keys.
  const rebound = withKeys(NO_CHANGES, "spots.next", ["L", "ArrowRight", "J"]);
  assert.equal(groupKeyOf(rebound, press("l"), "spots"), "spots.next");
  assert.equal(conflictsOf(NO_CHANGES).size, 0);
});

test("the flight's keys are a group of their own that works alone", async () => {
  const { flightOpen, flyFast, flyKeyOf, markFlightOpen, together } = await import(
    "../src/key-bindings.ts"
  );
  assert.equal(together("fly", "view"), false);
  assert.equal(together("fly", "move"), false);
  assert.equal(together("fly", "fly"), true);
  assert.equal(groupOf("fly.forward"), "fly");
  assert.equal(groupOf("view.fly"), "view");
  // As they come, none of the flight's keys clashes with another action it works with.
  const clashing = [...conflictsOf(NO_CHANGES).values()].flat();
  assert.deepEqual(
    clashing.filter((action) => action.startsWith("fly.") || action === "view.fly"),
    [],
  );
  const press = (key: string, extra: Partial<KeyPress> = {}): KeyPress => ({
    key,
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    metaKey: false,
    ...extra,
  });
  assert.equal(flyKeyOf(NO_CHANGES, press("w")), "fly.forward");
  assert.equal(flyKeyOf(NO_CHANGES, press("W", { shiftKey: true })), "fly.forward");
  assert.equal(flyKeyOf(NO_CHANGES, press("d")), "fly.right");
  assert.equal(flyKeyOf(NO_CHANGES, press(" ")), "fly.up");
  assert.equal(flyKeyOf(NO_CHANGES, press("e")), "fly.up");
  assert.equal(flyKeyOf(NO_CHANGES, press("q")), "fly.down");
  // Ctrl is a key of the flight, for down, although it is a modifier elsewhere.
  assert.equal(flyKeyOf(NO_CHANGES, press("Control", { ctrlKey: true })), "fly.down");
  // Ctrl held with another key does not change which way that key flies.
  assert.equal(flyKeyOf(NO_CHANGES, press("w", { ctrlKey: true })), "fly.forward");
  assert.equal(flyKeyOf(NO_CHANGES, press("x")), null);
  assert.equal(flyKeyOf(NO_CHANGES, press("Shift", { shiftKey: true })), null);
  // A key bound anew flies; the old one does not.
  const moved = { keys: { "fly.forward": ["I"] }, modifiers: {} };
  assert.equal(flyKeyOf(moved, press("i")), "fly.forward");
  assert.equal(flyKeyOf(moved, press("w")), null);
  // The fast key is a modifier, Shift as it comes.
  assert.equal(flyFast(NO_CHANGES, press("w", { shiftKey: true })), true);
  assert.equal(flyFast(NO_CHANGES, press("w")), false);
  assert.equal(
    flyFast({ keys: {}, modifiers: { "fly.fast": "Alt" } }, press("w", { altKey: true })),
    true,
  );
  // While flying, keys are the view's alone.
  assert.equal(flightOpen(), false);
  const release = markFlightOpen();
  assert.equal(flightOpen(), true);
  release();
  assert.equal(flightOpen(), false);
});

test("the view's key for flying is L, and every flight action has a key", () => {
  assert.deepEqual(DEFAULT_KEYS["view.fly"], ["L"]);
  for (const action of KEY_GROUPS.find((group) => group.group === "fly")?.actions ?? []) {
    assert.ok(DEFAULT_KEYS[action].length > 0, action);
  }
});
