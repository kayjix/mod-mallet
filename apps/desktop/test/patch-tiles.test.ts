// Tests of which tiles the patch page shows and which one is chosen.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  chosenTile,
  rememberedTile,
  rememberTile,
  type TileId,
  tilesFromStored,
  tilesOf,
  tilesToStored,
  wantedTile,
} from "../src/patch-tiles.ts";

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

test("only writing the archive shows the written tile at once, even where no proof was read", () => {
  // The page counts at least one for the written tile after a write (`Math.max(1, total)`),
  // so the tile it picks for the write-only path is always there.
  const afterWrite = tilesOf({ objects: 2, written: Math.max(1, 0) });
  assert.equal(chosenTile("written", afterWrite), "written");
  assert.deepEqual(
    afterWrite.map((tile) => tile.id),
    ["objects", "report", "written"],
  );
});

test("the page follows an entry it is asked to show, else the tile chosen last", () => {
  rememberTile("p1", "files");
  assert.equal(wantedTile("collisions", "p1"), "collisions");
  assert.equal(wantedTile(undefined, "p1"), "files");
  assert.equal(wantedTile(null, "unknown-patch"), null);
});

test("what was stored is read back, and what is unknown or broken is left out", () => {
  const found = tilesFromStored('{"a":"report","b":"nonsense","c":3}');
  assert.deepEqual([...found], [["a", "report"]]);
  assert.equal(tilesFromStored(null).size, 0);
  assert.equal(tilesFromStored("not json").size, 0);
  assert.equal(tilesFromStored("[1]").size, 0);
});

test("the tiles chosen are written so that the next start reads the same back", () => {
  const chosen = new Map<string, TileId>([
    ["p1", "report"],
    ["p2", "conflicts"],
  ]);
  assert.deepEqual([...tilesFromStored(tilesToStored(chosen))], [...chosen]);
  assert.equal(tilesToStored(new Map()), "{}");
});

test("a tile chosen is kept without a storage, as far as the window is open", () => {
  rememberTile("kept-patch", "report");
  assert.equal(rememberedTile("kept-patch"), "report");
});
