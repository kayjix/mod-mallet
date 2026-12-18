// Tests of how the Map page starts: in the relief unless the user chose the flat map.

import assert from "node:assert/strict";
import { test } from "node:test";
import { mapModeOf, rememberMapMode, startingMapMode } from "../src/map-mode.ts";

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
