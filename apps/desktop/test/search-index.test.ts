// The global search: what is in the index, how it ranks and what it ignores.

import assert from "node:assert/strict";
import { describe, test } from "node:test";
import type { Catalogue } from "../src/generated/catalogue.ts";
import type {
  MapSpot,
  PathConflict,
  PathStack,
  RenderedDuel,
  RenderedFinding,
} from "../src/generated/rendered-report.ts";
import {
  catalogueEntries,
  duelPaths,
  fileEntries,
  indexOf,
  objectEntries,
  routeOfFinding,
  scoreOf,
  search,
  wordsOf,
} from "../src/search-index.ts";

const spot = {
  finding: "f1",
  location: { type: "interior", cell: "WhiterunBreezehome" },
  objects: "Chair",
  parts: [
    {
      object: { plugin: "a.esp", localId: 1 },
      plugin: "a.esp",
      name: "Wooden Chair",
      hideable: true,
      suggested: false,
    },
  ],
};

const index = indexOf({
  map: {
    spots: [spot],
    worlds: [
      {
        name: "Tamriel",
        markers: [
          { name: "Whiterun", origin: "game", position: [20000, -5000, 0] },
          { name: "Gone Place", origin: "removed", position: [0, 0, 0] },
        ],
      },
    ],
  },
  mods: [{ mod: { id: "m1", name: "Better Chairs" }, version: "1.2" }],
  duels: [
    { duel: { id: "d1", files: [{ path: "meshes/furniture/chair.nif", topic: "meshes" }] } },
  ] as unknown as RenderedDuel[],
  findings: [
    { finding: { id: "x" }, title: "Two mods place a chair", headline: "Chair collides" },
  ] as unknown as RenderedFinding[],
  interiorCells: ["WhiterunDragonsreach"],
  // biome-ignore lint/suspicious/noExplicitAny: made-up report parts
} as any);

describe("the index", () => {
  test("holds places, mods, objects, files and findings, and not what was removed", () => {
    const kinds = new Set(index.map((entry) => entry.kind));
    assert.deepEqual([...kinds].sort(), ["file", "finding", "mod", "object", "place"]);
    assert.ok(!index.some((entry) => entry.title === "Gone Place"));
  });

  test("an interior is found by the words of its internal name", () => {
    assert.equal(wordsOf("WhiterunBreezehome").includes("whiterun breezehome"), true);
    assert.equal(search(index, "breezehome")[0]?.kind, "place");
    assert.equal(search(index, "dragonsreach")[0]?.kind, "place");
  });

  test("a place named on the map is not listed twice under its cell's name", () => {
    assert.equal(
      index.filter((entry) => entry.kind === "place" && entry.title === "Whiterun").length,
      1,
    );
  });
});

describe("search", () => {
  test("groups follow the kinds, best match first inside a group", () => {
    const found = search(index, "chair");
    assert.deepEqual(
      found.map((entry) => entry.kind),
      ["mod", "object", "file", "finding"],
    );
  });

  test("every word must be there, in any order", () => {
    assert.equal(search(index, "chair wooden").length, 1);
    assert.equal(search(index, "chair zebra").length, 0);
  });

  test("a query of one letter finds nothing", () => {
    assert.deepEqual(search(index, "c"), []);
    assert.deepEqual(search(index, "  "), []);
  });

  test("a title that starts with the word beats one that only contains it", () => {
    const first = {
      id: "a",
      kind: "mod",
      title: "Chairs",
      detail: "",
      words: "",
      target: { type: "mod", mod: "a" },
    } as const;
    const second = {
      id: "b",
      kind: "mod",
      title: "Better Chairs",
      detail: "",
      words: "",
      target: { type: "mod", mod: "b" },
    } as const;
    const [low, high] = [scoreOf(first, ["chair"]), scoreOf(second, ["chair"])];
    assert.ok(low !== null && high !== null && low < high);
    assert.equal(search([second, first], "chair")[0]?.id, "a");
  });

  test("each kind is capped", () => {
    const many = Array.from({ length: 20 }, (_, at) => ({
      id: `m${at}`,
      kind: "mod" as const,
      title: `Mod ${at}`,
      detail: "",
      words: "",
      target: { type: "mod" as const, mod: `m${at}` },
    }));
    assert.equal(search(many, "mod", 5).length, 5);
  });
});

