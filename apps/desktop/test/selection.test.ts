// Tests of picking several objects in the 3D views and moving them as one
// (ADR 0094), with made-up parts: no view, no game files. Run by
// `npm test --workspace apps/desktop`.
//
// Made up: a farm gate of three gate parts from one mod, two torches and
// a lantern from a lighting mod, and a cart of a third mod beside it.

import assert from "node:assert/strict";
import { test } from "node:test";
import { lookAt, multiply, perspective } from "../src/gl.ts";
import {
  COMPANION_MARGIN,
  cardObjectOf,
  companionsOf,
  draftBy,
  groundAt,
  inverse,
  keepsDraft,
  middleOf,
  type PickStep,
  pickHowOf,
  pickStep,
  pressDrags,
  STILL,
  selectionOf,
  summaryOf,
} from "../src/selection.ts";

interface Part {
  name: string;
  plugin: string;
  position: [number, number, number];
}

const part = (name: string, plugin: string, x: number, y: number, z = 0): Part => ({
  name,
  plugin,
  position: [x, y, z],
});

const gateLeft = part("gate left", "Restored.esp", 0, 0);
const gateMiddle = part("gate middle", "Restored.esp", 100, 0);
const gateRight = part("gate right", "Restored.esp", 200, 0);
const torchLeft = part("torch left", "Lights.esp", -20, 10, 120);
const torchRight = part("torch right", "Lights.esp", 220, 10, 120);
const lantern = part("lantern", "Lights.esp", 100, -150, 80);
const cart = part("cart", "Carts.esp", 400, 0);

const key = (one: Part) => one.name;
const names = (parts: readonly Part[]) => parts.map(key);

/** The magic wand: the gate's parts go together, everything else alone. */
const wand = (object: Part): Part[] =>
  object.plugin === "Restored.esp"
    ? [object, ...[gateLeft, gateMiddle, gateRight].filter((other) => other !== object)]
    : [object];

/** Clicks one after the other, as the views make the selection from them. */
function click(
  clicks: { object: Part | null; shift?: boolean; ctrl?: boolean }[],
  take: (object: Part) => Part[] = wand,
) {
  let steps: PickStep<Part>[] = [];
  let selection: Part[] = [];
  for (const one of clicks) {
    const how = pickHowOf({
      shiftKey: one.shift === true,
      ctrlKey: one.ctrl === true,
      metaKey: false,
    });
    steps = pickStep(steps, selection, one.object, how, key);
    selection = selectionOf(steps, take, key);
  }
  return { steps, selection };
}

test("the keys pick as the part lists do: Ctrl toggles, Shift adds, alone picks anew", () => {
  assert.equal(pickHowOf({ shiftKey: false, ctrlKey: false, metaKey: false }), "only");
  assert.equal(pickHowOf({ shiftKey: true, ctrlKey: false, metaKey: false }), "add");
  assert.equal(pickHowOf({ shiftKey: false, ctrlKey: true, metaKey: false }), "toggle");
  assert.equal(pickHowOf({ shiftKey: false, ctrlKey: false, metaKey: true }), "toggle");
  // Both held: Ctrl wins, so that one object can be taken out of a group.
  assert.equal(pickHowOf({ shiftKey: true, ctrlKey: true, metaKey: false }), "toggle");
});

test("a click picks what the wand takes; another click picks anew", () => {
  assert.deepEqual(names(click([{ object: gateMiddle }]).selection), [
    "gate middle",
    "gate left",
    "gate right",
  ]);
  assert.deepEqual(names(click([{ object: gateMiddle }, { object: cart }]).selection), ["cart"]);
});

test("the wand's take, then the torches and the lantern added one by one with Ctrl", () => {
  const { selection } = click([
    { object: gateLeft },
    { object: torchLeft, ctrl: true },
    { object: torchRight, ctrl: true },
    { object: lantern, ctrl: true },
  ]);
  assert.deepEqual(names(selection), [
    "gate left",
    "gate middle",
    "gate right",
    "torch left",
    "torch right",
    "lantern",
  ]);
});

test("Ctrl on a picked object takes it out; again puts it back", () => {
  const out = click([{ object: gateLeft }, { object: gateMiddle, ctrl: true }]);
  assert.deepEqual(names(out.selection), ["gate left", "gate right"]);
  const back = click([
    { object: gateLeft },
    { object: gateMiddle, ctrl: true },
    { object: gateMiddle, ctrl: true },
  ]);
  assert.deepEqual(names(back.selection), ["gate left", "gate right", "gate middle"]);
});

test("Shift adds what the wand takes with the object clicked", () => {
  const { selection } = click([{ object: torchLeft }, { object: gateRight, shift: true }]);
  assert.deepEqual(names(selection), ["torch left", "gate right", "gate left", "gate middle"]);
});

