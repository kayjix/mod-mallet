// Tests of which spots a group of Map collisions' worklist lists: a
// passage's group is a checklist that keeps its decided spots below the
// open ones, while other groups leave them out when "Hide decided spots"
// is on. Made up: five spots of one passage, A to E, in the group's order.

import assert from "node:assert/strict";
import { test } from "node:test";
import { isListed, type Listing, rowsOf } from "../src/work-rows.ts";

interface Spot {
  key: string;
  decided: boolean;
  pinned?: boolean;
}

const spots = (decided: string[]): Spot[] =>
  ["A", "B", "C", "D", "E"].map((key) => ({ key, decided: decided.includes(key) }));

const listing = (hideDecided: boolean, matches = (_: Spot) => true): Listing<Spot> => ({
  hideDecided,
  matches,
  decided: (spot) => spot.decided,
});

const keys = (rows: Spot[]) => rows.map((spot) => spot.key).join("");

test("a passage keeps every spot, the decided ones below the open ones", () => {
  // Deciding B and D with "Hide decided spots" on used to leave A, C, E.
  assert.equal(keys(rowsOf(spots(["B", "D"]), true, listing(true))), "ACEBD");
  assert.equal(keys(rowsOf(spots(["B", "D"]), true, listing(false))), "ACEBD");
});

test("deciding one spot of a passage moves it down and leaves the rest in order", () => {
  const before = rowsOf(spots(["B"]), true, listing(true));
  const after = rowsOf(spots(["B", "C"]), true, listing(true));
  assert.equal(keys(before), "ACDEB");
  assert.equal(keys(after), "ADEBC");
  assert.equal(after.length, before.length);
});

test("a passage decided in full is still listed, in its own order", () => {
  assert.equal(keys(rowsOf(spots(["A", "B", "C", "D", "E"]), true, listing(true))), "ABCDE");
});

test("other groups leave the decided spots out while the filter is on", () => {
  assert.equal(keys(rowsOf(spots(["B", "D"]), false, listing(true))), "ACE");
  assert.equal(keys(rowsOf(spots(["B", "D"]), false, listing(false))), "ABCDE");
});

test("the search and the pinned filter still narrow a passage", () => {
  const pinned = spots(["A"]).map((spot) => ({ ...spot, pinned: spot.key !== "C" }));
  const onlyPinned = listing(true, (spot) => spot.pinned === true);
  assert.equal(keys(rowsOf(pinned, true, onlyPinned)), "BDEA");
  assert.equal(isListed(pinned[2] as Spot, true, onlyPinned), false);
  assert.equal(isListed(pinned[0] as Spot, true, onlyPinned), true);
  assert.equal(isListed(pinned[0] as Spot, false, onlyPinned), false);
});
