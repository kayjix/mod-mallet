// An end-to-end test of "Fix my Skyrim" against a made-up setup: the
// navmesh proposals with their tiers, the few questions (at most ten), the
// answers carried out, the places step with the user's rules and the game's
// version, repair all safe with the paths rated good, and the journal that
// takes it all back. Only the engine behind `Api` is faked; the decisions
// are the real ones (`takeSuggestions`, `takeWay`, `applyPairRules`).
//
// Made up: Lux Via and JK's Whiterun build over each other around
// Whiterun with no clear side; Mess Mod makes severe trouble and is
// slimmed down; a wooden bridge swaps the game's stone one where the kept
// mod stands; two farms and a cellar get generated paths of three tiers.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { Api } from "../src/api.ts";
import { automaticHooks } from "../src/automatic-hooks.ts";
import {
  type AutoQuestion,
  applyAnswers,
  keepBothAtMoved,
  MAX_QUESTIONS,
  planQuestions,
} from "../src/automatic-questions.ts";
import { decidePlaces, type TakeAll } from "../src/automatic-steps.ts";
import { bytePicks } from "../src/automatic-technical.ts";
import type { PatchBook } from "../src/generated/patch-book.ts";
import type { PathBuildCheck } from "../src/generated/path-build-check.ts";
import type {
  PathConflict,
  RenderedDuel,
  RenderedReport,
} from "../src/generated/rendered-report.ts";
import type { PathRepairOffer } from "../src/generated/safe-path-repairs.ts";
import {
  proposalsFor,
  repairAllSafeAndGood,
  takesFor,
  undecidedOf,
} from "../src/navmesh-automation.ts";
import { type PairArea, pairAreas } from "../src/pair-areas.ts";
import { hitsOf, ruleOf, withRule } from "../src/pair-rules.ts";
import { hiddenKeysOf, matchKey, type PatchChoices, spotKey } from "../src/patch.ts";
import { checkPathsInBackground } from "../src/path-repairs.ts";
import { restoresOf } from "../src/restores.ts";
import type { Cluster } from "../src/review-clusters.ts";
import { decisionsDiff, undoDecisions } from "../src/run-journal.ts";
import { partsOfPlace, placeSuggestion, takeSuggestions } from "../src/take-suggestions.ts";

const ROADS = "Roads.esp";
const CITY = "City.esp";
const MESS = "Mess.esp";
const GAME = "Skyrim.esm";

const MODS: Record<string, string> = {
  [ROADS]: "Lux Via",
  [CITY]: "JK's Whiterun",
  [MESS]: "Mess Mod",
};
const modOf = (plugin: string) => MODS[plugin] ?? plugin;

const WORLDS = [
  {
    name: "Tamriel",
    children: [],
    markers: [{ name: "Whiterun", kind: "city", position: [0, 0, 0], console: "", origin: "game" }],
  },
] as unknown as RenderedReport["map"]["worlds"];

let ids = 100;
const part = (plugin: string, name: string, suggested = false) => {
  ids += 1;
  return {
    object: { plugin, localId: ids },
    plugin,
    name,
    hideable: true,
    suggested,
    position: [0, 0, 0],
  };
};

/** One open place of two plugins; with `clear` the scan suggests the first plugin's copies away. */
function place(
  key: string,
  plugins: [string, string],
  options: { clear?: boolean; passage?: object } = {},
): Cluster {
  const first = part(plugins[0], "Wall", options.clear === true);
  const second = part(plugins[1], "Wall");
  const spot = {
    finding: `f-${key}`,
    parts: [first, second],
    location: { type: "exterior", world: "Tamriel", x: 0, y: 0 },
    position: [100, 100, 0],
  };
  return {
    key,
    plugins,
    kind: options.clear === true ? "duplicate" : "overlap",
    centre: [100, 100, 0],
    radius: 0,
    spots: [
      {
        key: `${key}-spot`,
        item: {
          spot,
          finding: spot.finding,
          kind: options.clear === true ? "duplicate" : "overlap",
          state: "open",
        },
      },
    ],
    passage:
      options.passage === undefined ? undefined : { passage: options.passage, keys: new Set() },
  } as unknown as Cluster;
}