test("a click on nothing clears, unless a key is held", () => {
  assert.equal(click([{ object: gateLeft }, { object: null }]).selection.length, 0);
  assert.equal(click([{ object: gateLeft }, { object: null, ctrl: true }]).selection.length, 3);
  assert.equal(click([{ object: gateLeft }, { object: null, shift: true }]).selection.length, 3);
});

test("a selection is made anew at another level of the wand, keeping what Ctrl changed", () => {
  const clicks = [
    { object: gateLeft },
    { object: gateRight, ctrl: true },
    { object: lantern, ctrl: true },
  ];
  const { steps } = click(clicks);
  // At a level that takes nothing along, the gate's other parts go, the
  // lantern stays, and the part taken out stays out.
  assert.deepEqual(names(selectionOf(steps, (object) => [object], key)), ["gate left", "lantern"]);
  assert.deepEqual(names(selectionOf(steps, wand, key)), ["gate left", "gate middle", "lantern"]);
});

test("the card shows the object clicked last while it is picked", () => {
  const one = click([{ object: gateLeft }, { object: lantern, ctrl: true }]);
  assert.equal(cardObjectOf(one.steps, one.selection, key)?.name, "lantern");
  const dropped = click([
    { object: gateLeft },
    { object: lantern, ctrl: true },
    { object: lantern, ctrl: true },
  ]);
  assert.equal(cardObjectOf(dropped.steps, dropped.selection, key)?.name, "gate left");
  assert.equal(cardObjectOf([], [], key), null);
});

test("the middle of a group is where its parts stand with their moves", () => {
  const middle = middleOf([gateLeft, gateRight], (object) =>
    object === gateRight ? [100, 0, 0] : null,
  );
  assert.deepEqual(middle, [150, 0, 0]);
  assert.deepEqual(
    middleOf([], () => null),
    [0, 0, 0],
  );
});

test("a draft adds steps and turns in whole units and degrees", () => {
  const draft = draftBy(draftBy(STILL, [7.4, -35, 0], 350), [0, 0, 7], 20);
  assert.deepEqual(draft, { offset: [7, -35, 7], degrees: 10 });
  assert.equal(draftBy(STILL, [0, 0, 0], -5).degrees, 355);
});

test("the summary counts the objects by mod and says how far and which way", () => {
  const draft = { offset: [100, 100, 0] as [number, number, number], degrees: 345 };
  const summary = summaryOf(
    [gateLeft, gateMiddle, gateRight, torchLeft, torchRight, lantern],
    draft,
    (object) => object.plugin,
  );
  assert.equal(summary.count, 6);
  assert.deepEqual(summary.byMod, [
    { plugin: "Lights.esp", count: 3 },
    { plugin: "Restored.esp", count: 3 },
  ]);
  assert.equal(Math.round(summary.along), 141);
  assert.equal(summary.heading, "ne");
  assert.equal(summary.turn, -15);
  assert.equal(
    summaryOf([cart], { offset: [0, -70, 0], degrees: 0 }, (o) => o.plugin).heading,
    "s",
  );
  assert.equal(summaryOf([cart], { offset: [0, 0, 7], degrees: 0 }, (o) => o.plugin).heading, null);
});

test("the inverse of a matrix undoes it", () => {
  const matrix = multiply(
    perspective(0.7, 1.5, 0.01, 100),
    lookAt([3, -4, 2], [0, 0, 0], [0, 0, 1]),
  );
  const back = inverse(matrix);
  assert.ok(back !== null);
  // matrix · back is the identity.
  for (let row = 0; row < 4; row++) {
    for (let column = 0; column < 4; column++) {
      let sum = 0;
      for (let k = 0; k < 4; k++) {
        sum += (matrix[k * 4 + row] ?? 0) * (back[column * 4 + k] ?? 0);
      }
      assert.ok(Math.abs(sum - (row === column ? 1 : 0)) < 1e-4, `${row},${column}: ${sum}`);
    }
  }
  assert.equal(inverse(new Float32Array(16)), null);
});

test("a point of the screen meets the ground where the camera looks", () => {
  // The views draw a game unit as 1/4096 of their own; here heights are
  // raised twice as the map's relief may.
  const unit = 4096;
  const raise = 2;
  const target: [number, number, number] = [1, 2, (300 / unit) * raise];
  const matrix = multiply(
    perspective(0.7, 1.5, 0.001, 100),
    lookAt([1, 1.5, 0.6], target, [0, 0, 1]),
  );
  const middle = groundAt(matrix, [0, 0], 300, unit, raise);
  assert.ok(middle !== null);
  assert.ok(Math.abs(middle[0] - unit) < 1, `${middle[0]}`);
  assert.ok(Math.abs(middle[1] - 2 * unit) < 1, `${middle[1]}`);
  // Further up the screen is further away from the camera, to the north here.
  const above = groundAt(matrix, [0, 0.3], 300, unit, raise);
  assert.ok(above !== null && above[1] > middle[1]);
  // Looking at the sky meets no ground.
  const sky = multiply(perspective(0.7, 1.5, 0.001, 100), lookAt([0, 0, 1], [0, 1, 2], [0, 0, 1]));
  assert.equal(groundAt(sky, [0, 0], 0, unit), null);
});

