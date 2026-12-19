// Tests of the tiles under the score on the overview: which sort of problem a
// row of the forecast is, how rows of one sort come together, and what the
// two buttons of a tile do. Made-up rows only.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { ForecastRow } from "../src/forecast.ts";
import {
  fixNowScope,
  fixYourselfTarget,
  type TileKind,
  tileKindOf,
  tilesOf,
} from "../src/overview-tiles.ts";

function row(
  key: string,
  now: [number, number],
  after: [number, number],
  kind: ForecastRow["kind"] = "findings",
  title = `Title of ${key}`,
): ForecastRow {
  return {
    key,
    kind,
    title,
    now: { count: now[0], points: now[1] },
    after: { count: after[0], points: after[1] },
  };
}

test("a row is a sort of problem by the kind of finding, or by the spots it counts", () => {
  assert.equal(tileKindOf(row("broken|navmeshes.paths-broken", [1, 1], [1, 1])), "walking");
  assert.equal(tileKindOf(row("broken|navmeshes.door-cut-off", [1, 1], [1, 1])), "walking");
  assert.equal(
    tileKindOf(row("quality|navmeshes.objects-without-paths", [1, 1], [1, 1])),
    "unpathed",
  );
  assert.equal(tileKindOf(row("collisions|open", [1, 1], [1, 1], "open-spots")), "places");
  assert.equal(tileKindOf(row("collisions|waiting", [1, 1], [1, 1], "waiting-spots")), "unwritten");
  assert.equal(tileKindOf(row("broken|versions.master-updated", [1, 1], [1, 1])), "versions");
  assert.equal(tileKindOf(row("crash|crashes.in-dll", [1, 1], [1, 1])), "crashes");
  assert.equal(tileKindOf(row("quality|something.unheard-of", [1, 1], [1, 1])), "other");
});

test("rows of one sort make one tile, the heaviest tile first, with the long sentence of the heaviest row", () => {
  const tiles = tilesOf([
    row("broken|navmeshes.door-cut-off", [2, 3], [2, 3], "findings", "Doors are cut off"),
    row(
      "broken|navmeshes.paths-broken",
      [29, 12],
      [12, 8],
      "findings",
      "Characters cannot get there",
    ),
    row("quality|plugins.stray-in-data", [4, 1], [4, 1]),
  ]);
  assert.deepEqual(
    tiles.map((tile) => tile.kind),
    ["walking", "leftovers"],
  );
  const [walking] = tiles;
  assert.deepEqual(walking?.count, { now: 31, after: 14 });
  assert.equal(walking?.points.now, 15);
  assert.equal(walking?.points.after, 11);
  assert.equal(walking?.title, "Characters cannot get there");
});

test("a tile offers 'Fix it now' only where the click brings its count down", () => {
  const tiles = tilesOf([
    row("broken|navmeshes.paths-broken", [29, 12], [12, 8]),
    row("collisions|waiting", [1144, 11], [0, 0], "waiting-spots", ""),
    row("collisions|open", [5, 6], [5, 6], "open-spots", ""),
    row("quality|navmeshes.objects-without-paths", [99, 3], [99, 3]),
  ]);
  const scope = (kind: TileKind) => tiles.find((tile) => tile.kind === kind)?.scope;
  assert.equal(scope("walking"), "paths");
  assert.equal(scope("unwritten"), "patch");
  // Places the run can decide none of stay for the user; a sort with no automatic fix never offers one.
  assert.equal(scope("places"), null);
  assert.equal(scope("unpathed"), null);
});

test("every sort with an automatic fix has a run, and every sort a page to do it yourself", () => {
  const kinds: TileKind[] = [
    "walking",
    "unpathed",
    "stacked",
    "places",
    "unwritten",
    "files",
    "leftovers",
    "versions",
    "crashes",
    "missing",
    "models",
    "mods",
    "other",
  ];
  assert.deepEqual(
    kinds.filter((kind) => fixNowScope(kind) !== null),
    ["walking", "places", "unwritten", "files", "leftovers"],
  );
  assert.equal(fixYourselfTarget("walking"), "paths");
  assert.equal(fixYourselfTarget("places"), "collisions");
  assert.equal(fixYourselfTarget("files"), "assets");
  assert.equal(fixYourselfTarget("unwritten"), "patch");
  assert.equal(fixYourselfTarget("mods"), "mods");
  assert.equal(fixYourselfTarget("crashes"), "everything");
});

test("only as many tiles as asked for are made", () => {
  const rows = ["a", "b", "c", "d", "e", "f", "g"].map((word, at) =>
    row(`quality|${word}.x`, [1, 10 - at], [1, 10 - at]),
  );
  assert.equal(tilesOf(rows).length, 1);
  const kinds = [
    "navmeshes.paths-broken",
    "navmeshes.objects-without-paths",
    "navmeshes.paths-stacked",
    "assets.archive-over-archive",
    "plugins.stray-in-data",
    "plugins.master-missing",
    "meshes.texture-missing",
    "mods.collides-widely",
  ];
  const many = kinds.map((kind, at) => row(`quality|${kind}`, [1, 20 - at], [1, 20 - at]));
  assert.equal(tilesOf(many).length, 6);
  assert.equal(tilesOf(many, 3).length, 3);
});