/** The wooden bridge Mess Mod swapped for the game's stone one, which City's walkway stands on. */
const bridgePassage = (() => {
  const keep = (name: string) => ({
    plugin: GAME,
    name,
    model: "",
    off: false,
    position: [0, 0, 0],
    rotation: [0, 0, 0],
    scale: 1000,
  });
  return {
    location: { type: "exterior", world: "Tamriel", x: 0, y: 0 },
    parts: [
      [part(CITY, "Walkway", true), part(CITY, "Rail", true), part(CITY, "Post", true)],
      [part(MESS, "Bridge")],
    ],
    volumes: [900_000, 1_000],
    game: [
      {
        object: { plugin: GAME, localId: 0x4242 },
        name: "BridgeWood",
        winner: MESS,
        changed: [false, true],
        reliedOn: [true, false],
        keep: [keep("BridgeStone"), null],
        original: keep("BridgeStone"),
        now: [0, 0, 0],
      },
    ],
  };
})();

const clusters: Cluster[] = [
  // Hard: no side is clear. Four places, one pair, around Whiterun.
  place("hard-1", [ROADS, CITY]),
  place("hard-2", [ROADS, CITY]),
  place("hard-3", [ROADS, CITY]),
  place("hard-4", [ROADS, CITY]),
  // Clear: the scan suggests the first plugin's copies away.
  place("clear-1", [MESS, CITY], { clear: true }),
  place("clear-2", [MESS, CITY], { clear: true }),
  // A passage where the wooden bridge stands in the way of the walkway.
  place("bridge", [CITY, MESS], { passage: bridgePassage, clear: true }),
];

const conflict = (navmesh: string, winner: string): PathConflict => ({
  navmesh,
  place: navmesh.slice(-4),
  location: { type: "exterior", world: "Tamriel", x: 0, y: 0 },
  winner,
  losers: [GAME],
  doorsCutOff: 0,
  finding: "f-paths",
  findings: ["f-paths"],
  state: { type: "broken", loser: GAME, lost: [] },
  repairable: true,
});

const unlaid = (name: string, plugin: string, area: number) => ({
  place: name,
  location: { type: "interior" as const, cell: name },
  plugin,
  objects: [{ plugin: plugin.toLowerCase(), localId: 0x900 }],
  blocked: 1,
  blockedSquareMetres: area,
  groundSquareMetres: 0,
  triangles: [],
  finding: `f-unlaid-${name}`,
});

const trouble = (id: string, name: string, grade: string, score: number) => ({
  mod: { id, name, source: "vortex" },
  grade,
  score,
});

const report = {
  mods: [],
  loadOrder: [
    { name: ROADS, provider: { id: "lux", name: "Lux Via" } },
    { name: CITY, provider: { id: "jk", name: "JK's Whiterun" } },
    { name: MESS, provider: { id: "mess", name: "Mess Mod" } },
  ],
  switchedOffPlugins: [],
  findings: [],
  trouble: {
    mods: [
      trouble("mess", "Mess Mod", "severe", 90),
      trouble("noisy", "Noisy Mod", "notable", 40),
      trouble("fine", "Fine Mod", "fine", 1),
    ],
    pairs: [],
  },
  map: { worlds: WORLDS, passages: [], spots: [] },
  // Two meshes the earlier version brings back (one of them Mess Mod's) ...
  pathConflicts: [conflict("skyrim.esm:00000A01", CITY), conflict("skyrim.esm:00000A02", MESS)],
  // ... and three places without paths, one for each tier of the generator.
  unlaidPaths: [
    unlaid("GoodFarm", "Farm.esp", 300),
    unlaid("OkayCellar", "Cellar.esp", 200),
    unlaid("RoughYard", "Yard.esp", 100),
  ],
} as unknown as RenderedReport;

const offer = (navmesh: string, kind: PathRepairOffer["kind"]): PathRepairOffer => ({
  kind,
  places: [{ navmesh, place: navmesh.slice(-4), location: { type: "interior", cell: "x" } }],
  safety: { type: "safe" },
  restores: [],
  stillLost: [],
  writes: [navmesh],
  decision: { key: `pathfix:${navmesh}`, value: JSON.stringify({ navmesh, loser: GAME }) },
});

