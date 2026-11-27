// Tests the decisions about paths between mods (ADR 0093): "Repair" and
// "Leave" kept as `pathfix:` choices, read back alike by every page, and
// read as the repairs the patch's plugin of paths carries.
//
// Made up: Old Town's mesh in Tamriel 6,1 undoes Patch Hub's.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { PathFixChoice } from "../src/generated/loaded-patch";
import type { RenderedReport } from "../src/generated/rendered-report";
import {
  LEAVE,
  openPathConflicts,
  pathDecisionOf,
  pathFixesOf,
  pathFixKey,
  readPathDecision,
  withPathDecision,
} from "../src/paths-between.ts";

const repair: PathFixChoice = {
  navmesh: "skyrim.esm:00a1b3",
  location: { type: "exterior", world: "Tamriel", x: 6, y: 1 },
  loser: "Patch Hub.esp",
};

const report = {
  pathConflicts: [
    {
      navmesh: "skyrim.esm:00a1b3",
      place: "Tamriel 6,1",
      location: repair.location,
      winner: "Old Town.esp",
      losers: ["Patch Hub.esp"],
      doorsCutOff: 1,
      finding: "navmeshes.door-cut-off:a",
    },
    {
      navmesh: "skyrim.esm:00a1b4",
      place: "OldTownInn",
      location: { type: "interior", cell: "OldTownInn" },
      winner: "Old Town.esp",
      losers: ["Patch Hub.esp"],
      doorsCutOff: 0,
      finding: "navmeshes.changes-undone:b",
    },
  ],
} as unknown as RenderedReport;

test("a repair and leaving it are kept and read back", () => {
  let choices = withPathDecision({}, "Skyrim.esm:00A1B3", { type: "repair", choice: repair });
  assert.deepEqual(Object.keys(choices), [pathFixKey("skyrim.esm:00a1b3")]);
  assert.deepEqual(pathDecisionOf(choices, "skyrim.esm:00a1b3"), {
    type: "repair",
    choice: repair,
  });
  assert.deepEqual(pathFixesOf(choices), [repair]);

  choices = withPathDecision(choices, "skyrim.esm:00a1b3", { type: "leave" });
  assert.equal(choices[pathFixKey("skyrim.esm:00a1b3")], LEAVE);
  assert.deepEqual(pathDecisionOf(choices, "skyrim.esm:00a1b3"), { type: "leave" });
  // Left as it is: nothing for the plugin of paths.
  assert.deepEqual(pathFixesOf(choices), []);

  choices = withPathDecision(choices, "skyrim.esm:00a1b3", null);
  assert.deepEqual(choices, {});
  assert.equal(pathDecisionOf(choices, "skyrim.esm:00a1b3"), undefined);
});

test("a value this window did not write is no decision", () => {
  assert.equal(readPathDecision("{broken"), null);
  assert.equal(readPathDecision('{"navmesh":1}'), null);
  assert.equal(readPathDecision(null), null);
});

test("what is open counts neither decided nor set-aside meshes", () => {
  const decided = withPathDecision({}, "skyrim.esm:00a1b3", { type: "leave" });
  assert.equal(openPathConflicts(report, {}, new Set()).length, 2);
  assert.equal(openPathConflicts(report, decided, new Set()).length, 1);
  assert.equal(openPathConflicts(report, {}, new Set(["navmeshes.changes-undone:b"])).length, 1);
});
