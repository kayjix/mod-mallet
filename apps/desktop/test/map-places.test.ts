// Tests of how places of the map are found for collisions, with made-up
// worlds: no game files. A city world that uses Tamriel's land is drawn on
// Tamriel's map, and so are its collisions. Run by
// `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { MapSpot } from "../src/generated/rendered-report";
import { readLand, spotsNear, worldShowing } from "../src/map-places.ts";

test("a spot in a city inside its walls takes the places of the world it is drawn on", () => {
  // The land with a walled city drawn on it, and an island of a mod.
  const worlds = [{ name: "Land", children: ["WalledCityWorld"] }, { name: "IslandWorld" }];
  assert.equal(worldShowing(worlds, "Land")?.name, "Land");
  assert.equal(worldShowing(worlds, "WalledCityWorld")?.name, "Land");
  assert.equal(worldShowing(worlds, "walledcityworld")?.name, "Land");
  assert.equal(worldShowing(worlds, "IslandWorld")?.name, "IslandWorld");
  assert.equal(worldShowing(worlds, "Nowhere"), undefined);
});

/** A collision in `world` at `x`, `y` game units. */
function spot(finding: string, world: string, x: number, y: number): MapSpot {
  return {
    finding,
    location: { type: "exterior", world, x: Math.floor(x / 4096), y: Math.floor(y / 4096) },
    position: [x, y, 0],
  } as unknown as MapSpot;
}

const tamriel = { name: "Tamriel", children: ["WhiterunWorld"] };
const spots = [
  spot("in-the-city", "WhiterunWorld", 1000, 0),
  spot("outside", "Tamriel", 2000, 0),
  spot("elsewhere", "Solstheim", 1000, 0),
];

test("a place's card lists the collisions of the cities drawn on its map", () => {
  const found = spotsNear(spots, tamriel, [0, 0], 400).map((each) => each.spot.finding);
  assert.deepEqual(found, ["in-the-city", "outside"]);
});

test("a world without cities lists only its own", () => {
  const found = spotsNear(spots, { name: "Solstheim" }, [0, 0], 400).map(
    (each) => each.spot.finding,
  );
  assert.deepEqual(found, ["elsewhere"]);
});

test("land that cannot be read is null, not a throw", () => {
  const base = { columns: 1, rows: 1, samples: 1, lowest: 0, highest: 10 };
  assert.equal(readLand({ ...base, heights: "!!not base64!!", water: "AA==" } as never), null);
  assert.equal(readLand({ ...base, heights: "AAA=", water: "!!" } as never), null);
  assert.equal(readLand({ ...base, heights: "AAA=" } as never), null);
  const land = readLand({ ...base, heights: "AAA=", water: "AA==" } as never);
  assert.equal(land?.width, 1);
});
