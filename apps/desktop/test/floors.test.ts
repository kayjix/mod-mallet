// Tests of the floors of an interior, read from its paths: which heights
// make a floor, which floor a height is on, and what a floor shows.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  floorAt,
  floorCount,
  floorFocus,
  floorLevels,
  floorSlice,
  floorsOfPlace,
  type HeightSample,
  neighbour,
  samplesOfHeights,
  samplesOfOverlay,
  samplesOfPoints,
  samplesOfTriangles,
  unlaidFloors,
} from "../src/floors.ts";

/** A floor of ground at a height: many triangles of a square each. */
const ground = (z: number, weight = 1000, spread = 6): HeightSample[] =>
  Array.from({ length: 20 }, (_, i) => ({ z: z + (i % spread), weight }));

/** A stairway between two heights: a little ground at every height between. */
const stairs = (from: number, to: number): HeightSample[] =>
  Array.from({ length: Math.ceil((to - from) / 16) }, (_, i) => ({ z: from + i * 16, weight: 40 }));

test("a cell with one floor, or none, has nothing to choose from", () => {
  assert.equal(floorCount(floorLevels([])), 0);
  assert.equal(floorCount(floorLevels(ground(0))), 0);
  // A slope or a step is no floor of its own.
  assert.equal(floorCount(floorLevels([...ground(0), ...ground(100)])), 0);
});

test("two floors with stairs between them are two floors, not a slope", () => {
  const levels = floorLevels([...ground(0), ...stairs(0, 400), ...ground(400)]);
  assert.equal(floorCount(levels), 2);
  assert.ok((levels.from[0] ?? 1) <= 0);
  assert.ok(Math.abs((levels.from[1] ?? 0) - 384) <= 64);
});

test("three floors, the middle one small, are three floors", () => {
  const levels = floorLevels([
    ...ground(0),
    ...stairs(0, 300),
    ...ground(300, 400),
    ...stairs(300, 600),
    ...ground(600),
  ]);
  assert.equal(floorCount(levels), 3);
});

test("a height belongs to the floor it stands on, with room for what stands on it", () => {
  const levels = floorLevels([...ground(0), ...stairs(0, 400), ...ground(400)]);
  assert.equal(floorAt(levels, 0), 0);
  assert.equal(floorAt(levels, 60), 0);
  // A lamp hanging from the ceiling, a floor's height below the next ground.
  assert.equal(floorAt(levels, 250), 0);
  assert.equal(floorAt(levels, 400), 1);
  assert.equal(floorAt(levels, 460), 1);
  assert.equal(floorAt(levels, Number.NEGATIVE_INFINITY), 0);
});

test("a floor shows from its ground to the next floor's, with the stairs up", () => {
  const levels = floorLevels([...ground(0), ...stairs(0, 400), ...ground(400)]);
  const [low, high] = floorSlice(levels, 0);
  assert.equal(low, Number.NEGATIVE_INFINITY);
  assert.ok(high > 300 && high < 400);
  const [from, top] = floorSlice(levels, 1);
  assert.equal(from, high);
  assert.equal(top, Number.POSITIVE_INFINITY);
});

test("the slices of the floors leave no height out and none twice", () => {
  const levels = floorLevels([
    ...ground(-200),
    ...stairs(-200, 100),
    ...ground(100),
    ...stairs(100, 500),
    ...ground(500),
  ]);
  const count = floorCount(levels);
  assert.equal(count, 3);
  for (let z = -400; z < 900; z += 7) {
    const on = Array.from({ length: count }, (_, floor) => floor).filter((floor) => {
      const [low, high] = floorSlice(levels, floor);
      return z >= low && z < high;
    });
    assert.equal(on.length, 1, `height ${z}`);
  }
});

test("the camera looks just above the ground of a chosen floor", () => {
  const levels = floorLevels([...ground(0), ...stairs(0, 400), ...ground(400)]);
  assert.ok(floorFocus(levels, 1) > (levels.from[1] ?? 0));
  assert.equal(floorAt(levels, floorFocus(levels, 1)), 1);
  assert.equal(floorAt(levels, floorFocus(levels, 0)), 0);
});

test("one step up or down stays among the floors", () => {
  const levels = floorLevels([...ground(0), ...stairs(0, 400), ...ground(400)]);
  assert.equal(neighbour(levels, 0, -1), 0);
  assert.equal(neighbour(levels, 0, 1), 1);
  assert.equal(neighbour(levels, 1, 1), 1);
});

