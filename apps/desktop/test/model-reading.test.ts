import assert from "node:assert/strict";
import { test } from "node:test";
import { occupancy } from "../src/boxes.ts";
import { isLevel, levelTriangles, type Triangle } from "../src/carry.ts";

/** A model of rough pieces: level slabs, a tilted beam, a wall, a degenerate sliver. */
function model() {
  const corners: number[][] = [
    // Level deck.
    [0, 0, 0],
    [200, 0, 0],
    [200, 120, 0],
    [0, 120, 0],
    // A tilted beam.
    [10, 10, 5],
    [190, 20, 70],
    [190, 30, 75],
    // A wall.
    [0, 0, 0],
    [0, 120, 0],
    [0, 120, 90],
    // A sliver that has no area.
    [50, 50, 50],
    [60, 60, 60],
    [70, 70, 70],
  ];
  const positions = new Float32Array(corners.flat());
  const indices = new Uint32Array([0, 1, 2, 0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 3, 2, 99]);
  return [{ positions, indices }];
}

test("the cells a model takes are those its triangles pass through", () => {
  const shapes = model();
  const box: [number[], number[]] = [
    [0, 0, 0],
    [200, 120, 90],
  ];
  const cells = occupancy(box, shapes);
  // The deck lies on the lowest layer of cells and fills it.
  for (let x = 0; x < 6; x += 1) {
    for (let y = 0; y < 6; y += 1) {
      assert.equal(cells[(x * 6 + y) * 6], 1, `deck cell ${x},${y}`);
    }
  }
  // Nothing passes through the top layer at the far end of the deck.
  assert.equal(cells[(5 * 6 + 0) * 6 + 5], 0);
  // The wall at the west edge rises to the top at its tall end.
  assert.equal(cells[(0 * 6 + 5) * 6 + 5], 1);
});

test("the level triangles are those that are level enough to stand on", () => {
  const shapes = model();
  const found = levelTriangles(shapes);
  assert.equal(found.length % 9, 0);
  const own: Triangle[] = [];
  const { positions, indices } = shapes[0] ?? {
    positions: new Float32Array(),
    indices: new Uint32Array(),
  };
  for (let at = 0; at + 2 < indices.length; at += 3) {
    const corner = (which: number): [number, number, number] => {
      const index = (indices[at + which] ?? 0) * 3;
      return [positions[index] ?? 0, positions[index + 1] ?? 0, positions[index + 2] ?? 0];
    };
    const triangle: Triangle = [corner(0), corner(1), corner(2)];
    if (isLevel(triangle)) {
      own.push(triangle);
    }
  }
  assert.deepEqual(
    [...found],
    own.flatMap((triangle) => triangle.flat()),
  );
  // The two halves of the deck; the beam, wall and sliver are not level.
  assert.equal(own.length >= 2, true);
});

test("a triangle across the thin side of a flat box marks every cell it crosses", () => {
  // A box 100 wide and long but only 1 high; one triangle stands upright across its height.
  const positions = new Float32Array([0, 0, 0, 0, 0.8, 1, 0, 0.8, 0]);
  const indices = new Uint32Array([0, 1, 2]);
  const cells = occupancy(
    [
      [0, 0, 0],
      [100, 100, 1],
    ],
    [{ positions, indices }],
  );
  for (let z = 0; z < 6; z += 1) {
    assert.equal(cells[(0 * 6 + 0) * 6 + z], 1, `layer ${z}`);
  }
});
