// Tests of what the read-back of a written patch is said to prove, for
// every kind of repair and not only those between mods.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { PathProof, RepairProof } from "../src/generated/written-patch";
import { proofSummary, repairProven } from "../src/repair-proofs.ts";

const between = (navmesh: string, over: Partial<PathProof> = {}): PathProof =>
  ({
    asPlanned: true,
    location: { type: "interior", cell: "X" },
    loser: "Loser.esp",
    navmesh,
    newlyLost: 0,
    restored: [{}],
    stillLost: [],
    written: true,
    ...over,
  }) as unknown as PathProof;

const repair = (kind: RepairProof["kind"], key: string, over: Partial<RepairProof> = {}) => ({
  asPlanned: true,
  key,
  kind,
  lost: [],
  meshes: 2,
  reachChecked: true,
  written: 2,
  ...over,
});

test("a repair is proven when all its meshes are there as planned", () => {
  assert.equal(repairProven(repair("edit", "e")), true);
  assert.equal(repairProven(repair("edit", "e", { written: 1 })), false);
  assert.equal(repairProven(repair("edit", "e", { asPlanned: false })), false);
  // One that writes nothing proves nothing.
  assert.equal(repairProven(repair("edit", "e", { meshes: 0, written: 0 })), false);
});

test("the summary counts every kind, not only the repairs between mods", () => {
  const summary = proofSummary({
    pathProofs: [between("a"), between("b", { asPlanned: false })],
    repairProofs: [
      repair("over-hidden", "tamriel|1,2"),
      repair("carried", "tamriel|3,4", { written: 0 }),
      repair("build", "x"),
    ],
  });
  assert.equal(summary.total, 5);
  assert.equal(summary.proven, 3);
  assert.deepEqual(
    summary.byKind.map((each) => [each.kind, each.total, each.proven]),
    [
      ["between", 2, 1],
      ["over-hidden", 1, 1],
      ["carried", 1, 0],
      ["build", 1, 1],
    ],
  );
});

test("within a kind the repairs that are not proven come first", () => {
  const summary = proofSummary({
    pathProofs: [between("a"), between("b", { asPlanned: false })],
  });
  assert.deepEqual(
    summary.rows.map((row) => [row.key, row.proven]),
    [
      ["b", false],
      ["a", true],
    ],
  );
});

test("a patch from before the other proofs existed still counts", () => {
  const summary = proofSummary({ pathProofs: [between("a")] });
  assert.equal(summary.total, 1);
  assert.equal(summary.proven, 1);
  assert.deepEqual(proofSummary({ pathProofs: [] }).byKind, []);
});

test("the places a repair loses are kept by name", () => {
  const summary = proofSummary({
    pathProofs: [],
    repairProofs: [repair("over-hidden", "k", { lost: ["Bridge door", "Stall"] })],
  });
  assert.deepEqual(summary.rows[0]?.lost, ["Bridge door", "Stall"]);
  assert.equal(summary.rows[0]?.lostCount, 2);
});

test("a repair between mods whose places were not compared says so and is not proven", () => {
  const summary = proofSummary({
    pathProofs: [between("a"), between("b", { reachChecked: false })],
    repairProofs: [],
  });
  assert.equal(summary.proven, 1);
  assert.deepEqual(
    summary.rows.map((row) => [row.key, row.proven, row.reachChecked]),
    [
      ["b", false, false],
      ["a", true, true],
    ],
  );
});
