// Tests of the trouble report of mods with made-up data: which
// places belong to a mod, what trimming or letting win would do, and that
// both are decisions of the patch made by the careful rule of Take
// suggestions.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { Api } from "../src/api";
import type { ModTrouble, RenderedReport } from "../src/generated/rendered-report";
import type { Cluster } from "../src/review-clusters";
import { takeEverySuggestion } from "../src/take-every.ts";
import {
  brokenPathsAt,
  byTrouble,
  cellKey,
  cellsOf,
  keepFor,
  pairsOfMod,
  placesOfMod,
  pluginMods,
  previewWay,
  troubleById,
} from "../src/trouble.ts";
import { meshesLeft, takeBackOffers, takeWay } from "../src/trouble-run.ts";

const ROADS = "Roads.esp";
const CITY = "City.esp";
const OWN = "Roads - Own.esp";

const report = {
  mods: [
    { mod: { source: "vortex", id: "lux", name: "Lux Via" }, enabled: true },
    { mod: { source: "vortex", id: "jk", name: "JK's Whiterun" }, enabled: true },
  ],
  loadOrder: [
    { name: ROADS, provider: { source: "vortex", id: "lux", name: "lux_via_folder" } },
    { name: OWN, provider: { source: "vortex", id: "lux", name: "lux_via_folder" } },
    { name: CITY, provider: { source: "vortex", id: "jk", name: "jk_folder" } },
    { name: "Skyrim.esm" },
  ],
  switchedOffPlugins: [],
  map: { worlds: [], passages: [] },
  pathConflicts: [],
} as unknown as RenderedReport;

const modOf = pluginMods(report);

const part = (plugin: string, localId: number, hideable = true) => ({
  object: { plugin, localId },
  plugin,
  name: "House",
  hideable,
  suggested: false,
});

let next = 0;
/** A place of two plugins with `parts` per side and `open` open spots, one cell. */
function place(
  plugins: [string, string],
  sides: [number[], number[]],
  options: { x?: number; open?: number; hideable?: (plugin: string, id: number) => boolean } = {},
): Cluster {
  next += 1;
  const { x = 0, open = 1, hideable = () => true } = options;
  const location = { type: "exterior", world: "Tamriel", x, y: 0 };
  const parts = [
    ...sides[0].map((id) => part(plugins[0], id, hideable(plugins[0], id))),
    ...sides[1].map((id) => part(plugins[1], id, hideable(plugins[1], id))),
  ];
  return {
    key: `place-${next}`,
    plugins,
    kind: "overlap",
    centre: [0, 0, 0],
    radius: 0,
    spots: Array.from({ length: open }, (_, index) => ({
      key: `spot:f${next}-${index}`,
      item: {
        spot: { location, finding: `f${next}-${index}`, parts, console: "", objects: "" },
        finding: `f${next}-${index}`,
        kind: "overlap",
        state: "open",
      },
    })),
  } as unknown as Cluster;
}

test("plugins belong to the mod the mod manager names, with the name it shows", () => {
  assert.deepEqual(modOf(ROADS), { id: "lux", name: "Lux Via" });
  assert.deepEqual(modOf("city.ESP"), { id: "jk", name: "JK's Whiterun" });
  assert.equal(modOf("Skyrim.esm"), null);
});

test("a mod's places are those where it meets another mod, with its side", () => {
  const places = placesOfMod(
    [
      place([ROADS, CITY], [[1], [2]]),
      place([CITY, ROADS], [[3], [4]]),
      // Two plugins of one mod, and the game's own: no other mod.
      place([ROADS, OWN], [[5], [6]]),
      place([ROADS, "Skyrim.esm"], [[7], [8]]),
    ],
    "lux",
    modOf,
  );
  assert.deepEqual(
    places.map((entry) => entry.side),
    [0, 1],
  );
});

test("trimming keeps the other side, letting win keeps the mod's", () => {
  const places = placesOfMod(
    [place([ROADS, CITY], [[1], [2]]), place([CITY, ROADS], [[3], [4]])],
    "lux",
    modOf,
  );
  const [first, second] = places.map((entry) => entry.cluster);
  assert.ok(first && second);
  assert.equal(keepFor("trim", places)(first), 1);
  assert.equal(keepFor("trim", places)(second), 0);
  assert.equal(keepFor("win", places)(first), 0);
  assert.equal(keepFor("win", places)(second), 1);
  assert.equal(keepFor("win", places)(place([CITY, "X.esp"], [[1], [2]])), null);
});