const check = (build: { plugin: string }, tier: "good" | "okay" | "experimental"): PathBuildCheck =>
  ({
    build,
    takenOut: tier === "good" ? 0 : 2,
    laid: 20,
    laidSquareMetres: 30,
    joined: tier === "good" ? 0 : 1,
    newMeshes: tier === "good" ? 2 : 0,
    navmeshes: [`new:${build.plugin}`],
    lost: [],
    reached: [],
    addedTriangles: [],
    removedTriangles: [],
    quality: { tier, clearance: 90, coverage: 90, of: 1, reached: tier === "good" ? 1 : 0 },
  }) as unknown as PathBuildCheck;

const TIERS: Record<string, "good" | "okay" | "experimental"> = {
  "Farm.esp": "good",
  "Cellar.esp": "okay",
  "Yard.esp": "experimental",
};

const asked: string[] = [];
const api = {
  safePathRepairs: async (conflicts: PathConflict[]) => ({
    checks: [],
    offers: conflicts.map((each) =>
      offer(each.navmesh, each.winner === MESS ? "take-back" : "graft"),
    ),
  }),
  pathBuild: async (build: { plugin: string }) => {
    asked.push(build.plugin);
    return check(build, TIERS[build.plugin] ?? "experimental");
  },
} as unknown as Api;

/** `takeEverySuggestion` without the game: the real rule on the real parts. */
const take: TakeAll = async (_api, input) => {
  const places = input.clusters
    .filter((cluster) => cluster.spots.some(({ item }) => item.state === "open"))
    .map((cluster) => {
      const measured = input.survey.get(cluster.key);
      const side =
        input.keep === undefined
          ? (placeSuggestion(cluster, measured)?.side ?? null)
          : input.keep(cluster);
      const parts = partsOfPlace(cluster, measured);
      return {
        key: cluster.key,
        plugins: cluster.plugins,
        spots: cluster.spots.map(({ key, item }) => ({ key, spot: item.spot })),
        keep: side,
        parts: [parts[0].map((each) => each.id), parts[1].map((each) => each.id)] as [
          never[],
          never[],
        ],
        facts: { tie: () => undefined, hideable: () => undefined, walked: () => false },
      };
    });
  input.onProgress?.(0, places.length);
  input.onProgress?.(places.length, places.length);
  return takeSuggestions({ choices: input.choices, places: places as never });
};

/** The open places given the choices: a place whose spot has a choice counts as decided. */
const clustersOf = (choices: PatchChoices): Cluster[] =>
  clusters.map(
    (cluster) =>
      ({
        ...cluster,
        spots: cluster.spots.map((each) => ({
          ...each,
          item: {
            ...each.item,
            state:
              spotKey(each.item.spot as never) !== null &&
              Object.keys(choices).includes(spotKey(each.item.spot as never) as string)
                ? "decided"
                : "open",
          },
        })),
      }) as unknown as Cluster,
  );

const survey = new Map();

test("a generated result is taken at tier good, asked about at okay, never at experimental", () => {
  assert.equal(takesFor("good", 0), "take");
  assert.equal(takesFor("good", 1), "ask");
  assert.equal(takesFor("okay", 0), "ask");
  assert.equal(takesFor("experimental", 0), "never");
  assert.equal(takesFor(null, 0), "never");
});

test("every broken or unlaid place gets a proposal with its tier and new meshes", async () => {
  checkPathsInBackground(api, report);
  const found = await api.safePathRepairs((report.pathConflicts ?? []) as PathConflict[]);
  const proposals = await proposalsFor(api, report, found);
  const byPlace = new Map(proposals.map((each) => [each.place, each]));
  assert.equal(byPlace.get("0A01")?.takes, "take");
  assert.equal(byPlace.get("0A01")?.tier, null);
  assert.equal(byPlace.get("GoodFarm")?.tier, "good");
  assert.equal(byPlace.get("GoodFarm")?.newMeshes, 2);
  assert.equal(byPlace.get("GoodFarm")?.takes, "take");
  assert.equal(byPlace.get("OkayCellar")?.takes, "ask");
  assert.equal(byPlace.get("RoughYard")?.takes, "never");
  assert.equal(byPlace.get("RoughYard")?.offer.safety.type, "look-first");
});

