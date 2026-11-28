// Tests of the names a patch is known by outside Mod Mallet (ADR 0070):
// renaming keeps names unique as archives, and a renamed patch that is
// installed stays linked to its mod. Made up: two patches, "Roads" installed
// in Vortex.

import assert from "node:assert/strict";
import { test } from "node:test";
import { freeName, withPatch } from "../src/book.ts";
import type { PatchBook } from "../src/generated/patch-book";
import type { RenderedReport } from "../src/generated/rendered-report";
import { installedName, stateOf, withRenamed } from "../src/patch-names.ts";

function book(): PatchBook {
  return {
    patches: [
      { id: "roads", name: "Roads", decisions: {}, unticked: [] },
      { id: "town", name: "Town", decisions: {}, unticked: [] },
    ],
    active: "roads",
    pins: [],
  } as PatchBook;
}

/** A report in which `installed` are mods in Vortex, switched on. */
function report(...installed: string[]): RenderedReport {
  return {
    mods: installed.map((name) => ({
      mod: { id: `${name}.zip`, name, source: "vortex" },
      enabled: true,
    })),
    installedPatch: null,
  } as unknown as RenderedReport;
}

const patch = (of: PatchBook, id: string) => of.patches.find((each) => each.id === id);

test("a rename to another patch's name gets a number", () => {
  const renamed = withRenamed(book(), report(), "town", "roads");
  assert.equal(patch(renamed, "town")?.name, "roads (2)");
});

test("names that would give the same archive count as the same", () => {
  // The archive keeps letters, digits and a few signs: "Roads!" is "Roads".
  const renamed = withRenamed(book(), report(), "town", "Roads!");
  assert.equal(patch(renamed, "town")?.name, "Roads! (2)");
});

test("a long name keeps its number within the archive's 48 characters", () => {
  const long = "A".repeat(60);
  const named = withPatch(book(), "roads", (each) => ({ ...each, name: long }));
  const name = freeName(named, long, "town");
  assert.equal(name.length, 48);
  assert.ok(name.endsWith(" (2)"));
});

test("a renamed patch in the game keeps its mod and is written over it", () => {
  const installed = report("Roads");
  const renamed = withRenamed(book(), installed, "roads", "Roads and Bridges");
  const roads = patch(renamed, "roads");
  assert.ok(roads);
  assert.equal(roads.name, "Roads and Bridges");
  assert.equal(roads.installedAs, "Roads");
  assert.equal(installedName(installed, roads), "Roads");
  assert.equal(stateOf(installed, roads), "in-game");
  // Its old name stays taken while it is installed under it.
  assert.equal(freeName(renamed, "Roads", "town"), "Roads (2)");
});

test("a renamed patch whose mod is gone takes its new name", () => {
  const renamed = withRenamed(book(), report("Roads"), "roads", "Bridges");
  const roads = patch(renamed, "roads");
  assert.ok(roads);
  assert.equal(installedName(report(), roads), "Bridges");
  assert.equal(stateOf(report(), roads), "not-installed");
});

test("a patch not installed is renamed without a name to keep, and back again", () => {
  assert.equal(
    patch(withRenamed(book(), report(), "roads", "Paths"), "roads")?.installedAs,
    undefined,
  );
  const away = withRenamed(book(), report("Roads"), "roads", "Paths");
  const back = withRenamed(away, report("Roads"), "roads", "Roads");
  assert.equal(patch(back, "roads")?.name, "Roads");
  assert.equal(patch(back, "roads")?.installedAs, undefined);
});