test("heights come from triangles, repairs and marks, and never from nonsense", () => {
  const square = [0, 0, 100, 100, 0, 100, 0, 100, 100];
  const samples = samplesOfTriangles([square, [Number.NaN, 0, 0, 1, 0, 0, 0, 1, 0], [1, 2, 3]]);
  assert.equal(samples.length, 1);
  assert.equal(samples[0]?.z, 100);
  assert.equal(samples[0]?.weight, 5000);
  assert.deepEqual(samplesOfPoints([[1, 2, 30, 4, 5, Number.NaN, 7, 8, 90]]), [
    { z: 30, weight: 1 },
    { z: 90, weight: 1 },
  ]);
  const overlay = {
    groups: [{ corners: new Float32Array(square) }],
    removed: [
      [
        [0, 0, 500],
        [10, 0, 500],
        [0, 10, 500],
      ],
    ],
    added: [],
  };
  assert.deepEqual(
    samplesOfOverlay(overlay).map((sample) => sample.z),
    [100, 500],
  );
  // Without triangles the marks say where ground is.
  assert.deepEqual(
    samplesOfOverlay({ removed: [], added: [], marks: [{ points: new Float32Array([0, 0, 7]) }] }),
    [{ z: 7, weight: 1 }],
  );
  assert.deepEqual(samplesOfOverlay(null), []);
});

test("T4 a small upper floor next to a big lower one is still a floor, a stairway alone is not", () => {
  // A hall of 20 units of ground and a gallery with a twentieth of it.
  const small = ground(400, 50);
  const levels = floorLevels([...ground(0), ...stairs(0, 400), ...small]);
  assert.equal(floorCount(levels), 2);
  // Stairs alone, spread over every height, make no floor.
  assert.equal(floorCount(floorLevels([...ground(0), ...stairs(0, 400)])), 0);
  // A scrap of ground that does not stand out is nothing.
  assert.equal(floorCount(floorLevels([...ground(0), ...ground(400, 1)])), 0);
});

test("T4 floors are counted from every net together, not from the one a display shows", () => {
  const lower = ground(0);
  const upper = ground(400, 500);
  // The net a repair lays lies on one floor; the mods' nets reach the upper one.
  assert.equal(floorCount(floorsOfPlace(lower, [])), 0);
  assert.equal(floorCount(floorsOfPlace([...lower, ...upper], [])), 2);
});

test("T4 where there are no paths at all, the objects say where the floors are", () => {
  const heights = [
    ...Array.from({ length: 30 }, (_, i) => 2 + (i % 5)),
    ...Array.from({ length: 30 }, (_, i) => 400 + (i % 5)),
  ];
  assert.equal(floorCount(floorsOfPlace([], samplesOfHeights(heights))), 2);
  // A few lamps and a chandelier do not make a floor.
  const lamps = [...heights.slice(0, 30), 380, 381, 382, 383];
  assert.equal(floorCount(floorsOfPlace([], samplesOfHeights(lamps))), 0);
  // Paths on one floor below, objects on two: the floors are still there.
  assert.equal(floorCount(floorsOfPlace(ground(0), samplesOfHeights(heights))), 2);
  // Paths on one floor and objects on one: nothing to choose.
  assert.equal(floorCount(floorsOfPlace(ground(0), samplesOfHeights(heights.slice(0, 30)))), 0);
  assert.equal(floorCount(floorsOfPlace([], samplesOfHeights([Number.NaN]))), 0);
});

test("a floor where paths were taken out and none laid is said, others are not", () => {
  const tri = (z: number, at = 0): [number, number, number][] => [
    [at, 0, z],
    [at + 64, 0, z],
    [at, 64, z],
  ];
  const floor = (z: number, count: number, from = 0) =>
    Array.from({ length: count }, (_, i) => tri(z, from + i * 70));
  const removed = [...floor(0, 20), ...floor(400, 20)];
  assert.deepEqual(unlaidFloors(removed, floor(0, 20)), [1]);
  assert.deepEqual(unlaidFloors(removed, [...floor(0, 20), ...floor(400, 20)]), []);
  assert.deepEqual(unlaidFloors(removed, []), [0, 1]);
  // Old paths on one floor: nothing to say where something was laid, the floor where nothing was.
  assert.deepEqual(unlaidFloors(floor(0, 20), floor(0, 5)), []);
  assert.deepEqual(unlaidFloors(floor(0, 20), []), [0]);
});

test("a small upper net next to a big one is a floor, a stairway is not", () => {
  // The 30 to 236 split of a mod net over a big lower one.
  const big = ground(0, 236);
  const small = ground(400, 30);
  assert.equal(floorCount(floorsOfPlace([...big, ...small], [])), 2);
  assert.equal(floorCount(floorsOfPlace([...big, ...stairs(0, 400)], [])), 0);
});
