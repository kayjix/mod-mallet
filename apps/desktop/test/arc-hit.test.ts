import assert from "node:assert/strict";
import { test } from "node:test";
import { type ArcLink, arcAt, layoutOf, shapeOf } from "../src/arc-hit.ts";

const layout = layoutOf(510, 96, true, 51);

test("the pointer on an arc finds it, away from it finds none", () => {
  // Plugins 10 and 30 are 10 pixels apart per step: their arc is 200 pixels wide.
  const arcs: ArcLink[] = [{ from: 10, to: 30, below: false }];
  const shape = shapeOf(layout, 10, 30, false);
  const top = { x: shape.left + shape.radius, y: shape.base - shape.tall };
  assert.equal(arcAt(layout, arcs, top.x, top.y), 0);
  assert.equal(arcAt(layout, arcs, top.x, top.y - 12), null);
  assert.equal(arcAt(layout, arcs, top.x, shape.base + 20), null);
});

test("of two arcs the nearer one is found, above and below apart", () => {
  const arcs: ArcLink[] = [
    { from: 10, to: 30, below: false },
    { from: 10, to: 20, below: false },
    { from: 10, to: 30, below: true },
  ];
  const inner = shapeOf(layout, 10, 20, false);
  assert.equal(arcAt(layout, arcs, inner.left + inner.radius, inner.base - inner.tall), 1);
  const lower = shapeOf(layout, 10, 30, true);
  assert.equal(arcAt(layout, arcs, lower.left + lower.radius, lower.base + lower.tall), 2);
});
