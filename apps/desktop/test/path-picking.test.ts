// Tests of picking pieces of path in the 3D views (ADR 0095), with a
// made-up mesh: a square of two triangles. Run by
// `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { lookAt, multiply, perspective } from "../src/gl.ts";
import {
  countPieces,
  EDGE_SHARE,
  edgeEnds,
  edgeShareOnScreen,
  type PathMeshes,
  type PathPiece,
  pickPiece,
  pickPieces,
  pieceKey,
  rayAt,
  triangleCorners,
} from "../src/path-picking.ts";

const UNIT = 4096;

/** A square 4096 units wide at height 0: corners 0 (south-west), 1, 2 (north-east), 3; two triangles. */
const square: PathMeshes = {
  navmeshes: [
    {
      navmesh: "madeup.esp:1",
      vertices: [0, 0, 0, 4096, 0, 0, 4096, 4096, 0, 0, 4096, 0],
      triangles: [0, 1, 2, 0, 2, 3],
    },
  ],
};

/** Looking straight down from above the square's middle, in cells. */
const above = multiply(
  perspective(0.9, 1, 0.01, 100),
  lookAt([0.5, 0.5, 3], [0.5, 0.5, 0], [0, 1, 0]),
);

/** Where a point of the square (in cells) shows on the screen, -1 to 1. */
function screenOf(x: number, y: number): [number, number] {
  const m = above;
  const row = (index: number) =>
    (m[index] ?? 0) * x + (m[4 + index] ?? 0) * y + (m[12 + index] ?? 0);
  const w = row(3);
  return [row(0) / w, row(1) / w];
}

test("a click inside a triangle picks the triangle", () => {
  // Near the south-east corner's triangle, well inside it.
  const ray = rayAt(above, screenOf(0.7, 0.3));
  assert.ok(ray !== null);
  assert.deepEqual(pickPiece(square, ray, UNIT, 1), {
    navmesh: "madeup.esp:1",
    triangle: 0,
    edge: null,
  });
  const other = rayAt(above, screenOf(0.3, 0.7));
  assert.ok(other !== null);
  assert.equal(pickPiece(square, other, UNIT, 1)?.triangle, 1);
});

test("a click near an edge picks the edge, the same from either side", () => {
  // The diagonal from corner 0 to corner 2 is shared by both triangles.
  const fromFirst = rayAt(above, screenOf(0.52, 0.48));
  const fromSecond = rayAt(above, screenOf(0.48, 0.52));
  assert.ok(fromFirst !== null && fromSecond !== null);
  const one = pickPiece(square, fromFirst, UNIT, 1);
  const two = pickPiece(square, fromSecond, UNIT, 1);
  assert.deepEqual(one?.edge, [0, 2]);
  assert.deepEqual(two?.edge, [0, 2]);
  assert.ok(one !== null && two !== null);
  assert.equal(pieceKey(one), pieceKey(two));
  // The south edge, of corners 0 and 1.
  const south = rayAt(above, screenOf(0.6, 0.02));
  assert.ok(south !== null);
  assert.deepEqual(pickPiece(square, south, UNIT, 1)?.edge, [0, 1]);
});

test("a click beside the mesh picks nothing", () => {
  const ray = rayAt(above, screenOf(1.3, 0.5));
  assert.ok(ray !== null);
  assert.equal(pickPiece(square, ray, UNIT, 1), null);
});

test("pieces are picked like objects: alone, added, in or out", () => {
  const a: PathPiece = { navmesh: "m:1", triangle: 0, edge: null };
  const b: PathPiece = { navmesh: "m:1", triangle: 1, edge: null };
  const e: PathPiece = { navmesh: "m:1", triangle: 1, edge: [0, 2] };
  assert.deepEqual(pickPieces([a], b, "only"), [b]);
  assert.deepEqual(pickPieces([a], null, "only"), []);
  assert.deepEqual(pickPieces([a], null, "add"), [a]);
  assert.deepEqual(pickPieces([a], e, "add"), [a, e]);
  assert.deepEqual(pickPieces([a, e], { ...e, triangle: 0 }, "add"), [a, e]);
  assert.deepEqual(pickPieces([a, e], e, "toggle"), [a]);
  assert.deepEqual(pickPieces([a], b, "toggle"), [a, b]);
  assert.deepEqual(countPieces([a, b, e]), { triangles: 2, edges: 1 });
});

test("a picked piece's corners are read back for drawing", () => {
  assert.deepEqual(
    triangleCorners(square, "madeup.esp:1", 1),
    [0, 0, 0, 4096, 4096, 0, 0, 4096, 0],
  );
  assert.equal(triangleCorners(square, "madeup.esp:1", 2), null);
  assert.equal(triangleCorners(square, "other.esp:1", 0), null);
  assert.deepEqual(edgeEnds(square, "madeup.esp:1", [1, 2]), [4096, 0, 0, 4096, 4096, 0]);
  assert.equal(edgeEnds(square, "madeup.esp:1", [1, 9]), null);
});

test("the edge zone is a few pixels of the screen, never much of a small triangle", () => {
  const share = edgeShareOnScreen(above, [800, 800]);
  // The square's triangles seen from 3 cells above take much of the view: a thin zone.
  const big = share([
    [0, 0, 0],
    [1, 0, 0],
    [1, 1, 0],
  ]);
  assert.ok(big > 0 && big < 0.05, `${big}`);
  // A triangle a hundredth of that: at most the share's top.
  const small = share([
    [0, 0, 0],
    [0.01, 0, 0],
    [0.01, 0.01, 0],
  ]);
  assert.equal(small, EDGE_SHARE);
});

test("a triangle above the height cut is not picked", () => {
  const ray = rayAt(above, screenOf(0.7, 0.3));
  assert.ok(ray !== null);
  // The square lies at height 0 (a little lifted for drawing, not for the cut).
  assert.equal(pickPiece(square, ray, UNIT, 1, undefined, 100)?.triangle, 0);
  assert.equal(pickPiece(square, ray, UNIT, 1, undefined, 0)?.triangle, 0);
  assert.equal(pickPiece(square, ray, UNIT, 1, undefined, -1), null);
  assert.equal(pickPiece(square, ray, UNIT, 1, undefined, null)?.triangle, 0);
});
