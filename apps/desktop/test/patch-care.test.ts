// Tests of what is said about an installed patch (ADR 0116): one sentence
// without a plugin name, the names kept for the (i) beside it.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { BookPatch } from "../src/generated/patch-book";
import type { RenderedReport } from "../src/generated/rendered-report";
import { careOf } from "../src/patch-care-of.ts";
import { patchCareTexts } from "../src/patch-care-words.ts";
import { writtenAgainst } from "../src/patch-housekeeping.ts";

const PATHS = "Roads - Mod Mallet Paths.esp";
const WATER = "Water for ENB - Patch - Wyrmstooth.esp";

function report(order: string[]): RenderedReport {
  return {
    loadOrder: order.map((name) => ({ name, masters: [], origin: "mod", generatedBy: null })),
    mods: [],
    installedPatch: { patches: [{ patch: { name: "Roads", parts: [] } }] },
  } as unknown as RenderedReport;
}

const roads: BookPatch = { id: "roads", name: "Roads", decisions: {}, unticked: [] };

test("plugins loading after the patch are one sentence, their names behind the (i)", () => {
  const setup = report(["Skyrim.esm", PATHS, WATER, "Lux.esp"]);
  for (const lang of ["en", "de"] as const) {
    const c = patchCareTexts[lang];
    const care = careOf(setup, roads, c);
    assert.ok(care.last !== null);
    assert.equal(care.notLast, c.notLast(2));
    assert.ok(!care.notLast?.includes(".esp"));
    assert.ok(care.notLastDetails?.includes(WATER));
  }
  assert.match(patchCareTexts.en.notLast(1), /^1 other mod loads after your patch/);
});

test("a changed setup is one sentence, what changed behind the (i)", () => {
  const before = report(["Skyrim.esm", "A.esp", PATHS]);
  const patch = { ...roads, written: writtenAgainst(before, [], true, 0) };
  const c = patchCareTexts.en;
  const care = careOf(report(["Skyrim.esm", "A.esp", "New.esp", PATHS]), patch, c);
  assert.equal(care.stale, c.stale);
  assert.equal(care.staleDetails, "1 plugin added.");
  assert.equal(careOf(before, patch, c).stale, null);
});

test("nothing is said about a patch that is off", () => {
  const care = careOf(
    report(["Skyrim.esm", PATHS, WATER]),
    { ...roads, off: true },
    patchCareTexts.de,
  );
  assert.deepEqual([care.stale, care.notLast, care.last], [null, null, null]);
});
