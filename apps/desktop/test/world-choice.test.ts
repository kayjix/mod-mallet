// Tests the choices of "Mallet your world": kept per place as
// `pathworld:<place key>` with the JSON of the choice and its fingerprint,
// taken back by removing the key, read in a fixed order for the patch.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { WorldCheck, WorldChoice } from "../src/generated/world-check";
import { freshMemory, isAccepted } from "../src/mal-paths.ts";
import {
  acceptAll,
  goodChoiceOf,
  keptWorldChoice,
  laysAnew,
  pathWorldKey,
  pathWorldsOf,
  placeKeyOf,
  placeNameOf,
  readWorldChoice,
  withWorldChoice,
} from "../src/world-choice.ts";
import { check, field, inn, place, stables } from "./support/world-fixtures.ts";

const choice = (location: typeof stables) => ({
  location,
  fingerprint: "f1",
  steps: [{ type: "dissolve" as const }],
});

test("a place's key is lower case and never holds a form id", () => {
  assert.equal(placeKeyOf(stables), "tamriel|42,-23");
  assert.equal(placeKeyOf(inn), "cell:oldtowninn");
  assert.equal(pathWorldKey(stables), "pathworld:tamriel|42,-23");
});

test("a choice is kept, read back and taken back", () => {
  const kept = withWorldChoice({}, stables, choice(stables));
  assert.deepEqual(keptWorldChoice(kept, stables), choice(stables));
  assert.equal(keptWorldChoice(kept, field), null);
  const taken = withWorldChoice(kept, stables, null);
  assert.equal(keptWorldChoice(taken, stables), null);
  assert.deepEqual(Object.keys(taken), []);
});

test("keeping a choice leaves the other choices alone", () => {
  const before = { "pathfix:abc": "leave" };
  const kept = withWorldChoice(before, stables, choice(stables));
  assert.equal(kept["pathfix:abc"], "leave");
  assert.deepEqual(before, { "pathfix:abc": "leave" });
});

test("the patch gets the choices in the order of their keys, and nothing damaged", () => {
  const kept = withWorldChoice(withWorldChoice({}, stables, choice(stables)), field, choice(field));
  kept["pathworld:broken"] = "{not json";
  kept["pathworld:old"] = JSON.stringify({ steps: "no" });
  const found = pathWorldsOf(kept);
  assert.deepEqual(
    found.map((each) => placeKeyOf(each.location)),
    ["tamriel|42,-23", "tamriel|8,-3"],
  );
  assert.equal(readWorldChoice(null), null);
});

test("a place is named for people by its cell or its world and cell", () => {
  assert.equal(placeNameOf(stables), "Tamriel 42,-23");
  assert.equal(placeNameOf(inn), "OldTownInn");
});

test("accept all keeps the choice of every place that has one and remembers it", () => {
  const good = check(stables, [{ type: "dissolve" }]);
  const nothing = check(field, []);
  const taken = acceptAll({}, freshMemory(), [
    { place: place(stables, "tamriel|42,-23", "repairable"), check: good },
    { place: place(field, "tamriel|8,-3", "repairable"), check: nothing },
    { place: place(inn, "cell:oldtowninn", "repairable"), check: null },
  ]);
  assert.deepEqual(Object.keys(taken.choices), [pathWorldKey(stables)]);
  assert.equal(isAccepted(taken.memory, "tamriel|42,-23"), true);
  assert.equal(isAccepted(taken.memory, "tamriel|8,-3"), false);
  assert.equal(isAccepted(taken.memory, "cell:oldtowninn"), false);
});

test("accept all takes paths laid anew only where they are rated good", () => {
  const steps: WorldChoice["steps"] = [
    { type: "dissolve" },
    { type: "relay", within: [0, 0, 100, 100] },
  ];
  const rated = (tier: "good" | "okay") =>
    ({ ...check(stables, steps), relay: { tier } }) as unknown as WorldCheck;
  // Rated good: the whole choice.
  assert.deepEqual(goodChoiceOf(rated("good"))?.steps, steps);
  // Rated okay: the cut alone; the region waits to be looked at.
  assert.deepEqual(goodChoiceOf(rated("okay"))?.steps, [{ type: "dissolve" }]);
  const taken = acceptAll({}, freshMemory(), [
    { place: place(stables, "tamriel|42,-23", "repairable"), check: rated("okay") },
  ]);
  const kept = readWorldChoice(taken.choices[pathWorldKey(stables)]);
  assert.equal(laysAnew(kept), false);
  assert.deepEqual(kept?.steps, [{ type: "dissolve" }]);
  // A choice that only lays anew and is not rated good is not taken at all.
  const only = {
    ...check(stables, [{ type: "relay", within: [0, 0, 1, 1] }]),
    relay: { tier: "okay" },
  } as unknown as WorldCheck;
  assert.equal(goodChoiceOf(only), null);
  assert.equal(goodChoiceOf(null), null);
  assert.equal(laysAnew(goodChoiceOf(rated("good"))), true);
});

test("accept all changes nothing where nothing was read", () => {
  const memory = freshMemory();
  const taken = acceptAll({ other: "x" }, memory, []);
  assert.deepEqual(taken.choices, { other: "x" });
  assert.equal(taken.memory, memory);
});