test("a region regenerator that is absent changes nothing; one that is set is asked for places without a safe repair", async () => {
  const { regionRegeneration } = await import("../src/region-regeneration.ts");
  const refusing = {
    ...report,
    pathConflicts: [conflict("skyrim.esm:00000B01", CITY)],
  } as RenderedReport;
  const none = await proposalsFor(api, refusing, { checks: [], offers: [] });
  assert.ok(!none.some((each) => each.kind === "regenerate"));
  regionRegeneration.current = {
    regenerate: async (_api, region) => ({
      decision: { key: `pathbuild:${region.navmesh}`, value: "{}" },
      writes: [region.navmesh],
      newMeshes: 1,
      lost: [],
      quality: { tier: "good", clearance: 95, coverage: 95, of: 1, reached: 1 },
    }),
  };
  try {
    const found = await proposalsFor(api, refusing, { checks: [], offers: [] });
    const regenerated = found.find((each) => each.kind === "regenerate");
    assert.equal(regenerated?.tier, "good");
    assert.equal(regenerated?.takes, "take");
    assert.equal(regenerated?.newMeshes, 1);
  } finally {
    regionRegeneration.current = undefined;
  }
});

test("a run asks at most ten questions and answers become rules, slimming and paths", async () => {
  const groups = pairAreas(clustersOf({}), WORLDS, modOf);
  const found = await api.safePathRepairs((report.pathConflicts ?? []) as PathConflict[]);
  const proposals = await proposalsFor(api, report, found);
  const questions = planQuestions({
    report,
    groups,
    hits: [],
    survey,
    clusters: clustersOf({}),
    apart: [],
    proposals,
    choices: {},
  });
  const kinds = questions.map((each) => each.kind);
  // The severe and the notable mod, the one hard pair, the okay cellar.
  assert.deepEqual(kinds, ["mod", "mod", "pair", "navmesh"]);
  assert.ok(questions.length <= MAX_QUESTIONS);
  const pair = questions.find((each) => each.kind === "pair") as Extract<
    AutoQuestion,
    { kind: "pair" }
  >;
  assert.equal(pair.hard, 4);
  const mess = questions.find((each) => each.id === "mod:mess") as AutoQuestion;
  const cellar = questions.find((each) => each.kind === "navmesh") as AutoQuestion;

  const applied = await applyAnswers(api, {
    report,
    questions,
    answers: {
      [mess.id]: "slim",
      "mod:noisy": "remove",
      [pair.id]: "prefer:Lux Via",
      [cellar.id]: "yes",
    },
    choices: {},
    clusters: clustersOf({}),
    survey,
    takeEvery: take as never,
  });
  assert.deepEqual(applied.counts, {
    removed: 1,
    slimmed: 1,
    rules: 1,
    restored: 0,
    moved: 0,
    paths: 1,
  });
  assert.equal(applied.removes[0]?.name, "Noisy Mod");
  assert.equal(applied.rules[0]?.prefer, "Lux Via");
  // Slimming Mess Mod hid its objects where it meets others and took its paths back.
  assert.ok(Object.keys(applied.choices).some((key) => key.startsWith("object:")));
  assert.ok(applied.choices["pathfix:skyrim.esm:00000A02"] !== undefined);
  // The okay cellar was built because the user said yes.
  assert.ok(Object.keys(applied.choices).some((key) => key.startsWith("pathbuild:cellar.esp")));
});

