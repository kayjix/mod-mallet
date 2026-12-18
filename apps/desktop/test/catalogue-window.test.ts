import assert from "node:assert/strict";
import { test } from "node:test";
import { layoutOf, rowAt, scrollToShow, visibleRows } from "../src/catalogue-window.ts";

const layout = layoutOf([10, 20, 10, 10]);

test("rows are laid out one after the other", () => {
  assert.deepEqual([...layout.starts], [0, 10, 30, 40, 50]);
  assert.equal(layout.total, 50);
});

test("the row at an offset is the one that covers it", () => {
  assert.equal(rowAt(layout, 0), 0);
  assert.equal(rowAt(layout, 9), 0);
  assert.equal(rowAt(layout, 10), 1);
  assert.equal(rowAt(layout, 29), 1);
  assert.equal(rowAt(layout, 49), 3);
  assert.equal(rowAt(layout, 500), 4);
});

test("only the rows in view and the overscan are drawn", () => {
  assert.deepEqual(visibleRows(layout, 0, 10, 0), { start: 0, end: 2 });
  assert.deepEqual(visibleRows(layout, 12, 10, 0), { start: 1, end: 2 });
  assert.deepEqual(visibleRows(layout, 12, 10, 1), { start: 0, end: 3 });
  assert.deepEqual(visibleRows(layout, 1000, 10, 2), { start: 2, end: 4 });
});

test("an empty list draws nothing", () => {
  assert.deepEqual(visibleRows(layoutOf([]), 0, 100, 6), { start: 0, end: 0 });
});

test("a huge list draws a handful of rows", () => {
  const big = layoutOf(new Array(25000).fill(58));
  const { start, end } = visibleRows(big, 58 * 12000 + 5, 400, 6);
  assert.equal(start, 12000 - 6);
  assert.ok(end - start < 25);
});

test("a row in view needs no scrolling, one out of view is brought near the top", () => {
  assert.equal(scrollToShow(layout, 1, 0, 40), null);
  assert.equal(scrollToShow(layout, 3, 0, 40), 40 - 10);
  assert.equal(scrollToShow(layout, 0, 30, 20), 0);
  assert.equal(scrollToShow(layout, 9, 0, 40), null);
});

test("rows grow with the root font size and never shrink", async () => {
  const { rowScale, scaledHeight } = await import("../src/catalogue-window.ts");
  assert.equal(rowScale(16), 1);
  assert.equal(rowScale(12), 1);
  assert.equal(rowScale(20), 1.25);
  assert.equal(rowScale(100), 3);
  assert.equal(rowScale(Number.NaN), 1);
  assert.equal(rowScale(0), 1);
  assert.equal(scaledHeight(58, 1), 58);
  assert.equal(scaledHeight(58, 1.25), 73);
});
