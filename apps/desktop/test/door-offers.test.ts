// Tests the doors no path leads to, as the panel of the tools of paths
// lists them (ADR 0098): a name a player reads before the editor's, how
// far each door is, which are listed and in what order, and which a kept
// edit already attaches.
//
// Made up: doors of a plugin "House.esp" along a line.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  doorKey,
  doorsEdited,
  doorsToOffer,
  doorWords,
  metresBetween,
  type OfferedDoor,
  sameDoor,
} from "../src/path-tool-picks.ts";

const door = (localId: number, x: number, name: string | null = null): OfferedDoor => ({
  door: { plugin: "House.esp", localId },
  name,
  position: [x, 0, 0],
});

test("a name a player reads comes first; an editor's name is only the second line", () => {
  assert.deepEqual(doorWords(door(1, 0, "Palace of the Kings")), {
    spoken: "Palace of the Kings",
    internal: null,
  });
  assert.deepEqual(doorWords(door(2, 0, "WHIntDoor01")), {
    spoken: null,
    internal: "WHIntDoor01",
  });
  assert.deepEqual(doorWords(door(3, 0, null)), { spoken: null, internal: null });
  assert.deepEqual(doorWords(door(4, 0, "  ")), { spoken: null, internal: null });
  // Where the engine says which it is, a one-word name a player reads is one.
  assert.deepEqual(doorWords({ ...door(5, 0, "Dragonsreach"), spoken: true }), {
    spoken: "Dragonsreach",
    internal: null,
  });
  assert.deepEqual(doorWords({ ...door(6, 0, "Door with spaces"), spoken: false }), {
    spoken: null,
    internal: "Door with spaces",
  });
});

test("distances are whole metres, up and down too", () => {
  assert.equal(metresBetween([0, 0, 0], [700, 0, 0]), 10);
  assert.equal(metresBetween([0, 0, 0], [0, 0, 140]), 2);
  assert.equal(metresBetween([0, 0, 0], [20, 0, 0]), 0);
});

test("a door is the same door whatever the plugin's spelling", () => {
  const upper: OfferedDoor = { ...door(7, 0), door: { plugin: "HOUSE.ESP", localId: 7 } };
  assert.ok(sameDoor(door(7, 0), upper));
  assert.ok(!sameDoor(door(7, 0), door(8, 0)));
  assert.ok(!sameDoor(door(7, 0), null));
  assert.equal(doorKey(upper.door), "house.esp|7");
});

test("doors attached or led to by kept edits are known", () => {
  const edited = doorsEdited([
    { type: "attach-door", door: { plugin: "House.esp", localId: 1 }, triangle: null },
    {
      type: "connect",
      from: { navmesh: "skyrim.esm:000100", triangle: 0, edge: 0 },
      to: { type: "door", door: { plugin: "House.esp", localId: 2 } },
    },
    {
      type: "connect",
      from: { navmesh: "skyrim.esm:000100", triangle: 0, edge: 0 },
      to: { type: "edge", edge: { navmesh: "skyrim.esm:000100", triangle: 1, edge: 1 } },
    },
    { type: "block", triangles: [{ navmesh: "skyrim.esm:000100", triangle: 1 }] },
  ]);
  assert.deepEqual([...edited].sort(), ["house.esp|1", "house.esp|2"]);
});

test("near what is picked, doors within reach are listed nearest first", () => {
  const doors = [door(3, 900), door(1, 100), door(2, 5000)];
  const offer = doorsToOffer(doors, [0, 0, 0], [5000, 0, 0], new Set());
  // Near what is picked, the view's middle does not reorder them.
  assert.deepEqual(
    offer.shown.map((one) => one.door.localId),
    [1, 3],
  );
  assert.equal(offer.total, 2);
});

test("with nothing picked, every door is listed, nearest to the middle of the view first", () => {
  const doors = [door(1, 0), door(2, 3000), door(3, 6000), door(4, 9000)];
  const offer = doorsToOffer(doors, null, [8000, 0, 0], new Set(), 3);
  assert.deepEqual(
    offer.shown.map((one) => one.door.localId),
    [4, 3, 2],
  );
  assert.equal(offer.total, 4, "the panel says how many there are in all");
  // Where the view's middle is not known yet, the order is as read.
  assert.deepEqual(
    doorsToOffer(doors, null, null, new Set(), 2).shown.map((one) => one.door.localId),
    [1, 2],
  );
});

test("doors left as they are or attached by a kept edit are not listed", () => {
  const doors = [door(1, 0), door(2, 100), door(3, 200)];
  const offer = doorsToOffer(doors, null, [0, 0, 0], new Set(["house.esp|1", "house.esp|3"]));
  assert.deepEqual(
    offer.shown.map((one) => one.door.localId),
    [2],
  );
  assert.equal(offer.total, 1);
});
