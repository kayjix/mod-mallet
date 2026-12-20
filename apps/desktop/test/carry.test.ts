import assert from "node:assert/strict";
import { test } from "node:test";
import {
  type Carryable,
  carriedKeys,
  levelTriangles,
  placedTriangles,
  Surfaces,
  type Triangle,
} from "../src/carry.ts";

/** A level square as two triangles. */
function slab(x0: number, y0: number, x1: number, y1: number, z: number): Triangle[] {
  return [
    [
      [x0, y0, z],
      [x1, y0, z],
      [x1, y1, z],
    ],
    [
      [x0, y0, z],
      [x1, y1, z],
      [x0, y1, z],
    ],
  ];
}

test("a chair on the moved deck comes along, one far above or beside stays", () => {
  const surfaces = new Surfaces();
  surfaces.add(slab(0, 0, 400, 200, 100), true);
  assert.equal(surfaces.carries([200, 100, 100], null, false), true);
  assert.equal(surfaces.carries([200, 100, 130], null, false), true);
  assert.equal(surfaces.carries([200, 100, 95], null, false), true);
  assert.equal(surfaces.carries([200, 100, 200], null, false), false);
  assert.equal(surfaces.carries([500, 100, 100], null, false), false);
  assert.equal(surfaces.carries([200, 100, 50], null, false), false);
});

test("a closer surface that stays wins, the land counts as one", () => {
  const surfaces = new Surfaces();
  surfaces.add(slab(0, 0, 400, 200, 100), true);
  surfaces.add(slab(300, 0, 600, 200, 112), false);
  assert.equal(surfaces.carries([100, 100, 112], null, false), true);
  assert.equal(surfaces.carries([350, 100, 112], null, false), false);
  const deck = new Surfaces();
  deck.add(slab(0, 0, 400, 200, 90), true);
  assert.equal(deck.carries([200, 100, 110], 100, false), false);
  assert.equal(deck.carries([200, 100, 110], -500, false), true);
});

test("a marker beside a wall stays, a steep wall carries nothing", () => {
  const surfaces = new Surfaces();
  surfaces.add(slab(0, 0, 400, 20, 300), true);
  assert.equal(surfaces.carries([200, 60, 0], 0, false), false);
  const wall = new Surfaces();
  wall.add(
    [
      [
        [0, 0, 0],
        [400, 0, 0],
        [400, 0, 300],
      ],
    ],
    true,
  );
  assert.equal(wall.carries([200, 0, 10], null, false), false);
});

test("a link decides only where nothing lies below", () => {
  const surfaces = new Surfaces();
  surfaces.add(slab(0, 0, 100, 100, 0), false);
  assert.equal(surfaces.carries([50, 50, 10], null, true), false);
  assert.equal(surfaces.carries([900, 900, 10], null, true), true);
  assert.equal(surfaces.carries([900, 900, 10], null, false), false);
});

test("the keys come out for the things on the group, never those of the group itself", () => {
  const surfaces = new Surfaces();
  surfaces.add(slab(0, 0, 400, 200, 100), true);
  const things: Carryable[] = [
    { key: "a", foot: [100, 100, 100], links: [] },
    { key: "b", foot: [900, 100, 100], links: [] },
    { key: "c", foot: [900, 100, 100], links: ["deck"] },
    { key: "deck", foot: [100, 100, 100], links: [] },
  ];
  assert.deepEqual(carriedKeys(things, new Set(["deck"]), surfaces, null), ["a", "c"]);
});

test("a model's level triangles are placed by its matrix", () => {
  const tops = levelTriangles([
    {
      positions: new Float32Array([0, 0, 0, 10, 0, 0, 10, 10, 0, 0, 0, 0, 10, 0, 0, 10, 0, 10]),
      indices: new Uint32Array([0, 1, 2, 3, 4, 5]),
    },
  ]);
  // The second triangle is a wall.
  assert.equal(tops.length, 9);
  const matrix = new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 100, 200, 300, 1]);
  const placed = placedTriangles(tops, matrix);
  assert.equal(placed.length, 1);
  assert.deepEqual(placed[0]?.[0], [100, 200, 300]);
});

test("any numbers give an answer", () => {
  const surfaces = new Surfaces();
  surfaces.add(
    [
      [
        [Number.NaN, 0, 0],
        [1e12, -1e12, 5],
        [0, 1e12, 5],
      ],
    ],
    true,
  );
  assert.equal(typeof surfaces.carries([Number.NaN, 0, 0], 0, true), "boolean");
});

test("a deck of two very wide triangles still carries", () => {
  const surfaces = new Surfaces();
  surfaces.add(slab(0, 0, 20_000, 20_000, 100), true);
  assert.equal(surfaces.carries([15_000, 3_000, 110], null, false), true);
  assert.equal(surfaces.carries([3_000, 15_000, 110], null, false), true);
  assert.equal(surfaces.carries([25_000, 3_000, 110], null, false), false);
});
