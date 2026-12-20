// Tests the decisions about paths between mods (ADR 0093): "Repair" and
// "Leave" kept as `pathfix:` choices, read back alike by every page, and
// read as the repairs the patch's plugin of paths carries.
//
// Made up: Old Town's mesh in Tamriel 6,1 undoes Patch Hub's; the scan
// found a door lost there, and nothing lost in the inn (ADR 0097).

import assert from "node:assert/strict";
import { test } from "node:test";
import type { PathFixChoice } from "../src/generated/loaded-patch";
import type { RenderedReport } from "../src/generated/rendered-report";
import {
  findingsOf,
  isBroken,
  isSetAside,
  LEAVE,
  lostCounts,
  lostOf,
  openPathConflicts,
  pathDecisionOf,
  pathFindingState,
  pathFixesOf,
  pathFixKey,
  readablePlace,
  readPathDecision,
  spellOut,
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
      finding: "navmeshes.paths-broken:a",
      state: {
        type: "broken",
        loser: "Patch Hub.esp",
        lost: [
          {
            how: "door-unused",
            destination: {
              object: { plugin: "Patch Hub.esp", localId: 0x812 },
              kind: "door",
              name: "Smithy Door",
              position: [26_900, 6_200, 0],
            },
          },
          {
            how: "gone",
            destination: {
              object: { plugin: "Patch Hub.esp", localId: 0x813 },
              kind: "furniture",
              name: "CommonChair01",
              position: [27_000, 6_300, 0],
            },
          },
        ],
      },
      repairable: true,
    },
    {
      navmesh: "skyrim.esm:00a1b4",
      place: "OldTownInn",
      location: { type: "interior", cell: "OldTownInn" },
      winner: "Old Town.esp",
      losers: ["Patch Hub.esp"],
      doorsCutOff: 0,
      finding: "navmeshes.changes-undone:b",
      state: { type: "works" },
    },
    {
      navmesh: "skyrim.esm:00a1b5",
      place: "Tamriel 7,1",
      location: { type: "exterior", world: "Tamriel", x: 7, y: 1 },
      winner: "Old Town.esp",
      losers: ["Patch Hub.esp"],
      doorsCutOff: 1,
      finding: "navmeshes.door-cut-off:c",
    },
  ],
  map: {
    worlds: [
      {
        name: "Tamriel",
        children: ["OldTownWorld"],
        markers: [
          { name: "Old Town", kind: "town", position: [27_500, 6_000, 0], origin: "added" },
          { name: "Far Away", kind: "camp", position: [90_000, 90_000, 0], origin: "game" },
        ],
      },
    ],
  },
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
  assert.equal(
    readPathDecision(JSON.stringify({ navmesh: "a", loser: "b", location: null })),
    null,
  );
  assert.equal(readPathDecision(null), null);
});

test("only broken meshes are open, neither decided nor set aside", () => {
  const decided = withPathDecision({}, "skyrim.esm:00a1b3", { type: "leave" });
  // The inn still works; the third was not checked but cuts a door off.
  assert.deepEqual(
    openPathConflicts(report, {}, new Set()).map((conflict) => conflict.navmesh),
    ["skyrim.esm:00a1b3", "skyrim.esm:00a1b5"],
  );
  assert.equal(openPathConflicts(report, decided, new Set()).length, 1);
  assert.equal(openPathConflicts(report, {}, new Set(["navmeshes.door-cut-off:c"])).length, 1);
});

test("what is lost is counted by sort, and only for broken meshes", () => {
  const [smithy, inn, unread] = report.pathConflicts ?? [];
  assert.ok(smithy && inn && unread);
  assert.equal(isBroken(smithy), true);
  assert.equal(isBroken(inn), false);
  assert.equal(isBroken(unread), true);
  assert.deepEqual(lostCounts(lostOf(smithy)), { doors: 1, furniture: 1, spots: 0 });
  assert.deepEqual(lostOf(inn), []);
});

test("places are named as players know them", () => {
  const [smithy, inn] = report.pathConflicts ?? [];
  assert.ok(smithy && inn);
  // Outside, the nearest place of the map, measured from what is lost.
  assert.deepEqual(readablePlace(report, smithy), {
    name: "Old Town",
    near: true,
    aside: "Tamriel 6,1",
  });
  // Inside, the internal name in words.
  assert.deepEqual(readablePlace(report, inn), {
    name: "Old Town Inn",
    near: false,
    aside: "OldTownInn",
  });
  assert.equal(spellOut("SolitudeBluePalace"), "Solitude Blue Palace");
  assert.equal(spellOut("RiftenRatway01"), "Riften Ratway 01");
  assert.equal(spellOut("WindhelmPalaceoftheKings"), "Windhelm Palace of the Kings");
  assert.equal(spellOut("SolitudeBardsCollege"), "Solitude Bards College");
  assert.equal(spellOut("DLC2SolstheimWorld"), "Solstheim World");
  assert.equal(spellOut(""), "");
});

test("a mesh belongs to every finding of a loser that loses there, and is set aside with all", () => {
  const ratway = {
    finding: "navmeshes.paths-broken:elgrim",
    findings: ["navmeshes.paths-broken:elgrim", "navmeshes.paths-broken:vigilant"],
  };
  assert.deepEqual(findingsOf(ratway), ratway.findings);
  // A report from before names only its own.
  assert.deepEqual(findingsOf({ finding: "a" }), ["a"]);
  assert.equal(isSetAside(ratway, new Set(["navmeshes.paths-broken:vigilant"])), false);
  assert.equal(isSetAside(ratway, new Set(ratway.findings)), true);
});

test("a finding about paths is decided once each of its broken places is", () => {
  const conflicts = report.pathConflicts;
  const finding = "navmeshes.paths-broken:a";
  assert.equal(pathFindingState(conflicts, {}, finding), "open");
  const left = withPathDecision({}, "skyrim.esm:00a1b3", { type: "leave" });
  assert.equal(pathFindingState(conflicts, left, finding), "accepted");
  const repaired = withPathDecision({}, "skyrim.esm:00a1b3", { type: "repair", choice: repair });
  assert.equal(pathFindingState(conflicts, repaired, finding), "waiting");
  // A note about paths that still work has no broken place.
  assert.equal(pathFindingState(conflicts, {}, "navmeshes.changes-undone:b"), null);
});
