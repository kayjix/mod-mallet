// Tests of how the Map page starts: in the relief unless the user chose the flat map.

import assert from "node:assert/strict";
import { test } from "node:test";
import { askForMapMode, mapModeOf, rememberMapMode, startingMapMode } from "../src/map-mode.ts";

test("the map is the relief for a user who never chose, and whatever is unknown", () => {
  assert.equal(mapModeOf(null), "relief");
  assert.equal(mapModeOf("something old"), "relief");
  assert.equal(mapModeOf("relief"), "relief");
  assert.equal(mapModeOf("flat"), "flat");
});

test("without a storage the map starts as the relief and a choice does not fail", () => {
  assert.equal(startingMapMode(), "relief");
  rememberMapMode("flat");
  assert.equal(startingMapMode(), "relief");
});

test("a request for a mode holds for a moment and does not touch the user's choice", () => {
  rememberMapMode("flat");
  askForMapMode("relief", 1_000);
  assert.equal(startingMapMode(1_500), "relief");
  assert.equal(startingMapMode(10_000), "relief");
  askForMapMode("flat", 1_000);
  assert.equal(startingMapMode(1_500), "flat");
  // Expired: back to what the user chose (here nothing is stored).
  assert.equal(startingMapMode(60_000), "relief");
});