test("a setup of hundreds of pairs and mods still asks ten questions at most", () => {
  const many = Array.from({ length: 40 }, (_, index) => {
    const group = {
      key: `Mod ${index}|Other ${index}|inside`,
      mods: [`Mod ${index}`, `Other ${index}`],
      area: { key: "inside", near: null, world: null },
      places: [place(`p${index}a`, [ROADS, CITY]), place(`p${index}b`, [ROADS, CITY])],
      passages: 0,
      spots: 2,
    };
    return group as unknown as PairArea;
  });
  const troubles = Array.from({ length: 30 }, (_, index) =>
    trouble(`m${index}`, `Troublemaker ${index}`, "severe", index),
  );
  const questions = planQuestions({
    report: { ...report, trouble: { mods: troubles, pairs: [] } } as unknown as RenderedReport,
    groups: many,
    hits: [],
    survey,
    clusters: [],
    apart: [],
    proposals: [],
    choices: {},
  });
  assert.equal(questions.length, MAX_QUESTIONS);
  // The pairs take room the mods do not use up.
  assert.equal(questions.filter((each) => each.kind === "mod").length, 3);
  assert.equal(questions.filter((each) => each.kind === "pair").length, 7);
  // Questions the user answered before are not asked again.
  const again = planQuestions({
    report,
    groups: [],
    hits: [],
    survey,
    clusters: [],
    apart: [],
    proposals: [],
    choices: {},
    answered: new Set(["mod:mess"]),
  });
  assert.ok(!again.some((each) => each.id === "mod:mess"));
});

test("the places step applies the rules, the clear suggestions and the game's version, and the journal takes it back", async () => {
  const group = pairAreas(clustersOf({}), WORLDS, modOf).find((each) => each.places.length === 4);
  assert.ok(group !== undefined);
  const rules =
    withRule({ patches: [], pairRules: [] } as unknown as PatchBook, ruleOf(group, "Lux Via"))
      .pairRules ?? [];
  const progress: string[] = [];
  const before: PatchChoices = { keepme: "yes" };
  const done = await decidePlaces(api, take, {
    report,
    choices: before,
    rules,
    clustersOf: clustersOf as never,
    survey,
    modOf,
    onProgress: (finished, total, byRules) =>
      progress.push(`${byRules ? "rules" : "all"} ${finished}/${total}`),
  });
  // The rule decided the four hard places by Lux Via; the rest went by suggestion.
  assert.deepEqual(hitsOf(rules, pairAreas(clustersOf(before), WORLDS, modOf)).length, 1);
  assert.equal(done.byRules?.places, 4);
  assert.equal(done.taken, 3);
  assert.equal(done.left, 0);
  assert.ok(progress.some((line) => line.startsWith("rules ")));
  assert.ok(progress.some((line) => line.startsWith("all ")));
  // Kept the side of the walkway: the swapped bridge of the game comes back.
  assert.equal(done.restored, 1);
  const back = restoresOf(done.choices).get(matchKey({ plugin: GAME, localId: 0x4242 }));
  assert.equal(back?.restore.name, "BridgeStone");
  assert.equal(back?.restore.from, GAME);
  assert.equal(done.choices.keepme, "yes");

  // The journal of the run takes it back, keeping what the user changed since.
  const diff = decisionsDiff(before, done.choices);
  assert.ok(diff.length > 4);
  const book = {
    patches: [{ id: "p", name: "patch", decisions: { ...done.choices, later: "mine" } }],
    active: "p",
  } as unknown as PatchBook;
  const run = { id: "r", at: 0, patch: "p", decisions: diff, requests: [], undone: false } as never;
  const undone = undoDecisions(book, run);
  const left = undone.book.patches[0]?.decisions ?? {};
  assert.deepEqual(Object.keys(left).sort(), ["keepme", "later"]);
});

test("the hook decides the game's version only where the kept mod stands on a swapped object", () => {
  const passage = bridgePassage as never;
  assert.equal(automaticHooks.gameVersion?.(passage, 0).length, 1);
  // The other side is kept: its own bridge stays, nothing comes back.
  assert.equal(automaticHooks.gameVersion?.(passage, 1).length, 0);
  // A version that switches the object off is never taken without a question.
  const off = {
    ...bridgePassage,
    game: bridgePassage.game.map((game) => ({
      ...game,
      keep: [{ ...(game.keep[0] as object), off: true }, null],
    })),
  } as never;
  assert.equal(automaticHooks.gameVersion?.(off, 0).length, 0);
});

