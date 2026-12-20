// Tests of what goes back to the game's version with an object (ADR 0117),
// with a made-up scene of boxes: a house of the game a city mod changed,
// a cabinet the mod put inside it with a plate on it, a sign the mod hung
// on its wall, a porch the mod built onto it with a barrel on the porch,
// and the mod's next house beside it. No view, no game files.

import assert from "node:assert/strict";
import { test } from "node:test";
import { RESTORE_LEVELS, restoreChain, standingOn, type WandPart } from "../src/wand-chain.ts";

interface Named extends WandPart {
  name: string;
}

function part(
  name: string,
  centre: [number, number, number],
  half: [number, number, number],
  owner = "city.esp",
): Named {
  return {
    name,
    model: `meshes/city/${name.toLowerCase()}.nif`,
    owner,
    plugin: owner,
    box: {
      centre,
      axes: [
        [1, 0, 0],
        [0, 1, 0],
        [0, 0, 1],
      ],
      half,
    },
    size: 2 * Math.max(...half),
    cells: null,
  };
}

const scene: Named[] = [
  // The game's house, changed by the city mod: it counts as the mod's.
  part("House", [0, 0, 200], [300, 300, 200]),
  part("Cabinet", [0, 0, 60], [60, 30, 60]),
  part("Plate", [0, 0, 125], [12, 12, 5]),
  part("Porch", [380, 0, 20], [80, 200, 20]),
  part("Barrel", [380, 0, 75], [30, 30, 35]),
  part("NextHouse", [1000, 0, 200], [300, 300, 200]),
  // Another mod's lantern on the porch.
  part("Lantern", [400, 100, 60], [10, 10, 20], "lights.esp"),
];
const names = (indices: number[]) => indices.map((index) => scene[index]?.name).sort();

test("at the first level only the object goes back", () => {
  assert.deepEqual(names(restoreChain(scene, 0, RESTORE_LEVELS.object)), ["House"]);
});

test("then what of its mod stands on it or lies inside it, link by link; neighbours stay", () => {
  assert.deepEqual(names(restoreChain(scene, 0, RESTORE_LEVELS.standing)), [
    "Cabinet",
    "House",
    "Plate",
  ]);
});

test("then the mod's changes built onto it, with what stands on those", () => {
  const found = names(restoreChain(scene, 0, RESTORE_LEVELS.touching));
  assert.deepEqual(found, ["Barrel", "Cabinet", "House", "Plate", "Porch"]);
  assert.ok(!found.includes("NextHouse"));
});

test("the check names what another mod stood on what goes back", () => {
  const chain = restoreChain(scene, 0, RESTORE_LEVELS.touching);
  const others = scene.map((_, index) => index).filter((index) => !chain.includes(index));
  assert.deepEqual(names(standingOn(scene, chain, others)), ["Lantern"]);
});

test("the chain never grows past its cap, even when everything lies inside the first part", () => {
  const crowd: Named[] = [part("Hall", [0, 0, 200], [900, 900, 200])];
  for (let index = 0; index < 400; index++) {
    crowd.push(
      part(
        `Crate${index}`,
        [(index % 20) * 40 - 400, Math.floor(index / 20) * 40 - 400, 60],
        [10, 10, 10],
      ),
    );
  }
  const chain = restoreChain(crowd, 0, RESTORE_LEVELS.standing);
  assert.ok(chain.length <= 300, `${chain.length}`);
  assert.ok(chain.length > 1);
});