test("what has nothing to draw in a moved object goes along with it, nothing else", () => {
  // A brazier 60 units across and 100 high, its fire and smoke inside and
  // above it; a marker of a bench beside it; a fire far away.
  const brazier = part("brazier", "Lights.esp", 1000, 1000, 0);
  const fire = part("fire", "Gate.esp", 1000, 1000, 100);
  const smoke = part("smoke", "Gate.esp", 1004, 1002, 100 + COMPANION_MARGIN - 1);
  const marker = part("marker", "Gate.esp", 1200, 1000, 0);
  const far = part("far fire", "Gate.esp", 3000, 1000, 100);
  const box = (object: Part) =>
    object === brazier
      ? {
          centre: [1000, 1000, 50] as [number, number, number],
          axes: [
            [1, 0, 0],
            [0, 1, 0],
            [0, 0, 1],
          ] as [[number, number, number], [number, number, number], [number, number, number]],
          half: [30, 30, 50] as [number, number, number],
        }
      : null;
  const along = companionsOf([brazier], [fire, smoke, marker, far, brazier], box, key);
  assert.deepEqual(names(along), ["fire", "smoke"]);
  // The summary counts them apart from what was picked.
  const summary = summaryOf(
    [brazier],
    { offset: [70, 0, 0], degrees: 0 },
    (o) => o.plugin,
    along.length,
  );
  assert.equal(summary.count, 1);
  assert.equal(summary.companions, 2);
  assert.equal(summary.heading, "e");
});

test("what went along with a first move goes along with the next one too (ADR 0103)", () => {
  // The Whiterun gate: a wall cap with a sentry's marker on it, both moved
  // 4 m west and 11 m north before. The wall is moved again: the marker
  // stands in it where both are now, not where both stood.
  const wall = part("wall", "Gate.esp", 1000, 1000, 0);
  const sentry = part("sentry", "Gate.esp", 1010, 1000, 40);
  // A marker of another mod where the wall stood before its first move.
  const stranger = part("stranger", "Other.esp", 1000, 1000, 40);
  const moved = new Map<string, [number, number, number]>([
    [key(wall), [-260, 800, 0]],
    [key(sentry), [-260, 800, 0]],
  ]);
  const offsetOf = (object: Part) => moved.get(key(object)) ?? null;
  const box = (object: Part) =>
    object === wall
      ? {
          // Its box where its move puts it.
          centre: [740, 1800, 50] as [number, number, number],
          axes: [
            [1, 0, 0],
            [0, 1, 0],
            [0, 0, 1],
          ] as [[number, number, number], [number, number, number], [number, number, number]],
          half: [150, 40, 100] as [number, number, number],
        }
      : null;
  const along = companionsOf([wall], [sentry, stranger], box, key, offsetOf);
  assert.deepEqual(names(along), ["sentry"]);
});

test("in the move mode Ctrl+click takes a picked object out instead of dragging", () => {
  const none = { shiftKey: false, ctrlKey: false, metaKey: false };
  assert.equal(pressDrags(none), true);
  // The warning about an object the game relies on says to take it out
  // with Ctrl+click: that press must pick, not drag.
  assert.equal(pressDrags({ ...none, ctrlKey: true }), false);
  assert.equal(pressDrags({ ...none, metaKey: true }), false);
  assert.equal(pressDrags({ ...none, shiftKey: true }), false);
});

test("a move being made is dropped for a new pick, kept when objects are taken out", () => {
  const gate = part("gate", "Gate.esp", 0, 0, 0);
  const guard = part("guard", "Gate.esp", 10, 0, 0);
  const cart = part("cart", "Cart.esp", 500, 0, 0);
  const first: PickStep<Part>[] = [{ object: gate, how: "wand" }];
  // The same clicks made anew (another wand level, models arriving) keep it.
  assert.equal(keepsDraft(first, first), true);
  // Ctrl+click takes the guard out: the gate goes on moving as drafted.
  const without = pickStep(first, [gate, guard], guard, "toggle", key);
  assert.equal(keepsDraft(first, without), true);
  // A plain click on the cart: the gate's move is not the cart's.
  assert.equal(keepsDraft(first, pickStep(first, [gate, guard], cart, "only", key)), false);
  // Ctrl+click adds the cart, Shift+click adds it with the wand: neither
  // carries the move over to it.
  assert.equal(keepsDraft(first, pickStep(first, [gate, guard], cart, "toggle", key)), false);
  assert.equal(keepsDraft(first, pickStep(first, [gate, guard], cart, "add", key)), false);
  // Picking nothing.
  assert.equal(keepsDraft(first, []), false);
});
