// Tests of one question per pair of mods and area (ADR 0116), with a
// made-up map: two towns, a road mod and a city mod building around both,
// and a cave.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { RenderedReport } from "../src/generated/rendered-report";
import { areaOf, pairAreas, sideOfMod } from "../src/pair-areas.ts";
import type { Cluster } from "../src/review-clusters";

const ROADS = "Roads.esp";
const ROADS_PATCH = "Roads - Extra.esp";
const CITY = "City.esp";

const MODS: Record<string, string> = {
  [ROADS]: "Lux Via",
  [ROADS_PATCH]: "Lux Via",
  [CITY]: "JK's Whiterun",
};
const modOf = (plugin: string) => MODS[plugin] ?? plugin;

const marker = (name: string, kind: string, x: number, y: number) => ({
  name,
  kind,
  position: [x, y, 0],
  console: "",
  origin: "game",
});

const WORLDS = [
  {
    name: "Tamriel",
    children: ["WhiterunWorld"],
    markers: [
      marker("Whiterun", "city", 0, 0),
      marker("Riverwood", "town", 50_000, 0),
      marker("Bleak Falls Barrow", "nordic-ruin", 1_000, 0),
    ],
  },
] as unknown as RenderedReport["map"]["worlds"];

let next = 0;
function place(
  plugins: [string, string],
  at: [number, number],
  open = 1,
  where: "exterior" | "interior" = "exterior",
  passage = false,
): Cluster {
  next += 1;
  const location =
    where === "exterior"
      ? { type: "exterior", world: "Tamriel", x: 0, y: 0 }
      : { type: "interior", cell: "BleakFallsBarrow01" };
  return {
    key: `place-${next}`,
    plugins,
    kind: "overlap",
    centre: [at[0], at[1], 0],
    radius: 0,
    spots: Array.from({ length: Math.max(open, 1) }, (_, index) => ({
      key: `spot-${next}-${index}`,
      item: {
        spot: { location, finding: "f", parts: [] },
        finding: "f",
        kind: "overlap",
        state: index < open ? "open" : "decided",
      },
    })),
    passage: passage ? { passage: {}, keys: new Set() } : undefined,
  } as unknown as Cluster;
}

test("a place lies around the nearest city or town of its world, or inside", () => {
  // The ruin is nearer, but only cities and towns name an area.
  assert.equal(areaOf(place([ROADS, CITY], [2_000, 0]), WORLDS).near, "Whiterun");
  assert.equal(areaOf(place([ROADS, CITY], [45_000, 0]), WORLDS).near, "Riverwood");
  assert.equal(areaOf(place([ROADS, CITY], [0, 0], 1, "interior"), WORLDS).key, "inside");
});

test("open places are asked about once per pair of mods and area, the largest first", () => {
  const places = [
    place([ROADS, CITY], [1_000, 0], 2, "exterior", true),
    place([CITY, ROADS_PATCH], [3_000, 0], 1),
    place([ROADS, CITY], [49_000, 0], 1),
    place([ROADS, CITY], [0, 0], 0),
    // One mod's two plugins: no pair to ask about.
    place([ROADS, ROADS_PATCH], [0, 0], 1),
    place([ROADS, CITY], [0, 0], 1, "interior"),
  ];
  const groups = pairAreas(places, WORLDS, modOf);
  assert.deepEqual(
    groups.map((group) => [group.mods, group.area.near, group.places.length, group.spots]),
    [
      [["JK's Whiterun", "Lux Via"], "Whiterun", 2, 3],
      [["JK's Whiterun", "Lux Via"], null, 1, 1],
      [["JK's Whiterun", "Lux Via"], "Riverwood", 1, 1],
    ],
  );
  assert.equal(groups[0]?.passages, 1);
  // The place with the most spots first.
  assert.equal(groups[0]?.places[0]?.spots.length, 2);
});

test("an answer for a mod keeps the side of whichever of its plugins builds there", () => {
  assert.equal(sideOfMod(place([ROADS, CITY], [0, 0]), "Lux Via", modOf), 0);
  assert.equal(sideOfMod(place([CITY, ROADS_PATCH], [0, 0]), "lux via", modOf), 1);
  assert.equal(sideOfMod(place([CITY, "Other.esp"], [0, 0]), "Lux Via", modOf), null);
});
