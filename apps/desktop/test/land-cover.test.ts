import assert from "node:assert/strict";
import { test } from "node:test";
import { completeRect } from "../src/land-cover.ts";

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