test("repair all safe keeps the repairs and the generated paths rated good, not the others", async () => {
  const fresh = { ...report } as RenderedReport;
  const { choices, kept } = await repairAllSafeAndGood(api, fresh, {});
  const keys = Object.keys(choices);
  assert.ok(
    keys.includes("pathfix:skyrim.esm:00000a01") || keys.includes("pathfix:skyrim.esm:00000A01"),
  );
  assert.ok(keys.some((key) => key.startsWith("pathbuild:farm.esp")));
  assert.ok(!keys.some((key) => key.startsWith("pathbuild:cellar.esp")));
  assert.ok(!keys.some((key) => key.startsWith("pathbuild:yard.esp")));
  assert.equal(kept.length, 3);
  // What was left to ask about is still undecided.
  const proposals = await (await import("../src/navmesh-automation.ts")).proposeInBackground(
    api,
    fresh,
  );
  assert.deepEqual(
    undecidedOf(proposals, choices, "ask").map((each) => each.place),
    ["OkayCellar"],
  );
  void hiddenKeysOf;
});

test("an apart answer also keeps both at the spots of the objects it moved", () => {
  const cluster = clustersOf({})[0];
  assert.ok(cluster !== undefined);
  const spot = cluster.spots[0]?.item.spot;
  const object = spot?.parts?.[0]?.object;
  assert.ok(spot !== undefined && object !== undefined);
  const key = spotKey(spot);
  assert.ok(key !== null);
  const moved = keepBothAtMoved({}, [cluster], [{ object, move: { dx: 1, dy: 0, dz: 0 } }]);
  assert.equal(moved[key], null);
  assert.ok(key in moved);
  // Nothing moved, nothing decided.
  assert.deepEqual(keepBothAtMoved({}, [cluster], [{ object, move: null }]), {});
});

test("a duel whose files are identical is not picked when no side wins now", async () => {
  const mod = (id: string) => ({ source: "vortex", id, name: id });
  const make = (winning: number | null): RenderedDuel =>
    ({
      duel: {
        id: "duel:ab",
        findings: [],
        resolutions: [],
        sides: [
          { name: "A", mod: mod("a") },
          { name: "B", mod: mod("b") },
        ],
        topics: [{ topic: "files", count: 1, winning }],
        files: [{ path: "scripts/a.pex", topic: "files" }],
      },
    }) as unknown as RenderedDuel;
  const same = async () => [
    {
      path: "scripts/a.pex",
      versions: [
        { archive: null, provider: mod("a"), size: 1, staged: false },
        { archive: null, provider: mod("b"), size: 1, staged: false, sameAs: 0 },
      ],
    },
  ];
  const item = { id: "duel:ab", label: "A ⟷ B", why: "taste", step: "files" } as const;
  const unknown = await bytePicks(same as never, [make(null)], [item]);
  assert.equal(unknown.picks.length, 0);
  assert.equal(unknown.left.length, 1);
  const known = await bytePicks(same as never, [make(1)], [item]);
  assert.deepEqual(
    known.picks.map((pick) => pick.side),
    [1],
  );
});

test("an answer that is neither both nor a named mod makes no pair rule", async () => {
  const api = {} as never;
  const group = {
    key: "Lux Via|JK's Whiterun|inside",
    mods: ["Lux Via", "JK's Whiterun"],
    area: { key: "inside", near: null, world: null },
    places: [],
    passages: 0,
    spots: 0,
  };
  const question = { id: "pair:odd", kind: "pair", group } as unknown as AutoQuestion;
  const run = (answer: string) =>
    applyAnswers(api, {
      report: { loadOrder: [], mods: [] } as unknown as RenderedReport,
      questions: [question],
      answers: { [question.id]: answer },
      choices: {},
      clusters: [],
      survey: new Map(),
      takeEvery: (() => Promise.reject(new Error("unused"))) as never,
    });
  assert.equal((await run("nonsense")).rules.length, 0);
  assert.equal((await run("prefer:")).rules.length, 0);
  assert.equal((await run("later")).rules.length, 0);
  assert.equal((await run("both")).rules.length, 1);
  assert.equal((await run("prefer:Lux Via")).rules[0]?.prefer, "Lux Via");
});
