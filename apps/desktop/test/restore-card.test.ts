// Tests of the rules of the restore panel on an object's card (E2,
// 3d-interaction book, "Rules of the restore panel"). Each test is named after
// its rule. The objects are made up: a bridge mod that swapped the model of
// the game's stone bridge.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { AreaObject } from "../src/generated/area-objects.ts";
import {
  choiceOfLevel,
  entryOf,
  gistOf,
  modOfPlugin,
  RESTORE_CHOICES,
  readableModel,
  touchedEntries,
  versionDecision,
} from "../src/restore-card.ts";
import { RESTORE_LEVELS } from "../src/wand-chain.ts";

const object = (plugin: string, localId: number, model: string, name?: string): AreaObject =>
  ({
    id: { plugin, localId },
    plugin,
    model,
    name,
    position: [10, 20, 30],
    rotation: [0, 0, 0],
    scale: 1,
  }) as unknown as AreaObject;

const swapped = object("Bridges.esp", 1, "meshes/bridges/woodbridge01.nif", "BridgesWoodBridge01");
const cabinet = object(
  "Towers.esp",
  2,
  "meshes/towers/TowerCabinet02.nif",
  "TowerCabinetEditorId02",
);

test("R1 the gist names what comes back and what goes, in words", () => {
  const gist = gistOf(swapped, "meshes/architecture/whiterun/bridge01.nif");
  assert.deepEqual(gist, {
    kind: "swapped",
    game: "bridge 01",
    mod: "woodbridge 01",
    modName: "Bridges",
  });
  // Nothing of it is an editor id, a path or an extension.
  assert.ok(!JSON.stringify(gist).includes("nif"));
  assert.ok(!JSON.stringify(gist).includes("/"));
});

test("R1 a moved object is told as moved, not as swapped", () => {
  const moved = object("Bridges.esp", 3, "meshes/architecture/Bridge01.nif");
  assert.equal(gistOf(moved, "Meshes\\Architecture\\bridge01.NIF")?.kind, "moved");
});

test("R1 the gist is null where the game's model has no name to give", () => {
  assert.equal(gistOf(swapped, ""), null);
});

test("R2 an entry shows the model's file name and its mod, never a bare editor id", () => {
  const entry = entryOf(cabinet);
  assert.equal(entry.name, "TowerCabinet02.nif");
  assert.equal(entry.mod, "Towers");
  assert.ok(!entry.name.includes("EditorId"));
});

test("R2 an object without a model falls back to its own name", () => {
  assert.equal(entryOf(object("Towers.esp", 4, "", "Marker01")).name, "Marker01");
});

test("R2 readable names drop folders, extension and camel case", () => {
  assert.equal(
    readableModel("meshes/a/b/TreeFloraHangingMoss02.nif"),
    "tree flora hanging moss 02",
  );
  assert.equal(readableModel("a\\b\\wr_wall_totem01.NIF"), "wr wall totem 01");
  assert.equal(readableModel(""), "");
  assert.equal(modOfPlugin("Lux Via.esp"), "Lux Via");
});

test("R3 the panel offers two choices, the default first", () => {
  assert.deepEqual([...RESTORE_CHOICES], [2, 1]);
  assert.equal(choiceOfLevel(2), 2);
  assert.equal(choiceOfLevel(1), 1);
  // A wider level the toolbar set presses neither.
  assert.equal(choiceOfLevel(3), null);
});

test("R4 the count is exactly the objects listed in the details, each once", () => {
  const touched = touchedEntries([swapped, cabinet], [cabinet, object("Towers.esp", 5, "x/y.nif")]);
  assert.equal(touched.back.length, 2);
  assert.equal(touched.hide.length, 1);
  assert.equal(touched.count, touched.back.length + touched.hide.length);
  // Highlight all lights the same objects the list holds.
  const lit = [...touched.back, ...touched.hide].map((entry) => entry.id.localId).sort();
  assert.deepEqual(lit, [1, 2, 5]);
});

test("R4 an entry carries where the object stands, so that clicking it can light it", () => {
  assert.deepEqual(entryOf(swapped).at, [10, 20, 30]);
  assert.deepEqual(entryOf(swapped).id, { plugin: "Bridges.esp", localId: 1 });
});

test("R5 the versions panel names who decided: you, the load order, or still open", () => {
  assert.equal(versionDecision(3, true, []), "user");
  assert.equal(versionDecision(3, false, [{ decided: true }]), "user");
  assert.equal(versionDecision(3, false, [{ decided: true }, { decided: false }]), "open");
  assert.equal(versionDecision(3, false, []), "load-order");
  assert.equal(versionDecision(1, false, []), "only");
});

test("R5 where no version is fully in the game, the panel says it cannot tell", () => {
  assert.equal(versionDecision(3, false, [], false), "unknown");
  assert.equal(versionDecision(1, true, [{ decided: false }], false), "unknown");
});

test("R3 the default choice is the wand's standing level, then the object alone", () => {
  assert.equal(RESTORE_CHOICES[0], RESTORE_LEVELS.standing);
  assert.equal(RESTORE_CHOICES[1], RESTORE_LEVELS.object);
});

test("R5 a remembered choice outranks an open duel for what the game shows now", () => {
  assert.equal(versionDecision(3, true, [{ decided: false }]), "user");
});
