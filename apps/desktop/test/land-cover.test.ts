import assert from "node:assert/strict";
import { test } from "node:test";
import { completeRect, holesBuffer, landCover, MAX_HOLES } from "../src/land-cover.ts";

const square = (side: number, without: [number, number][] = []) =>
  Array.from({ length: side * side }, (_, at) => ({
    x: at % side,
    y: Math.floor(at / side),
  })).filter((cell) => !without.some(([x, y]) => x === cell.x && y === cell.y));

test("a whole block is covered edge to edge", () => {
  assert.deepEqual(completeRect(square(3)), [0, 0, 3, 3]);
});

test("no cells cover nothing", () => {
  assert.equal(completeRect([]), null);
});

test("a missing cell is no hole: the cover stops short of it", () => {
  const rect = completeRect(square(5, [[2, 2]]));
  assert.ok(rect !== null);
  const [west, south, east, north] = rect;
  for (let x = west; x < east; x += 1) {
    for (let y = south; y < north; y += 1) {
      assert.ok(!(x === 2 && y === 2), "the missing cell lies inside the cover");
    }
  }
  assert.equal((east - west) * (north - south), 10);
});

test("a few missing cells stay holes inside the whole box; the rest is covered", () => {
  const cover = landCover(square(5, [[2, 2]]));
  assert.ok(cover !== null);
  assert.deepEqual(cover.rect, [0, 0, 5, 5]);
  assert.deepEqual(cover.holes, [[2, 2]]);
  assert.ok(cover.drawn({ x: 0, y: 4 }));
});

test("too many holes cut the cover short and the ground outside it is not drawn", () => {
  const missing: [number, number][] = [];
  for (let y = 0; y < 8; y += 1) {
    missing.push([3, y]);
    missing.push([4, y]);
    missing.push([5, y]);
    missing.push([6, y]);
    missing.push([7, y]);
  }
  const cover = landCover(square(10, missing));
  assert.ok(cover !== null);
  assert.deepEqual(cover.holes, []);
  const [west, south, east, north] = cover.rect;
  for (let x = 0; x < 10; x += 1) {
    for (let y = 0; y < 10; y += 1) {
      const inside = x >= west && x < east && y >= south && y < north;
      assert.equal(cover.drawn({ x, y }), inside);
    }
  }
});

test("the holes fill a padded buffer the shaders read", () => {
  const flat = holesBuffer([
    [1, 2],
    [3, 4],
  ]);
  assert.equal(flat.length, MAX_HOLES * 2);
  assert.deepEqual([...flat.slice(0, 4)], [1, 2, 3, 4]);
});
