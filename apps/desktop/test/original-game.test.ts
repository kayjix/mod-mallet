// Tests of "Original game" at a spot: the second mod's parts go with the
// spot's choice, the first mod's one by one, and taking it back leaves
// nothing of the first mod's hiding behind.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { SpotPart } from "../src/generated/rendered-report.ts";
import {
  chooseOriginalGame,
  goingObjects,
  isOriginalGame,
  releaseOriginalGame,
} from "../src/original-game.ts";
import { matchKey } from "../src/patch.ts";

const part = (plugin: string, localId: number, hideable = true): SpotPart =>
  ({
    hideable,
    name: "Wall",
    object: { plugin, localId },
    plugin,
  }) as unknown as SpotPart;

test("only parts that may go are taken along", () => {
  const parts = [part("A.esp", 1), part("A.esp", 2, false), part("Skyrim.esm", 3)];
  assert.deepEqual(
    goingObjects(parts).map((object) => object.localId),
    [1],
  );
});

test("the original game hides the second mod by the spot and the first by object", () => {
  const first = [part("A.esp", 1), part("A.esp", 2)];
  const next = chooseOriginalGame({}, "spot", first, "B.esp");
  assert.equal(next.spot, "B.esp");
  const hidden = new Set(goingObjects(first).map(matchKey));
  assert.equal(hidden.size, 2);
  assert.ok(isOriginalGame(next.spot, first, "B.esp", (object) => hidden.has(matchKey(object))));
});

test("keeping the first mod is not the original game while its parts show", () => {
  const first = [part("A.esp", 1)];
  assert.equal(
    isOriginalGame("B.esp", first, "B.esp", () => false),
    false,
  );
  assert.equal(
    isOriginalGame(null, first, "B.esp", () => true),
    false,
  );
});

test("a first mod with nothing that may go cannot be kept as the game", () => {
  assert.equal(
    isOriginalGame("B.esp", [part("A.esp", 1, false)], "B.esp", () => true),
    false,
  );
});

test("releasing takes back the first mod's hiding and nothing else", () => {
  const first = [part("A.esp", 1)];
  const game = chooseOriginalGame({ other: "C.esp" }, "spot", first, "B.esp");
  const released = releaseOriginalGame(game, first);
  assert.equal(released.other, "C.esp");
  assert.equal(released.spot, "B.esp");
  assert.equal(Object.keys(released).length, 2);
});
