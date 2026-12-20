// Tests Mal's ladder: the rungs of a place from the gentlest, the next
// rung that was not turned down, "no more ideas" at the end, and a choice
// that makes only the step of the rung.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  buriedCut,
  choiceOfRung,
  hasAnotherRung,
  nextRung,
  rungId,
  rungsOf,
  rungsWithAround,
} from "../src/mal-ladder.ts";
import { check, stables } from "./support/world-fixtures.ts";

const graft = (loser: string) => ({
  type: "graft" as const,
  navmesh: "Skyrim.esm:0A1B3",
  loser,
});

test("the gentlest rung comes first: dissolving before grafting", () => {
  const rungs = rungsOf(check(stables, [graft("A.esp"), { type: "dissolve" }]));
  assert.deepEqual(
    rungs.map((rung) => rung.finding),
    ["buried", "displaced"],
  );
});

test("each mod's version is a rung of its own, named the same on every machine", () => {
  const rungs = rungsOf(check(stables, [graft("A.esp"), graft("B.esp")]));
  assert.deepEqual(
    rungs.map((rung) => rung.id),
    ["graft:skyrim.esm:0a1b3:a.esp", "graft:skyrim.esm:0a1b3:b.esp"],
  );
  assert.equal(rungId({ type: "dissolve" }), "dissolve");
});

test("again goes to the next rung and never to one turned down", () => {
  const rungs = rungsOf(check(stables, [{ type: "dissolve" }, graft("A.esp"), graft("B.esp")]));
  assert.equal(nextRung(rungs, [])?.id, "dissolve");
  assert.equal(nextRung(rungs, ["dissolve"])?.finding, "displaced");
  assert.equal(nextRung(rungs, ["dissolve", rungs[1]?.id ?? ""])?.id, rungs[2]?.id);
});

test("when every rung was turned down Mal has no more ideas", () => {
  const rungs = rungsOf(check(stables, [{ type: "dissolve" }]));
  assert.equal(nextRung(rungs, ["dissolve"]), null);
  assert.equal(nextRung([], []), null);
});

test("a place with nothing offered has no rungs", () => {
  assert.deepEqual(rungsOf(check(stables, [])), []);
  assert.deepEqual(rungsOf(null), []);
});

test("the choice of a rung carries only its step and the fingerprint of the place", () => {
  const offered = check(stables, [{ type: "dissolve" }, graft("A.esp")]);
  const rung = rungsOf(offered)[1];
  assert.ok(rung);
  const choice = choiceOfRung(offered, rung);
  assert.deepEqual(choice.steps, [graft("A.esp")]);
  assert.equal(choice.fingerprint, "f1");
});

test("Another way is offered only where a next rung is left", () => {
  const one = rungsOf(check(stables, [{ type: "dissolve" }]));
  assert.equal(hasAnotherRung(one, [], one[0] ?? null), false);
  const two = rungsOf(check(stables, [{ type: "dissolve" }, graft("A.esp")]));
  assert.equal(hasAnotherRung(two, [], two[0] ?? null), true);
  assert.equal(hasAnotherRung(two, ["dissolve"], two[1] ?? null), false);
  assert.equal(hasAnotherRung(two, [], null), false);
});

test("closing slits over roads is a rung between dissolving and grafting", () => {
  const rungs = rungsOf(
    check(stables, [graft("A.esp"), { type: "slits", closed: 2 }, { type: "dissolve" }]),
  );
  assert.deepEqual(
    rungs.map((rung) => rung.finding),
    ["buried", "slits", "displaced"],
  );
  assert.deepEqual(
    rungs.map((rung) => rung.id),
    ["dissolve", "slits", "graft:skyrim.esm:0a1b3:a.esp"],
  );
  assert.equal(rungId({ type: "slits", closed: 5 }), "slits");
});

const buriedAt = (location: typeof stables, dissolved: number) => {
  const found = check(location, [{ type: "dissolve" }]);
  found.buried = [
    {
      navmesh: "skyrim.esm:0f0974",
      triangles: 120,
      buried: dissolved,
      carried: 0,
      protected: 0,
      needed: 0,
      dissolved,
      cut: [],
    },
  ];
  return found;
};
const beside = { ...stables, x: 41 } as typeof stables;

test("what lies buried in the cells beside a place is cut out with the place's own", () => {
  const here = buriedAt(stables, 2);
  const rungs = rungsWithAround(rungsOf(here), [buriedAt(beside, 113)]);
  assert.equal(rungs.length, 1);
  assert.equal(rungs[0]?.elsewhere, undefined);
  assert.equal(rungs[0]?.around?.length, 1);
  assert.equal(buriedCut(here, rungs[0] ?? null), 115);
});

test("a place with nothing buried itself still offers the cut of the cells beside it, first", () => {
  const here = check(stables, [graft("A.esp")]);
  const rungs = rungsWithAround(rungsOf(here), [buriedAt(beside, 6)]);
  assert.deepEqual(
    rungs.map((rung) => [rung.finding, rung.elsewhere === true]),
    [
      ["buried", true],
      ["displaced", false],
    ],
  );
  assert.equal(buriedCut(here, rungs[0] ?? null), 6);
});

test("cells beside a place with nothing to cut change nothing", () => {
  const rungs = rungsOf(check(stables, [graft("A.esp")]));
  assert.deepEqual(rungsWithAround(rungs, [check(beside, [])]), rungs);
});

test("laying paths anew comes first, goes with the cut, and another way falls back to the cut alone", () => {
  const relay = {
    type: "relay" as const,
    within: [0, 0, 512, 512] as [number, number, number, number],
  };
  const offered = check(stables, [{ type: "dissolve" }, relay]);
  const rungs = rungsOf(offered);
  assert.deepEqual(
    rungs.map((rung) => rung.finding),
    ["relay", "buried"],
  );
  const first = rungs[0];
  assert.ok(first);
  assert.equal(first.id, "relay");
  assert.deepEqual(choiceOfRung(offered, first).steps, [{ type: "dissolve" }, relay]);
  // Turned down, Mal offers the cut alone.
  assert.equal(nextRung(rungs, ["relay"])?.finding, "buried");
  assert.deepEqual(choiceOfRung(offered, rungs[1] ?? first).steps, [{ type: "dissolve" }]);
});

test("paths laid anew with nothing to cut are a rung of their own", () => {
  // The only paths lie not far under ground people walk on: nothing is cut, new ones are laid.
  const relay = {
    type: "relay" as const,
    within: [0, 0, 512, 512] as [number, number, number, number],
  };
  const offered = check(stables, [relay]);
  const rungs = rungsOf(offered);
  assert.equal(rungs.length, 1);
  const only = rungs[0];
  assert.ok(only);
  assert.equal(only.finding, "relay");
  assert.equal(only.extra, undefined);
  assert.deepEqual(choiceOfRung(offered, only).steps, [relay]);
  // Turned down, nothing else is offered here.
  assert.equal(nextRung(rungs, ["relay"]), null);
});

test("a rung of cells beside the place stands after the paths laid anew, as the order has it", () => {
  const here = check(stables, [{ type: "relay", within: [0, 0, 100, 100] }, graft("A.esp")]);
  const rungs = rungsWithAround(rungsOf(here), [buriedAt(beside, 6)]);
  assert.deepEqual(
    rungs.map((rung) => rung.finding),
    ["relay", "buried", "displaced"],
  );
});
