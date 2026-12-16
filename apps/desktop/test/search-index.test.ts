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
  indexOf,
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
    assert.deepEqual(routeOfFinding("other", parts), { type: "view", view: "tasks" });
  });
});
