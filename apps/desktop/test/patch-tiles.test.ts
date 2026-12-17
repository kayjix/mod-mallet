// Tests of which tiles the patch page shows and which one is chosen.

import assert from "node:assert/strict";
import { test } from "node:test";
import { chosenTile, rememberedTile, rememberTile, tilesOf } from "../src/patch-tiles.ts";

test("only tiles that hold something are shown, in the page's order, and the report always", () => {
  const tiles = tilesOf({ files: 2, collisions: 5, check: 1, other: 0 });
  assert.deepEqual(
    tiles.map((tile) => tile.id),
    ["collisions", "files", "check", "report"],
  );
  assert.deepEqual(
    tilesOf({}).map((tile) => tile.id),
    ["report"],
  );
});

test("the tile asked for is kept, else the first that holds something", () => {
  const tiles = tilesOf({ objects: 3, paths: 1 });
  assert.equal(chosenTile("paths", tiles), "paths");
  assert.equal(chosenTile("files", tiles), "objects");
  assert.equal(chosenTile(null, tiles), "objects");
  assert.equal(chosenTile("collisions", tilesOf({})), "report");
});

test("the choice is remembered for each patch", () => {
  assert.equal(rememberedTile("a"), null);
  rememberTile("a", "report");
  rememberTile("b", "files");
  assert.equal(rememberedTile("a"), "report");
  assert.equal(rememberedTile("b"), "files");
});

test("the written tile, once chosen after writing, is kept next to the check list", () => {
  const tiles = tilesOf({ check: 2, written: 1, objects: 1 });
  assert.equal(chosenTile("written", tiles), "written");
  // Without proofs the missing tile falls back to the first that holds something.
  assert.equal(chosenTile("written", tilesOf({ check: 2, objects: 1 })), "objects");
});