test("the preview counts what goes and what stays, each object once", () => {
  const places = placesOfMod(
    [
      place([ROADS, CITY], [[1, 2, 3], [10]], {
        open: 2,
        hideable: (_, id) => id !== 3,
      }),
    ],
    "lux",
    modOf,
  );
  const trim = previewWay("trim", places, modOf);
  assert.deepEqual(
    [trim.places, trim.spots, trim.hidden, trim.staying, trim.doors],
    [1, 2, 2, 1, 0],
  );
  assert.deepEqual(trim.losing, [{ mod: "Lux Via", objects: 2 }]);
  const win = previewWay("win", places, modOf);
  assert.deepEqual([win.hidden, win.staying], [1, 0]);
  assert.deepEqual(win.losing, [{ mod: "JK's Whiterun", objects: 1 }]);
});

test("the objects of the game that a mod only changed never go in a trim", () => {
  const places = placesOfMod(
    [place([ROADS, CITY], [[1], [2]], { hideable: () => true })],
    "lux",
    modOf,
  );
  const cluster = places[0]?.cluster;
  assert.ok(cluster);
  // An object whose record is the game's, counted as the mod's.
  const spot = cluster.spots[0]?.item.spot;
  assert.ok(spot);
  spot.parts = [
    { ...part(ROADS, 1), object: { plugin: "Skyrim.esm", localId: 0x3ac46 } },
    part(CITY, 2),
  ];
  const trim = previewWay("trim", places, modOf);
  assert.equal(trim.hidden, 0);
  assert.equal(trim.staying, 1);
});

test("places already decided are not counted", () => {
  const decided = place([ROADS, CITY], [[1], [2]]);
  for (const entry of decided.spots) {
    entry.item.state = "decided" as never;
  }
  const places = placesOfMod([decided], "lux", modOf);
  assert.equal(previewWay("trim", places, modOf).places, 0);
});

test("the worst grade and the highest score come first, a mod without report last", () => {
  const trouble = (grade: ModTrouble["grade"], score: number) =>
    ({ grade, score }) as unknown as ModTrouble;
  const sorted = [undefined, trouble("minor", 9), trouble("severe", 1), trouble("severe", 5)].sort(
    byTrouble,
  );
  assert.deepEqual(
    sorted.map((entry) => entry && [entry.grade, entry.score]),
    [["severe", 5], ["severe", 1], ["minor", 9], undefined],
  );
});

test("the report's trouble and pairs are found by mod", () => {
  const withTrouble = {
    ...report,
    trouble: {
      mods: [{ mod: { id: "lux", name: "Lux Via" }, grade: "severe" }],
      pairs: [
        { mods: [{ id: "jk" }, { id: "lux" }], spots: 9 },
        { mods: [{ id: "a" }, { id: "b" }], spots: 7 },
      ],
    },
  } as unknown as RenderedReport;
  assert.equal(troubleById(withTrouble).get("lux")?.grade, "severe");
  assert.equal(pairsOfMod(withTrouble, "lux").length, 1);
  assert.equal(pairsOfMod(report, "lux").length, 0);
});

test("a mod's broken paths are those its plugin wins in the cells of its places", () => {
  const places = placesOfMod([place([ROADS, CITY], [[1], [2]], { x: 4 })], "lux", modOf);
  const cells = cellsOf(places);
  assert.ok(cells.has(cellKey({ type: "exterior", world: "tamriel", x: 4, y: 0 })));
  const conflict = (winner: string, x: number, broken = true) => ({
    navmesh: `skyrim.esm:${x}`,
    winner,
    location: { type: "exterior", world: "Tamriel", x, y: 0 },
    state: broken ? { type: "broken", loser: "x", lost: [] } : { type: "works" },
  });
  const withPaths = {
    ...report,
    pathConflicts: [
      conflict(ROADS, 4),
      conflict("roads.esp", 4, false),
      conflict(ROADS, 5),
      conflict(CITY, 4),
    ],
  } as unknown as RenderedReport;
  assert.deepEqual(
    brokenPathsAt(withPaths, [ROADS, OWN], cells).map((each) => each.navmesh),
    ["skyrim.esm:4"],
  );
  // Trimming closes the gap: the mod's broken paths outside its places too.
  assert.deepEqual(
    brokenPathsAt(withPaths, [ROADS, OWN], null).map((each) => each.navmesh),
    ["skyrim.esm:4", "skyrim.esm:5"],
  );
});

/**
 * An api for a game with no ties and nowhere that characters walk: the
 * window's own `takeEverySuggestion` runs against it, not a copy of its rule.
 */
const quietApi = {
  objectAnchorsAnswer: async () => ({ anchors: [] }),
  hiddenWalkways: async () => ({ walkways: [] }),
} as unknown as Api;

