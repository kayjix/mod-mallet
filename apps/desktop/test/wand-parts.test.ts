// Tests of what the magic wand offers for a selection, with made-up parts:
// no view, no game files. Run by `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { offersFor, splitParts, takenWith } from "../src/wand-parts.ts";

/** A part with a name to tell it by and whether the game relies on it. */
const part = (name: string, anchored = false) => ({ name, anchored });

const names = (parts: { name: string }[]) => parts.map((one) => one.name);

test("a selection of visible parts offers hiding them, and nothing else", () => {
  const group = [part("a"), part("b"), part("c")];
  const split = splitParts(group, () => false);
  assert.deepEqual(names(split.visible), ["a", "b", "c"]);
  assert.equal(split.hidden.length, 0);
  assert.deepEqual(offersFor(split, false), [{ direction: "hide", count: 3, primary: true }]);
});

test("a selection of hidden parts offers showing them again, and nothing else", () => {
  const group = [part("a"), part("b")];
  const split = splitParts(group, () => true);
  assert.deepEqual(names(split.hidden), ["a", "b"]);
  assert.deepEqual(offersFor(split, true), [{ direction: "show", count: 2, primary: true }]);
});

test("a mixed selection offers both ways, the picked object's own first", () => {
  const hiddenNames = new Set(["a", "b"]);
  const group = [part("a"), part("b"), part("c"), part("d"), part("e")];
  const split = splitParts(group, (one) => hiddenNames.has(one.name));
  assert.equal(split.hidden.length, 2);
  assert.equal(split.visible.length, 3);
  assert.deepEqual(offersFor(split, true), [
    { direction: "show", count: 2, primary: true },
    { direction: "hide", count: 3, primary: false },
  ]);
  assert.deepEqual(offersFor(split, false), [
    { direction: "hide", count: 3, primary: true },
    { direction: "show", count: 2, primary: false },
  ]);
});

test("parts the game relies on are never offered for hiding, and are counted as staying", () => {
  const group = [part("a"), part("tied", true), part("b")];
  const split = splitParts(group, () => false);
  assert.deepEqual(names(split.hideable), ["a", "b"]);
  assert.equal(split.tied, 1);
  assert.deepEqual(offersFor(split, false), [{ direction: "hide", count: 2, primary: true }]);
});

test("hidden parts the game relies on can still be shown again", () => {
  const group = [part("tied", true), part("a")];
  const split = splitParts(group, (one) => one.name === "tied");
  assert.equal(split.tied, 0);
  assert.deepEqual(offersFor(split, true), [
    { direction: "show", count: 1, primary: true },
    { direction: "hide", count: 1, primary: false },
  ]);
});

test("a selection of only tied visible parts offers nothing", () => {
  const split = splitParts([part("tied", true)], () => false);
  assert.deepEqual(offersFor(split, false), []);
});

test("an empty selection offers nothing", () => {
  assert.deepEqual(
    offersFor(
      splitParts([], () => false),
      false,
    ),
    [],
  );
});

test("hiding a mod's part here takes what the wand takes from it, each once (ADR 0103)", () => {
  // A gate of two pieces with a banner on each, and a second gate.
  const shown = ["gate:1", "gate:2", "banner:1", "banner:2", "other:1"].map((key) => ({ key }));
  const keyOf = (object: { key: string }) => object.key;
  const wand: Record<string, string[]> = {
    "gate:1": ["gate:1", "gate:2", "banner:1", "banner:2"],
    "gate:2": ["gate:2", "gate:1", "banner:2", "banner:1"],
  };
  const take = (object: { key: string }) =>
    (wand[object.key] ?? [object.key]).map((key) => ({ key }));
  const found = takenWith(["gate:1", "gate:2"], shown, take, keyOf);
  assert.deepEqual(found?.map(keyOf), ["gate:1", "gate:2", "banner:1", "banner:2"]);
});

test("a view of another place offers no count of nothing (ADR 0103)", () => {
  // The view still holds Honningbrew Meadery while the spot is at the
  // stables: none of the spot's parts is there, so there is nothing to
  // count yet, where "within 40 m" counted 0 objects.
  const shown = ["scaffold:1", "scaffold:2"].map((key) => ({ key }));
  const keyOf = (object: { key: string }) => object.key;
  assert.equal(
    takenWith(["wall:1"], shown, (object) => [object], keyOf),
    null,
  );
  assert.equal(
    takenWith(["wall:1"], [], (object) => [object], keyOf),
    null,
  );
});
