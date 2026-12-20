import assert from "node:assert/strict";
import { test } from "node:test";
import { carryablesOf, carryThings, characterObject, thingKey } from "../src/carry-things.ts";
import type { AreaObjects } from "../src/generated/area-objects";

const ref = (plugin: string, localId: number) => ({ plugin, localId });

const area = {
  world: "Tamriel",
  centre: [0, 0],
  radius: 1000,
  objects: [
    {
      id: ref("a.esp", 1),
      plugin: "a.esp",
      model: "meshes/chair.nif",
      name: "Chair",
      position: [10, 10, 0],
      rotation: [0, 0, 0],
      scale: 1,
    },
  ],
  actions: [
    {
      object: ref("a.esp", 1),
      plugin: "a.esp",
      kind: "sit",
      idleMarker: false,
      drawn: true,
      position: [10, 10, 0],
      rotation: [0, 0, 0],
    },
    {
      object: ref("a.esp", 2),
      plugin: "a.esp",
      kind: "lean",
      idleMarker: true,
      drawn: false,
      position: [20, 20, 5],
      rotation: [0, 0, 0],
      links: [ref("A.esp", 9)],
    },
  ],
  characters: [
    {
      object: ref("a.esp", 3),
      plugin: "a.esp",
      who: "Dock Worker",
      base: "DockWorker",
      doing: "SweepTheDock",
      position: [30, 30, 0],
      rotation: [0, 0, 0],
    },
  ],
  markers: [
    { object: ref("a.esp", 4), plugin: "a.esp", position: [40, 40, 0], rotation: [0, 0, 0] },
    // Also a place: counted once.
    { object: ref("a.esp", 2), plugin: "a.esp", position: [20, 20, 5], rotation: [0, 0, 0] },
  ],
} as unknown as AreaObjects;

test("furniture, idle markers, characters and markers are the things that go along", () => {
  const things = carryThings(area);
  assert.deepEqual(
    things.map((thing) => [thing.kind, thingKey(thing.object.id)]),
    [
      ["action", "a.esp:1"],
      ["action", "a.esp:2"],
      ["character", "a.esp:3"],
      ["marker", "a.esp:4"],
    ],
  );
  // A drawn chair is the drawn object itself.
  assert.equal(things[0]?.object.model, "meshes/chair.nif");
  assert.equal(things[2]?.object.name, "Dock Worker");
});

test("the foot is where the move so far puts a thing, the links are keyed alike", () => {
  const things = carryThings(area);
  const carryables = carryablesOf(things, (object) =>
    object.localId === 3 ? { dx: 5, dy: -5, dz: 1, rz: 0, at: [30, 30, 0], cell: null } : null,
  );
  const person = carryables.find((each) => each.key === "a.esp:3");
  assert.deepEqual(person?.foot, [35, 25, 1]);
  assert.deepEqual(carryables.find((each) => each.key === "a.esp:2")?.links, ["a.esp:9"]);
});

test("a nameless character is shown by its base's name", () => {
  const [character] = area.characters ?? [];
  assert.ok(character);
  const object = characterObject({ ...character, who: null });
  assert.equal(object.name, "DockWorker");
});

test("the things of an earlier area are forgotten when another is shown", async () => {
  const { rememberThings, thingOf, forgetThings } = await import("../src/carry-things.ts");
  rememberThings(area as unknown as AreaObjects);
  assert.equal(thingOf(ref("a.esp", 1))?.kind, "action");
  rememberThings({ ...(area as unknown as AreaObjects), actions: [], objects: [] });
  assert.equal(thingOf(ref("a.esp", 1)), null);
  forgetThings();
});

test("only the layer that remembered the things may forget them", async () => {
  const { rememberThings, thingOf, forgetThings } = await import("../src/carry-things.ts");
  const first = {};
  const second = {};
  rememberThings(area as unknown as AreaObjects, first);
  rememberThings(area as unknown as AreaObjects, second);
  forgetThings(first);
  assert.equal(thingOf(ref("a.esp", 1))?.kind, "action");
  forgetThings(second);
  assert.equal(thingOf(ref("a.esp", 1)), null);
});
