// The place file gathers what goes on at one place from made-up data: no
// game files. Run by `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { describe, test } from "node:test";
import type { PatchBook } from "../src/generated/patch-book.ts";
import type {
  MapSpot,
  PathConflict,
  RenderedDuel,
  UnlaidPaths,
} from "../src/generated/rendered-report.ts";
import { spotKey } from "../src/patch.ts";
import {
  decisionSource,
  duelsAtModels,
  isQuiet,
  modelKey,
  objectOfModels,
  openCount,
  placeFileOf,
  placeId,
  placeName,
  placeOfMarker,
  samePlace,
  spotAtObject,
  suggestedPlugin,
  takeBackSpot,
} from "../src/place-file.ts";

const part = (plugin: string, id: number, suggested = false) => ({
  object: { plugin, localId: id },
  plugin,
  name: `Thing ${id}`,
  hideable: true,
  suggested,
});

const spotAt = (
  location: MapSpot["location"],
  parts = [part("a.esp", 1), part("b.esp", 2, true)],
) =>
  ({
    finding: "f1",
    location,
    objects: "Thing 1, Thing 2",
    parts,
    kind: "overlap",
  }) as unknown as MapSpot;

const inside = { type: "interior", cell: "WhiterunBreezehome" } as const;
const outside = { type: "exterior", world: "Tamriel", x: 3, y: -4 } as const;

const base = {
  spots: [] as MapSpot[],
  choices: {},
  decisionOf: () => undefined,
  book: null,
  mainWorld: "Tamriel",
  pins: new Set<string>(),
};

describe("places", () => {
  test("two spellings of one cell are the same place", () => {
    assert.ok(samePlace(inside, { type: "interior", cell: "whiterunbreezehome" }));
    assert.ok(!samePlace(inside, outside));
    assert.equal(placeId(outside), "tamriel|3,-4");
  });

  test("a marker lies in the cell its position is in, also below zero", () => {
    assert.deepEqual(placeOfMarker("Tamriel", { position: [13000, -1, 0] }), {
      type: "exterior",
      world: "Tamriel",
      x: 3,
      y: -1,
    });
  });

  test("an interior is named from its internal name", () => {
    assert.equal(placeName(inside), "Whiterun Breezehome");
  });
});

describe("placeFileOf", () => {
  test("only what is at the place is gathered, doors apart from collisions", () => {
    const door = { ...spotAt(inside), kind: "door" } as MapSpot;
    const file = placeFileOf({
      ...base,
      place: inside,
      spots: [spotAt(inside), door, spotAt(outside)],
    });
    assert.equal(file.spots.length, 1);
    assert.equal(file.doors.length, 1);
    assert.equal(file.command, "coc WhiterunBreezehome");
    assert.equal(isQuiet(file), false);
    assert.equal(
      isQuiet(placeFileOf({ ...base, place: { type: "interior", cell: "Elsewhere" } })),
      true,
    );
  });

  test("a spot knows whether it is decided, pinned and what the scan suggests", () => {
    const spot = spotAt(inside);
    const key = spotKey(spot);
    assert.ok(key !== null);
    const open = placeFileOf({ ...base, place: inside, spots: [spot], pins: new Set([key]) });
    assert.equal(open.spots[0]?.decided, false);
    assert.equal(open.spots[0]?.pinned, true);
    assert.equal(open.spots[0]?.suggested, "b.esp");
    const decided = placeFileOf({
      ...base,
      place: inside,
      spots: [spot],
      decisionOf: () => "b.esp",
    });
    assert.equal(decided.spots[0]?.decided, true);
    assert.equal(openCount(decided, {}), 0);
    assert.equal(openCount(open, {}), 1);
  });

  test("a suggestion needs one plugin", () => {
    const both = spotAt(inside, [part("a.esp", 1, true), part("b.esp", 2, true)]);
    assert.equal(suggestedPlugin(both), null);
  });

  test("paths at the place count as open until decided", () => {
    const broken = {
      navmesh: "Nav1",
      location: inside,
      state: { type: "broken", loser: "x.esp", lost: [] },
    } as unknown as PathConflict;
    const works = {
      navmesh: "Nav2",
      location: inside,
      state: { type: "works" },
    } as unknown as PathConflict;
    const unlaid = { location: inside } as unknown as UnlaidPaths;
    const file = placeFileOf({
      ...base,
      place: inside,
      pathConflicts: [broken, works, { ...broken, location: outside }],
      unlaidPaths: [unlaid],
    });
    assert.equal(file.conflicts.length, 2);
    assert.equal(openCount(file, {}), 2);
    assert.equal(openCount(file, { "pathfix:nav1": "leave" }), 1);
  });

  test("taking a spot back drops where its decision comes from", () => {
    const spot = spotAt(inside);
    const key = spotKey(spot);
    assert.notEqual(key, null);
    assert.equal(decisionSource({ f1: "a.esp" }, spot), "pair");
    assert.deepEqual(takeBackSpot({ f1: "a.esp", other: "x.esp" }, spot), { other: "x.esp" });
    const own = { [key ?? ""]: "b.esp", f1: "a.esp" };
    assert.equal(decisionSource(own, spot), "spot");
    assert.deepEqual(takeBackSpot(own, spot), {});
    assert.equal(decisionSource({}, spot), null);
  });

  test("a place with paths laid for it is no longer open", () => {
    const unlaid = {
      plugin: "Mod.esp",
      location: { type: "exterior", world: "Tamriel", x: 1, y: 2 },
    } as unknown as UnlaidPaths;
    const here = { type: "exterior", world: "Tamriel", x: 1, y: 2 } as const;
    const file = placeFileOf({ ...base, place: here, unlaidPaths: [unlaid] });
    assert.equal(openCount(file, {}), 1);
    assert.equal(openCount(file, { "pathbuild:mod.esp|tamriel 1,2": "{}" }), 0);
    assert.equal(openCount(file, { "pathbuild:relay|tamriel 1,2": "{}" }), 0);
    assert.equal(openCount(file, { "pathbuild:relay|tamriel 1,3": "{}" }), 1);
    assert.equal(openCount(file, { "pathbuild:relay|tamriel 1,2": null }), 1);
  });

  test("moves and versions taken back are found by their cell", () => {
    const move = JSON.stringify({
      dx: 5,
      dy: 0,
      dz: 0,
      rz: 0,
      at: [100, 100, 0],
      cell: "WhiterunBreezehome",
    });
    const outsideMove = JSON.stringify({
      dx: 5,
      dy: 0,
      dz: 0,
      rz: 0,
      at: [3 * 4096 + 10, -4 * 4096 + 10, 0],
      cell: null,
    });
    const restore = JSON.stringify({
      from: "a.esp",
      by: "b.esp",
      name: "Chair",
      model: "",
      off: false,
      at: [0, 0, 0],
      rot: [0, 0, 0],
      scale: 1000,
      now: null,
      cell: "whiterunbreezehome",
    });
    const choices = {
      "move:a.esp|1": move,
      "move:a.esp|2": outsideMove,
      "restore:a.esp|3": restore,
    };
    const here = placeFileOf({ ...base, place: inside, choices });
    assert.equal(here.moves.length, 1);
    assert.equal(here.restores.length, 1);
    const there = placeFileOf({ ...base, place: outside, choices });
    assert.equal(there.moves.length, 1);
    assert.equal(there.restores.length, 0);
    // A move outside is only about the main world.
    const other = placeFileOf({ ...base, place: { ...outside, world: "Other" }, choices });
    assert.equal(other.moves.length, 0);
  });

  test("what the user found in the game is listed per patch", () => {
    const book = {
      active: "p1",
      patches: [
        {
          id: "p1",
          name: "One",
          decisions: {},
          checks: { "cell:WhiterunBreezehome": { at: 1, fine: false, note: "gap" } },
        },
        { id: "p2", name: "Two", decisions: {} },
      ],
    } as unknown as PatchBook;
    const file = placeFileOf({ ...base, place: inside, book });
    assert.equal(file.results.length, 1);
    assert.equal(file.results[0]?.check.fine, false);
  });
});

