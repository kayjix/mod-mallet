// Tests what the tools of paths (ADR 0098) make of the pieces picked in a
// 3D view (ADR 0095): edges named as the engine names them, the outline
// around picked edges for Fill, the cell an edit is made in, and the
// doors offered.
//
// Made up: one mesh, a square of two triangles 200 units wide.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { PathPiece } from "../src/path-picking.ts";
import {
  convexHull,
  doorsNear,
  edgeOf,
  locationOf,
  outlineOf,
  toolOf,
} from "../src/path-tool-picks.ts";

const paths = {
  navmeshes: [
    {
      navmesh: "skyrim.esm:000100",
      // (0,0) (200,0) (200,200) (0,200), at height 10.
      vertices: [0, 0, 10, 200, 0, 10, 200, 200, 10, 0, 200, 10],
      // 0 1 2 and 0 2 3.
      triangles: [0, 1, 2, 0, 2, 3],
    },
  ],
};

const edge = (triangle: number, a: number, b: number): PathPiece => ({
  navmesh: "skyrim.esm:000100",
  triangle,
  edge: [a, b],
});
const triangle = (number: number): PathPiece => ({
  navmesh: "skyrim.esm:000100",
  triangle: number,
  edge: null,
});

test("a picked edge is named by its triangle and which of its edges it is", () => {
  // Corners 1 and 2 are the second edge of triangle 0, whichever way round.
  assert.deepEqual(edgeOf(paths, edge(0, 1, 2)), {
    navmesh: "skyrim.esm:000100",
    triangle: 0,
    edge: 1,
  });
  assert.deepEqual(edgeOf(paths, edge(1, 0, 3))?.edge, 2);
  assert.equal(edgeOf(paths, edge(0, 1, 3)), null);
  assert.equal(edgeOf(paths, triangle(0)), null);
});

test("each tool says what it needs, or what it does", () => {
  const door = { plugin: "House.esp", localId: 0x800 };
  assert.equal(toolOf("connect", paths, [edge(0, 1, 2)], null), "pickEdges");
  assert.equal(toolOf("connect", paths, [], door), "pickEdgeOrDoor");
  assert.deepEqual(toolOf("connect", paths, [edge(0, 0, 1), edge(1, 2, 3)], null), {
    type: "connect",
    from: { navmesh: "skyrim.esm:000100", triangle: 0, edge: 0 },
    to: { type: "edge", edge: { navmesh: "skyrim.esm:000100", triangle: 1, edge: 1 } },
  });
  assert.deepEqual(toolOf("connect", paths, [edge(0, 1, 2)], door), {
    type: "connect",
    from: { navmesh: "skyrim.esm:000100", triangle: 0, edge: 1 },
    to: { type: "door", door },
  });
  assert.equal(toolOf("block", paths, [edge(0, 1, 2)], null), "pickTriangles");
  assert.deepEqual(toolOf("block", paths, [triangle(1), edge(0, 1, 2)], null), {
    type: "block",
    triangles: [{ navmesh: "skyrim.esm:000100", triangle: 1 }],
  });
  assert.equal(toolOf("door", paths, [], null), "chooseDoor");
  assert.deepEqual(toolOf("door", paths, [triangle(0)], door), {
    type: "attach-door",
    door,
    triangle: { navmesh: "skyrim.esm:000100", triangle: 0 },
  });
  assert.equal(toolOf("fill", paths, [edge(0, 1, 2)], null), "pickAround");
});

test("Fill covers the area around the picked edges", () => {
  const outline = outlineOf(paths, [edge(0, 0, 1), edge(1, 2, 3)]);
  assert.deepEqual(outline, [
    [0, 0, 10],
    [200, 0, 10],
    [200, 200, 10],
    [0, 200, 10],
  ]);
  // Points on a line enclose nothing.
  assert.deepEqual(
    convexHull([
      [0, 0, 0],
      [1, 1, 0],
      [2, 2, 0],
    ]),
    [],
  );
});

test("an edit outside is made in the cell of what is picked", () => {
  assert.deepEqual(locationOf("Tamriel", false, [-1, 4096, 0]), {
    type: "exterior",
    world: "Tamriel",
    x: -1,
    y: 1,
  });
  assert.deepEqual(locationOf("RiftenRatway01", true, null), {
    type: "interior",
    cell: "RiftenRatway01",
  });
  assert.equal(locationOf("Tamriel", false, null), null);
});

test("doors are offered nearest first, each once, within reach", () => {
  const door = (localId: number, x: number) => ({
    door: { plugin: "House.esp", localId },
    name: null,
    position: [x, 0, 0] as [number, number, number],
  });
  const offered = doorsNear([door(3, 900), door(1, 100), door(1, 100), door(2, 5000)], [0, 0, 0]);
  assert.deepEqual(
    offered.map((one) => one.door.localId),
    [1, 3],
  );
});