describe("the catalogue's things", () => {
  test("are found by name and editor ID", () => {
    const entries = catalogueEntries({
      items: [
        {
          id: "i1",
          name: "Iron Sword",
          editorId: "IronSword",
          plugin: "Skyrim.esm",
          category: "sword",
          models: [],
        },
      ],
      outfits: [],
      sources: [],
    } as unknown as Catalogue);
    assert.equal(search(entries, "iron sword")[0]?.target.type, "asset");
    assert.equal(search(entries, "ironsword")[0]?.id, "asset:i1");
  });
});

describe("routeOfFinding", () => {
  const spotA = { finding: "f1" } as unknown as MapSpot;
  const parts = {
    spots: new Map([["f1", [spotA]]]),
    pathConflicts: [
      { finding: "p1", findings: ["p1", "p2"], navmesh: "Nav" },
    ] as unknown as PathConflict[],
    pathStacks: [{ finding: "s1" }] as unknown as PathStack[],
    unlaidPaths: [],
    duels: [{ duel: { id: "d1", findings: ["d-f"] } }] as unknown as RenderedDuel[],
  };

  test("a collision goes to its spot, a mesh to the paths, a duel to the comparison", () => {
    assert.deepEqual(routeOfFinding("f1", parts), { type: "spot", spot: spotA });
    assert.deepEqual(routeOfFinding("p2", parts), { type: "paths", at: "Nav" });
    assert.deepEqual(routeOfFinding("s1", parts), { type: "paths", at: "s1" });
    assert.deepEqual(routeOfFinding("d-f", parts), { type: "duel", duel: "d1" });
  });

  test("anything else goes to the tasks", () => {
    assert.deepEqual(routeOfFinding("other", parts), { type: "view", view: "overview" });
  });
});

describe("objects and files of the whole setup", () => {
  const hits = objectEntries([
    {
      editorId: "WRTorchHolder01",
      name: "Torch Holder",
      model: "meshes/holder.nif",
      plugin: "Skyrim.esm",
      count: 12,
      placeCount: 2,
      places: [
        { place: { type: "interior", cell: "WhiterunBreezehome" }, count: 7 },
        { place: { type: "exterior", world: "Tamriel", x: 6, y: -2 }, count: 5 },
      ],
    },
    {
      editorId: "Orphan",
      name: null,
      model: "meshes/orphan.nif",
      plugin: "Skyrim.esm",
      count: 1,
      placeCount: 0,
      places: [],
    },
  ]);

  test("an object that collides with nothing is found by its editor ID and by its name", () => {
    assert.equal(hits.length, 1, "an object no cell names leads nowhere");
    assert.equal(search(hits, "wrtorch")[0]?.title, "Torch Holder");
    assert.equal(search(hits, "torch holder")[0]?.kind, "object");
    assert.equal(search(hits, "torchholder")[0]?.id, "placed:wrtorchholder01");
  });

  test("an object leads to the place where most of it stands and says how often it is placed", () => {
    const entry = hits[0];
    assert.deepEqual(entry?.target, {
      type: "object-at",
      place: { type: "interior", cell: "WhiterunBreezehome" },
    });
    assert.match(entry?.detail ?? "", /12×/u);
    assert.match(entry?.detail ?? "", /\+1$/u);
  });

  const duels = [
    { duel: { id: "d1", files: [{ path: "Meshes/Chair.nif" }] } },
  ] as unknown as RenderedDuel[];

  test("a file of a duel is left to the duel's own entry; the rest is named with its mod", () => {
    const entries = fileEntries(
      [
        { path: "meshes/chair.nif", modId: "m1" },
        { path: "meshes/table.nif", modId: "m1" },
        { path: "textures/rock.dds" },
        { path: "meshes/ghost.nif", modId: "gone" },
      ],
      { paths: duelPaths(duels), modName: (folder) => (folder === "m1" ? "Better Chairs" : null) },
    );
    assert.deepEqual(
      entries.map((entry) => entry.title),
      ["table.nif", "rock.dds", "ghost.nif"],
    );
    assert.equal(entries[0]?.detail, "meshes/table.nif · Better Chairs");
    assert.deepEqual(entries[0]?.target, {
      type: "file",
      path: "meshes/table.nif",
      mod: "Better Chairs",
    });
    assert.deepEqual(entries[1]?.target, { type: "file", path: "textures/rock.dds", mod: null });
    assert.equal(search(entries, "rock")[0]?.kind, "file");
  });
});
