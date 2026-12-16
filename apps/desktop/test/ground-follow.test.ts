// Tests of moved objects following the ground: the land is a made-up slope
// rising one unit for every ten to the east, with a lake in the west.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { AreaObject } from "../src/generated/area-objects.ts";
import {
  followGround,
  groundLift,
  type LandHeights,
  landHeightAt,
  lowestOf,
  withGround,
} from "../src/ground-follow.ts";
import type { Move } from "../src/moves.ts";

/** One cell: 10 per cent up to the east, from 0 at the west edge. */
const slope = (): LandHeights => {
  const heights = new Float32Array(33 * 33);
  for (let row = 0; row < 33; row += 1) {
    for (let column = 0; column < 33; column += 1) {
      heights[row * 33 + column] = column * 12.8;
    }
  }
  return new Map([["0.0", heights]]);
};

const object = (localId: number, position: [number, number, number]): AreaObject => ({
  id: { plugin: "Town.esp", localId },
  plugin: "Town.esp",
  model: "meshes/house.nif",
  name: null,
  position,
  rotation: [0, 0, 0],
  scale: 1,
});

const move = (dx: number, dy: number, dz = 0): Move => ({
  dx,
  dy,
  dz,
  rz: 0,
  at: [0, 0, 0],
  cell: null,
});

test("the height of the land is read between its points and unknown outside the cells", () => {
  const land = slope();
  assert.equal(landHeightAt(land, 0, 0), 0);
  assert.ok(Math.abs((landHeightAt(land, 1000, 700) ?? 0) - 100) < 0.01);
  assert.equal(landHeightAt(land, 5000, 0), null);
  assert.equal(landHeightAt(land, -10, 0), null);
});

test("what stands on a slope goes up with it", () => {
  const land = slope();
  const house = object(1, [1000, 1000, 100]);
  const ground = {
    heightAt: (x: number, y: number) => landHeightAt(land, x, y),
    // The house's floor is on the land.
    lowestOf: () => 100,
  };
  const changes = [{ object: house.id, move: move(500, 0) }];
  assert.ok(Math.abs(groundLift(changes, [house], () => null, ground) - 50) < 0.01);
  const lifted = withGround(changes, [house], () => null, ground);
  assert.equal(lifted[0]?.move.dz, 50);
  // Moving down the slope lowers it.
  const down = withGround([{ object: house.id, move: move(-500, 0) }], [house], () => null, ground);
  assert.equal(down[0]?.move.dz, -50);
});

test("what floats or hangs keeps its height", () => {
  const land = slope();
  const boat = object(2, [1000, 1000, 400]);
  const ground = {
    heightAt: (x: number, y: number) => landHeightAt(land, x, y),
    // Far above the land: on water or in the air.
    lowestOf: () => 400,
  };
  const changes = [{ object: boat.id, move: move(500, 0) }];
  assert.equal(
    groundLift(changes, [boat], () => null, ground),
    0,
  );
  assert.equal(
    withGround(changes, [boat], () => null, ground),
    changes,
  );
});

test("the group is lifted as one by what stands on the land, and a group never lifts by unknown land", () => {
  const land = slope();
  const hall = object(3, [1000, 1000, 100]);
  const lantern = object(4, [1000, 1000, 300]);
  const lowest = (o: AreaObject) => (o === hall ? 100 : 300);
  const ground = {
    heightAt: (x: number, y: number) => landHeightAt(land, x, y),
    lowestOf: lowest,
  };
  const changes = [
    { object: hall.id, move: move(500, 0) },
    { object: lantern.id, move: move(500, 0) },
  ];
  const lifted = withGround(changes, [hall, lantern], () => null, ground);
  assert.deepEqual(
    lifted.map(({ move: m }) => m.dz),
    [50, 50],
  );
  // Where the land is not known nothing follows.
  const blind = { ...ground, heightAt: () => null };
  assert.equal(
    withGround(changes, [hall, lantern], () => null, blind),
    changes,
  );
});

test("a move already made counts from where the object stands now", () => {
  const land = slope();
  const house = object(5, [1000, 1000, 100]);
  const ground = {
    heightAt: (x: number, y: number) => landHeightAt(land, x, y),
    lowestOf: () => 110,
  };
  // Decided: 200 east and 20 up. Moving 300 further adds only 30.
  const decided = move(200, 0, 20);
  const further = [{ object: house.id, move: move(500, 0, 20) }];
  const lifted = withGround(further, [house], () => decided, ground);
  assert.equal(lifted[0]?.move.dz, 50);
});

test("the lowest point of a box is the middle less the reach of its axes", () => {
  assert.equal(
    lowestOf({
      centre: [0, 0, 100],
      axes: [
        [1, 0, 0],
        [0, 1, 0],
        [0, 0, 1],
      ],
      half: [10, 10, 40],
    }),
    60,
  );
});

test("following the ground is on at first", () => {
  assert.equal(followGround.get(), true);
});

test("a boat afloat in shallow water keeps its height, a pier on piles follows the land", () => {
  const land = slope();
  // The land is 100 high at x = 1000; water lies 40 above it.
  const water = (x: number) => (x < 2000 ? 140 : null);
  const view = (lowest: number) => ({
    heightAt: (x: number, y: number) => landHeightAt(land, x, y),
    waterAt: water,
    lowestOf: () => lowest,
  });
  const boat = object(3, [1000, 1000, 130]);
  const changes = [{ object: boat.id, move: move(500, 0) }];
  // Its keel is within the 96 units above the land, yet it floats.
  assert.equal(
    groundLift(changes, [boat], () => null, view(125)),
    0,
  );
  // Piles that reach the seabed stand on the land under the water.
  assert.ok(Math.abs(groundLift(changes, [boat], () => null, view(100)) - 50) < 0.01);
  // Without water known, the old rule holds.
  assert.ok(
    Math.abs(groundLift(changes, [boat], () => null, { ...view(125), waterAt: undefined }) - 50) <
      0.01,
  );
  // Dry land above the water's cell is not afloat: water lower than the land.
  const dry = { ...view(100), waterAt: () => 60 };
  assert.ok(Math.abs(groundLift(changes, [boat], () => null, dry) - 50) < 0.01);
});
