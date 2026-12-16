// Tests of how far Step by step has come, with made-up steps, duels and
// places: no window, no game files. Run by `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { isTheGamesOwn } from "../src/game-plugins.ts";
import { assetTally, isStepDone, MeasuredPlaces, seenOnShow } from "../src/review-progress.ts";

test("the report gets its ✓ once it is shown", () => {
  // Steps with a count are done at 0; the world map once left with "Next step".
  assert.equal(isStepDone("assets", 0, []), true);
  assert.equal(isStepDone("assets", 3, ["assets"]), false);
  assert.equal(isStepDone("map", null, []), false);
  assert.equal(isStepDone("map", null, ["map"]), true);
  // The report has no "Next step": showing it is what counts.
  const seen = seenOnShow(["install", "assets", "map", "collisions"], "report");
  assert.equal(isStepDone("report", null, seen), true);
  // Other steps are not seen by being shown alone.
  assert.deepEqual(seenOnShow([], "map"), []);
  // Nothing changes when it was seen before.
  const before = ["report"] as const;
  assert.equal(seenOnShow(before, "report"), before);
});

test("the report counts decided asset collisions in the same list as the open ones", () => {
  // Three duels about files, one of them decided.
  const duels = [{ duel: { id: "a" } }, { duel: { id: "b" } }, { duel: { id: "c" } }];
  assert.deepEqual(assetTally(duels, { b: 1 }), { open: 2, decided: 1, total: 3 });
  assert.deepEqual(assetTally([], {}), { open: 0, decided: 0, total: 0 });
});

test("measured places are kept when the page is left, and forgotten with a new scan", () => {
  const measured = new MeasuredPlaces<object, string[]>();
  const scan = {};
  measured.add(scan, "village|fort", ["gate", "wall"]);
  // The page opened again with the same scan finds it.
  assert.deepEqual(measured.of(scan).get("village|fort"), ["gate", "wall"]);
  // A new scan starts afresh.
  assert.equal(measured.of({}).size, 0);
});

test("a re-check that read only the manager's part keeps what was measured", () => {
  const measured = new MeasuredPlaces<object, string[]>();
  const before = {};
  const after = {};
  measured.add(before, "village|fort", ["gate"]);
  measured.carry(before, after);
  assert.deepEqual(measured.of(after).get("village|fort"), ["gate"]);
  // What the new report measured since is not overwritten by carrying.
  const later = {};
  measured.add(later, "village|fort", ["wall"]);
  measured.carry(before, later);
  assert.deepEqual(measured.of(later).get("village|fort"), ["wall"]);
});

test("what was kept on disk seeds a report and every new measurement is told", () => {
  const measured = new MeasuredPlaces<object, string[]>();
  const told: number[] = [];
  measured.onChange = (places) => told.push(places.size);
  const scan = {};
  measured.seed(scan, [["a|b", ["x"]]]);
  assert.equal(measured.of(scan).size, 1);
  measured.add(scan, "c|d", ["y"]);
  assert.deepEqual(told, [2]);
  // Nothing kept: nothing seeded.
  const empty = {};
  measured.seed(empty, []);
  assert.equal(measured.of(empty).size, 0);
});

test("an object of the game stays the game's own after a mod moved it", () => {
  // A wall of the game a mod moved: its record still comes from the game.
  assert.equal(isTheGamesOwn({ plugin: "Skyrim.esm" }), true);
  assert.equal(isTheGamesOwn({ plugin: "Dawnguard.esm" }), true);
  assert.equal(isTheGamesOwn({ plugin: "Village.esp" }), false);
});
