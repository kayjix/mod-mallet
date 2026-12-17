import assert from "node:assert/strict";
import { test } from "node:test";
import {
  DEFAULT_NAMES,
  nextNamesMode,
  parseNamesMode,
  writesObjects,
  writesPlaces,
} from "../src/names-mode.ts";

test("what was stored before the switch had three states still reads", () => {
  assert.equal(parseNamesMode("on"), "all");
  assert.equal(parseNamesMode("off"), "off");
  assert.equal(parseNamesMode("places"), "places");
  assert.equal(parseNamesMode(null), DEFAULT_NAMES);
  assert.equal(parseNamesMode("nonsense"), DEFAULT_NAMES);
});

test("the switch goes round, and skips the places where a view has none", () => {
  assert.equal(nextNamesMode("off", true), "places");
  assert.equal(nextNamesMode("places", true), "all");
  assert.equal(nextNamesMode("all", true), "off");
  assert.equal(nextNamesMode("off", false), "all");
});

test("off writes nothing, places only places, all both", () => {
  assert.deepEqual([writesPlaces("off"), writesObjects("off")], [false, false]);
  assert.deepEqual([writesPlaces("places"), writesObjects("places")], [true, false]);
  assert.deepEqual([writesPlaces("all"), writesObjects("all")], [true, true]);
});
