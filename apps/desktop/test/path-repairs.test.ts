// Tests of Repair all safe: which offers are ticked in advance, how kept
// offers become patch choices, and the one call Step by step's automatic
// mode makes. Made up: two broken places, one safe repair and one that
// shares its paths with it.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { Api } from "../src/api.ts";
import type { PathConflict, RenderedReport } from "../src/generated/rendered-report.ts";
import type { PathRepairOffer, SafePathRepairs } from "../src/generated/safe-path-repairs.ts";
import type { PathProof } from "../src/generated/written-patch.ts";
import {
  isProven,
  openOffers,
  repairAllSafe,
  tickedInAdvance,
  withOffers,
} from "../src/path-repairs.ts";
import { pathDecisionOf } from "../src/paths-between.ts";

const location = { type: "interior" as const, cell: "InnCell" };

function offer(navmesh: string, safety: PathRepairOffer["safety"]): PathRepairOffer {
  return {
    kind: "graft",
    places: [{ navmesh, place: "InnCell", location }],
    safety,
    restores: [],
    stillLost: [],
    writes: [navmesh],
    decision: {
      key: `pathfix:${navmesh.toLowerCase()}`,
      value: JSON.stringify({ navmesh, location, loser: "Inn.esp" }),
    },
  };
}

const safe = offer("skyrim.esm:00A1B3", { type: "safe" });
const shares = offer("skyrim.esm:00A1B4", { type: "shares-mesh", with: "skyrim.esm:00A1B3" });
const look = offer("skyrim.esm:00A1B5", { type: "look-first" });

test("only safe offers are ticked in advance", () => {
  assert.equal(tickedInAdvance(safe), true);
  assert.equal(tickedInAdvance(shares), false);
  assert.equal(tickedInAdvance(look), false);
});

test("kept offers become the choices the page of paths reads", () => {
  const choices = withOffers({ other: "x" }, [safe]);
  assert.equal(choices.other, "x");
  const decision = pathDecisionOf(choices, "skyrim.esm:00A1B3");
  assert.deepEqual(decision, {
    type: "repair",
    choice: { navmesh: "skyrim.esm:00A1B3", location, loser: "Inn.esp" },
  });
  // A place decided already is not offered again, whatever was decided.
  assert.deepEqual(openOffers([safe, shares], { "pathfix:skyrim.esm:00a1b4": "leave" }), [safe]);
});

function conflict(navmesh: string): PathConflict {
  return {
    navmesh,
    place: "InnCell",
    location,
    winner: "Town.esp",
    losers: ["Inn.esp"],
    doorsCutOff: 0,
    finding: "f",
    findings: ["f"],
    state: { type: "broken", loser: "Inn.esp", lost: [] },
    repairable: true,
  };
}

test("repair all safe keeps every safe offer of an undecided place", async () => {
  const asked: PathConflict[][] = [];
  const found: SafePathRepairs = { checks: [], offers: [safe, shares, look] };
  const api = {
    safePathRepairs: async (conflicts: PathConflict[]) => {
      asked.push(conflicts);
      return found;
    },
  } as unknown as Api;
  const report = {
    pathConflicts: [conflict("skyrim.esm:00A1B3"), conflict("skyrim.esm:00A1B4")],
  } as unknown as RenderedReport;
  const { choices, kept } = await repairAllSafe(api, report, {});
  assert.deepEqual(kept, [safe]);
  assert.equal(pathDecisionOf(choices, "skyrim.esm:00A1B3")?.type, "repair");
  assert.equal(pathDecisionOf(choices, "skyrim.esm:00A1B4"), undefined);
  // Both broken places were checked, once.
  assert.equal(asked.length, 1);
  assert.equal(asked[0]?.length, 2);
  // Decided already: nothing more to keep.
  const again = await repairAllSafe(api, report, choices);
  assert.deepEqual(again.kept, []);
});

test("a read-back proves a repair only when written as planned and nothing is lost", () => {
  const lostPlace = {
    how: "door-unused" as const,
    destination: {
      object: { plugin: "Inn.esp", localId: 0x800 },
      kind: "door" as const,
      position: [0, 0, 0] as [number, number, number],
    },
  };
  const proof: PathProof = {
    navmesh: "skyrim.esm:00A1B3",
    location,
    loser: "Inn.esp",
    written: true,
    asPlanned: true,
    restored: [lostPlace],
    stillLost: [],
    newlyLost: 0,
  };
  assert.equal(isProven(proof), true);
  assert.equal(isProven({ ...proof, asPlanned: false }), false);
  assert.equal(isProven({ ...proof, newlyLost: 1 }), false);
  assert.equal(isProven({ ...proof, restored: [] }), false);
  assert.equal(isProven({ ...proof, written: false }), false);
  // The places not compared: nothing is proven, whatever the lists say.
  assert.equal(isProven({ ...proof, reachChecked: false }), false);
  assert.equal(isProven({ ...proof, reachChecked: true }), true);
});

test("paths to build are ticked in advance only where the generator rated them good", async () => {
  // Offered as safe only for tier good (navmesh-automation.ts); any other build is looked at first.
  const good: PathRepairOffer = {
    ...offer("skyrim.esm:00A1B6", { type: "safe" }),
    kind: "build",
    decision: { key: "pathbuild:walls.esp|inncell", value: "{}" },
  };
  const okay: PathRepairOffer = { ...good, safety: { type: "look-first" } };
  assert.equal(tickedInAdvance(good), true);
  assert.equal(tickedInAdvance(okay), false);
  const api = {
    safePathRepairs: async () => ({ checks: [], offers: [safe, okay, good] }),
  } as unknown as Api;
  const report = {
    pathConflicts: [conflict("skyrim.esm:00A1B3")],
  } as unknown as RenderedReport;
  const { choices, kept } = await repairAllSafe(api, report, {});
  assert.deepEqual(kept, [safe, good]);
  assert.equal(choices["pathbuild:walls.esp|inncell"], "{}");
});
