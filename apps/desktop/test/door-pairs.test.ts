// Door pairs follow each other only as a suggestion (ADR 0067): deciding
// the stacked doors outside a gate leaves those on its other side as they
// are, the window finds them to suggest the matching door, and a choice
// that hides one plugin's doors still leads the ways on.

import assert from "node:assert/strict";
import { test } from "node:test";
import { acrossOf, mergeDoors, mergedBy } from "../src/decisions.ts";
import { keptBy, spotKey } from "../src/patch.ts";

const FIRST = "First Gate.esp";
const SECOND = "Second Gate.esp";
const DOORS = "doors.stacked:first+second";

const object = (plugin: string, localId: number) => ({ plugin, localId });
// Each mod's gate outside leads to its own gate in the city, and back.
const outFirst = object(FIRST, 0x100);
const outSecond = object(SECOND, 0x200);
const inFirst = object(FIRST, 0x101);
const inSecond = object(SECOND, 0x201);
const across = new Map([
  [outFirst, inFirst],
  [outSecond, inSecond],
  [inFirst, outFirst],
  [inSecond, outSecond],
]);

const spotOf = (world: string, doors: { plugin: string; localId: number }[]) => ({
  finding: DOORS,
  kind: "door",
  location: { type: "exterior" as const, world, x: 0, y: 0 },
  position: [0, 0, 0] as [number, number, number],
  console: "",
  objects: "Gate",
  parts: doors.map((door) => ({
    object: door,
    plugin: door.plugin,
    name: "Gate",
    hideable: true,
    suggested: false,
  })),
  doors: {
    doors: doors.map((door) => ({
      object: door,
      plugin: door.plugin,
      name: "Gate",
      leadsBack: true,
      walkable: true,
      otherSideWalkable: true,
      references: 1,
      front: false,
      offset: 0,
      suggested: false,
    })),
    plans: doors.map((keep) => ({
      keep,
      hide: doors.filter((other) => other !== keep),
      changes: [],
      lost: [],
      across: across.get(keep),
    })),
    flicker: false,
  },
});

const outside = spotOf("Tamriel", [outFirst, outSecond]);
const city = spotOf("CityWorld", [inFirst, inSecond]);
// biome-ignore lint/suspicious/noExplicitAny: made-up spots carry only what the code reads.
const spots = new Map<string, any[]>([[DOORS, [outside, city]]]);
const outKey = spotKey(outside as never) as string;
const cityKey = spotKey(city as never) as string;
const planOf = (spot: typeof outside, keep: { plugin: string; localId: number }) =>
  spot.doors.plans.find((plan) => plan.keep === keep) as never;

test("keeping one mod's gate outside leaves the city open: the other side is only suggested", () => {
  const next = mergeDoors({}, outKey, outside.doors as never, planOf(outside, outFirst), spots);
  assert.deepEqual(keptBy(next[outKey]), outFirst);
  assert.equal(cityKey in next, false);
});

test("a side decided before stays as it was", () => {
  const before = mergeDoors({}, cityKey, city.doors as never, planOf(city, inSecond), spots);
  const next = mergeDoors(before, outKey, outside.doors as never, planOf(outside, outFirst), spots);
  assert.deepEqual(keptBy(next[outKey]), outFirst);
  assert.deepEqual(keptBy(next[cityKey]), inSecond);
});

test("the other side of a plan is the spot whose plan keeps its partner", () => {
  const other = acrossOf(planOf(outside, outSecond), spots);
  assert.equal(other?.key, cityKey);
  assert.deepEqual(other?.plan.keep, inSecond);
});

test("hiding one plugin's doors keeps the other door, with its plan", () => {
  assert.deepEqual(mergedBy(outside.doors as never, SECOND)?.keep, outFirst);
  // Hiding a plugin that placed no door here merges nothing.
  assert.equal(mergedBy(outside.doors as never, "Other.esp"), null);
  assert.equal(mergedBy(outside.doors as never, null), null);
});