describe("duelsAtModels", () => {
  const duel = (id: string, paths: string[], topic = "meshes") =>
    ({
      duel: { id, files: paths.map((path) => ({ path, topic })) },
    }) as unknown as RenderedDuel;

  test("a model is spelt the same whichever way it is written", () => {
    assert.equal(modelKey("Meshes\\Furniture\\Chair.nif"), "meshes/furniture/chair.nif");
    assert.equal(modelKey("furniture/chair.nif"), "meshes/furniture/chair.nif");
    assert.equal(modelKey("data/meshes/a.nif"), "meshes/a.nif");
  });

  test("a duel is at a place when one of its meshes stands there", () => {
    const found = duelsAtModels(
      [
        duel("d1", ["meshes/furniture/chair.nif", "meshes/other.nif"]),
        duel("d2", ["meshes/lamp.nif"]),
        duel("d3", ["textures/furniture/chair.dds"], "textures"),
      ],
      ["Furniture\\Chair.nif"],
    );
    assert.deepEqual(
      found.map((each) => [each.rendered.duel.id, each.files]),
      [["d1", ["meshes/furniture/chair.nif"]]],
    );
    assert.deepEqual(duelsAtModels([duel("d1", ["meshes/a.nif"])], []), []);
  });
});

describe("showing an object of a place on the map", () => {
  const outside = { type: "exterior", world: "Tamriel", x: 4, y: -3 } as const;

  test("an object of an outside place stands in for a spot at its position", () => {
    const spot = spotAtObject(outside, { name: "Cart", position: [100, 200, 30] });
    assert.deepEqual(spot?.location, outside);
    assert.deepEqual(spot?.position, [100, 200, 30]);
    assert.equal(spot?.objects, "Cart");
    assert.equal(spot?.finding, "");
  });

  test("a position that is not three finite numbers makes no spot", () => {
    assert.equal(spotAtObject(outside, { name: "Cart", position: [100, 200] }), null);
    assert.equal(spotAtObject(outside, { name: "Cart", position: [100, Number.NaN, 3] }), null);
  });

  test("an interior is not on the map, so no spot is made", () => {
    assert.equal(
      spotAtObject(
        { type: "interior", cell: "Breezehome" },
        { name: "Chair", position: [0, 0, 0] },
      ),
      null,
    );
  });

  test("the first object that uses a model of the duel is found, whatever the spelling of the path", () => {
    const objects = [
      { model: "meshes/a.nif", name: "A" },
      { model: "Meshes\\Rocks\\Big.nif", name: "B" },
    ];
    assert.equal(objectOfModels(objects, ["meshes/rocks/big.nif"])?.name, "B");
    assert.equal(objectOfModels(objects, ["meshes/none.nif"]), undefined);
    assert.equal(objectOfModels(null, ["meshes/a.nif"]), undefined);
  });
});
