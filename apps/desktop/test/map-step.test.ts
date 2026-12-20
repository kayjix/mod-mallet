// Tests of the names and order of the world map step, with made-up data.
// Run by `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { compareInside, type InsideRow, readableCell } from "../src/map-step.ts";
import { pluginName } from "../src/plugin-names.ts";

test("an interior's name is read in words", () => {
  assert.equal(readableCell("SightlessPit03"), "Sightless Pit 03");
  assert.equal(readableCell("SolitudeBluePalace"), "Solitude Blue Palace");
  assert.equal(readableCell("Dark_Brotherhood_Sanctuary"), "Dark Brotherhood Sanctuary");
  assert.equal(readableCell("RiftenRatway01"), "Riften Ratway 01");
  assert.equal(readableCell("DLC2HelgenCaveXYZ"), "DLC 2 Helgen Cave XYZ");
});

test("an odd name stays as it is", () => {
  assert.equal(readableCell("_"), "_");
  assert.equal(readableCell(""), "");
  assert.equal(readableCell("Tamriel"), "Tamriel");
});

test("a plugin's name loses its ending", () => {
  assert.equal(pluginName("LegacyoftheDragonborn.esm"), "LegacyoftheDragonborn");
  assert.equal(pluginName("a.esp.bak"), "a.esp.bak");
});

test("open places come first, the worst kind first, then by name", () => {
  const row = (place: string, kind: InsideRow["kind"], decided = false): InsideRow => ({
    key: place,
    kind,
    decided,
    place,
  });
  const rows = [
    row("B", "touch"),
    row("A", "touch", true),
    row("C", "duplicate"),
    row("A", "touch"),
    row("D", "door"),
  ];
  assert.deepEqual(
    rows.sort(compareInside).map((one) => `${one.place}${one.decided ? "*" : ""}`),
    ["C", "D", "A", "B", "A*"],
  );
});
