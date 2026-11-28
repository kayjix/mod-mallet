// Tests of how places of the map are found for collisions, with made-up
// worlds: no game files. Run by `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { worldShowing } from "../src/map-places.ts";

test("a spot in a city inside its walls takes the places of the world it is drawn on", () => {
  // The land with a walled city drawn on it, and an island of a mod.
  const worlds = [{ name: "Land", children: ["WalledCityWorld"] }, { name: "IslandWorld" }];
  assert.equal(worldShowing(worlds, "Land")?.name, "Land");
  assert.equal(worldShowing(worlds, "WalledCityWorld")?.name, "Land");
  assert.equal(worldShowing(worlds, "walledcityworld")?.name, "Land");
  assert.equal(worldShowing(worlds, "IslandWorld")?.name, "IslandWorld");
  assert.equal(worldShowing(worlds, "Nowhere"), undefined);
});