test("trimming hides the mod's objects and decides its spots, as Take suggestions does", async () => {
  const cluster = place([ROADS, CITY], [[1, 2], [10]], { open: 2 });
  const places = placesOfMod([cluster], "lux", modOf);
  const done = await takeWay(
    quietApi,
    {
      way: "trim",
      report,
      plugins: [ROADS, OWN],
      places,
      choices: {},
      survey: new Map(),
    },
    takeEverySuggestion,
  );
  assert.equal(done.result.taken.length, 1);
  assert.equal(done.result.taken[0]?.loser, ROADS);
  assert.equal(done.choices[`object:${ROADS}|1`], ROADS);
  assert.equal(done.choices[`object:${ROADS}|2`], ROADS);
  assert.equal(done.choices[`object:${CITY}|10`], undefined);
  const decided = Object.entries(done.choices).filter(([key]) => key.startsWith("spot:"));
  assert.equal(decided.length, 2);
  assert.ok(decided.every(([, value]) => value === ROADS));
});

test("where the ties cannot be read, the places stay open and name the plugins", async () => {
  const cluster = place([ROADS, CITY], [[1], [10, 11]], { open: 1 });
  const places = placesOfMod([cluster], "lux", modOf);
  const unreadableApi = {
    objectAnchorsAnswer: async () => ({ anchors: null, unknown: { plugins: ["Broken.esp"] } }),
    hiddenWalkways: async () => ({ walkways: [] }),
  } as unknown as Api;
  const done = await takeWay(
    unreadableApi,
    { way: "win", report, plugins: [ROADS], places, choices: {}, survey: new Map() },
    takeEverySuggestion,
  );
  assert.equal(done.result.taken.length, 0);
  const left = done.result.left.find((each) => each.why === "unknown");
  assert.deepEqual(left?.plugins, ["Broken.esp"]);
});

test("letting win hides the other side and keeps what was decided by hand", async () => {
  const cluster = place([ROADS, CITY], [[1], [10, 11]], { open: 1 });
  const places = placesOfMod([cluster], "lux", modOf);
  const done = await takeWay(
    quietApi,
    {
      way: "win",
      report,
      plugins: [ROADS],
      places,
      choices: { [`object:${CITY}|11`]: null },
      survey: new Map(),
    },
    takeEverySuggestion,
  );
  assert.equal(done.choices[`object:${CITY}|10`], CITY);
  // Shown again by hand: left as the user made it.
  assert.equal(done.choices[`object:${CITY}|11`], null);
  assert.equal(done.paths.length, 0);
});

test("only safe offers that take a mod's paths back are kept, for places nobody decided", () => {
  const offer = (key: string, kind: string, safety: string) =>
    ({
      decision: { key, value: "{}" },
      kind,
      safety: { type: safety },
    }) as never;
  const kept = takeBackOffers(
    [
      offer("pathfix:a", "take-back", "safe"),
      offer("pathfix:b", "graft", "safe"),
      offer("pathfix:c", "take-back", "look-first"),
      offer("pathfix:d", "take-back", "safe"),
    ],
    { "pathfix:d": "leave" },
  );
  assert.deepEqual(
    kept.map((each) => each.decision.key),
    ["pathfix:a"],
  );
});

test("broken meshes without a safe repair or a decision are counted as left to the Paths page", () => {
  const broken = [
    { navmesh: "Skyrim.esm:4" },
    { navmesh: "skyrim.esm:4" },
    { navmesh: "skyrim.esm:5" },
    { navmesh: "skyrim.esm:6" },
  ];
  assert.equal(meshesLeft(broken, {}), 3);
  assert.equal(meshesLeft(broken, { "pathfix:skyrim.esm:4": "{}" }), 2);
  assert.equal(meshesLeft(broken, { "pathfix:skyrim.esm:5": "leave" }), 2);
  assert.equal(meshesLeft([], {}), 0);
});

test("trimming reports the broken meshes no safe repair covered", async () => {
  const conflict = (x: number) => ({
    navmesh: `skyrim.esm:${x}`,
    winner: ROADS,
    location: { type: "exterior", world: "Tamriel", x, y: 0 },
    state: { type: "broken", loser: "x", lost: [] },
  });
  const withPaths = {
    ...report,
    pathConflicts: [conflict(4), conflict(5)],
  } as unknown as RenderedReport;
  const api = {
    safePathRepairs: async () => ({
      checks: [],
      offers: [
        {
          decision: { key: "pathfix:skyrim.esm:4", value: "{}" },
          kind: "take-back",
          safety: { type: "safe" },
        },
      ],
    }),
  } as unknown as Api;
  const done = await takeWay(
    api,
    {
      way: "trim",
      report: withPaths,
      plugins: [ROADS],
      places: [],
      choices: {},
      survey: new Map(),
    },
    takeEverySuggestion,
  );
  assert.equal(done.paths.length, 1);
  assert.equal(done.pathsLeft, 1);
});
