// Tests of keeping an installed patch working (ADR 0116), with a made-up
// setup: the patch "Roads" with its plugins of moves and paths, some
// plugins after it, and DynDOLOD's generated plugin at the end.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { BookPatch } from "../src/generated/patch-book";
import type { RenderedReport } from "../src/generated/rendered-report";
import {
  loadedAfter,
  loadLastAction,
  patchPlugins,
  staleness,
  writtenAgainst,
} from "../src/patch-housekeeping.ts";

const MOVES = "Roads - Mod Mallet Moves.esp";
const PATHS = "Roads - Mod Mallet Paths.esp";

function report(order: string[], versions: Record<string, string> = {}): RenderedReport {
  return {
    loadOrder: order.map((name) => ({
      name,
      masters: [],
      origin: "mod",
      generatedBy: name === "DynDOLOD.esp" ? "DynDOLOD" : null,
    })),
    mods: Object.entries(versions).map(([name, version]) => ({
      mod: { id: name, name, source: "vortex" },
      enabled: true,
      version,
    })),
    installedPatch: null,
  } as unknown as RenderedReport;
}

const roads: BookPatch = { id: "roads", name: "Roads", decisions: {}, unticked: [] };

test("a patch's plugins are found by its name, and what loads after them", () => {
  const setup = report([
    "Skyrim.esm",
    MOVES,
    "Lux Via.esp",
    "Other - Mod Mallet Paths.esp",
    PATHS,
    "Citizens.esp",
    "DynDOLOD.esp",
  ]);
  assert.deepEqual(
    patchPlugins(setup, roads).map((plugin) => plugin.name),
    [MOVES, PATHS],
  );
  // Another patch's plugins and generated ones may load later.
  assert.deepEqual(loadedAfter(setup, roads), ["Lux Via.esp", "Citizens.esp"]);
  assert.deepEqual(loadLastAction(setup, roads), {
    type: "load-last",
    plugins: [MOVES, PATHS],
    except: ["DynDOLOD.esp"],
  });
});

test("a patch already last, or not installed, needs no request", () => {
  const last = report(["Skyrim.esm", "Lux Via.esp", MOVES, PATHS, "DynDOLOD.esp"]);
  assert.deepEqual(loadedAfter(last, roads), []);
  assert.equal(loadLastAction(last, roads), null);
  assert.equal(loadLastAction(report(["Skyrim.esm", "Lux Via.esp"]), roads), null);
});

test("what a patch was written against leaves out Mod Mallet's own plugins and absent mods", () => {
  const setup = report(["Skyrim.esm", "Lux Via.esp", PATHS], { "Lux Via": "2.1" });
  const written = writtenAgainst(setup, ["Lux Via", "Gone Mod"], true, 1_800_000_000_123);
  assert.deepEqual(written, {
    at: 1_800_000_000,
    loadOrder: ["Skyrim.esm", "Lux Via.esp"],
    mods: [{ name: "Lux Via", version: "2.1" }],
    plugins: true,
  });
});

test("a patch with plugins is stale when plugins come, go or move", () => {
  const before = report(["Skyrim.esm", "A.esp", "B.esp", "C.esp", PATHS], { "Lux Via": "2.1" });
  const patch = { ...roads, written: writtenAgainst(before, ["Lux Via"], true, 0) };
  assert.equal(staleness(before, patch), null);
  // Its own plugins moving to the end changes nothing.
  assert.equal(
    staleness(
      report(["Skyrim.esm", PATHS, "A.esp", "B.esp", "C.esp"], { "Lux Via": "2.1" }),
      patch,
    ),
    null,
  );
  const after = report(["Skyrim.esm", "C.esp", "A.esp", "B.esp", "New.esp", PATHS], {
    "Lux Via": "2.1",
  });
  assert.deepEqual(staleness(after, patch), {
    added: ["New.esp"],
    removed: [],
    moved: ["C.esp"],
    mods: [],
  });
  const fewer = report(["Skyrim.esm", "A.esp", "C.esp", PATHS], { "Lux Via": "2.1" });
  assert.deepEqual(staleness(fewer, patch)?.removed, ["B.esp"]);
});

test("a patch is stale when a mod it is about was updated or removed", () => {
  const before = report(["Skyrim.esm", "A.esp"], { "Lux Via": "2.1" });
  // Without plugins of its own, the load order does not matter.
  const patch = { ...roads, written: writtenAgainst(before, ["Lux Via"], false, 0) };
  assert.equal(
    staleness(report(["A.esp", "Skyrim.esm", "B.esp"], { "Lux Via": "2.1" }), patch),
    null,
  );
  assert.deepEqual(staleness(report(["Skyrim.esm", "A.esp"], { "Lux Via": "2.2" }), patch)?.mods, [
    { name: "Lux Via", was: "2.1", now: "2.2" },
  ]);
  assert.deepEqual(staleness(report(["Skyrim.esm", "A.esp"]), patch)?.mods, [
    { name: "Lux Via", was: "2.1", now: null },
  ]);
});

test("a patch never written here is not called stale", () => {
  assert.equal(staleness(report(["Skyrim.esm"]), roads), null);
});
