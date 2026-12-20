// Tests of the game's version that Automatic takes back by default (ADR
// 0116, 0117): one case per clause of the filter. Made up: a bridge mod
// swapped the game's stone bridge for a wooden one, a tower mod stands on it.

import assert from "node:assert/strict";
import { test } from "node:test";
import { askedGameVersion, safeGameVersion } from "../src/game-version.ts";

const GAME = "Skyrim.esm";
const stone = {
  plugin: GAME,
  name: "Bridge01",
  model: "meshes/bridge01.nif",
  off: false,
  position: [1, 2, 3] as [number, number, number],
  rotation: [0, 0, 0] as [number, number, number],
  scale: 1000,
};

interface Variant {
  changed?: [boolean, boolean];
  reliedOn?: [boolean, boolean];
  inTheWay?: [boolean, boolean];
  back?: typeof stone;
  name?: string;
}

/** A passage with one object of the game; keeping side 1 brings `back` home. */
function passageWith(variant: Variant = {}) {
  const back = variant.back ?? stone;
  return {
    plugins: ["Bridges.esp", "Towers.esp"],
    location: { type: "exterior", world: "Tamriel", x: 8, y: -4 },
    parts: [[], []],
    min: [0, 0, 0],
    max: [1, 1, 1],
    game: [
      {
        object: { plugin: GAME, localId: 1 },
        name: variant.name ?? "WoodBridge",
        winner: "Bridges.esp",
        now: [1, 2, 3],
        changed: variant.changed ?? [true, false],
        reliedOn: variant.reliedOn ?? [false, true],
        inTheWay: variant.inTheWay,
        keep: [null, back],
        original: stone,
      },
    ],
  } as never;
}

test("the stone bridge the kept side stands on comes back", () => {
  assert.equal(safeGameVersion(passageWith(), 1).length, 1);
});

test("nothing comes back where the other side did not change the object", () => {
  assert.deepEqual(safeGameVersion(passageWith({ changed: [false, false] }), 1), []);
});

test("nothing comes back where the kept side does not rely on it", () => {
  const passage = passageWith({ reliedOn: [false, false], inTheWay: [false, true] });
  assert.deepEqual(safeGameVersion(passage, 1), []);
  // Such a version is a question, not a default.
  assert.equal(askedGameVersion(passage, 1).length, 1);
});

test("a version that switches the object off is never taken without a question", () => {
  const passage = passageWith({ back: { ...stone, off: true } });
  assert.deepEqual(safeGameVersion(passage, 1), []);
  assert.equal(askedGameVersion(passage, 1).length, 1);
});

test("a version without a name, or the same base object, is not a swap", () => {
  assert.deepEqual(safeGameVersion(passageWith({ back: { ...stone, name: "" } }), 1), []);
  assert.deepEqual(safeGameVersion(passageWith({ name: "Bridge01" }), 1), []);
});

test("nothing is asked where the safe default is everything", () => {
  assert.deepEqual(askedGameVersion(passageWith(), 1), []);
});
