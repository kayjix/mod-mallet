// Tests of the arithmetic behind the pager and the capped list.

import assert from "node:assert/strict";
import { test } from "node:test";
import { capped, pageOfIndex, pageSlice } from "../src/ui/paging.ts";

test("a page is cut out of a list and kept inside it", () => {
  assert.deepEqual(pageSlice(57, 0, 20), { page: 0, pages: 3, start: 0, end: 20 });
  assert.deepEqual(pageSlice(57, 2, 20), { page: 2, pages: 3, start: 40, end: 57 });
  // A page beyond the end, or before the start, is the nearest one.
  assert.equal(pageSlice(57, 9, 20).page, 2);
  assert.equal(pageSlice(57, -3, 20).page, 0);
});

test("an empty list has one empty page", () => {
  assert.deepEqual(pageSlice(0, 0, 20), { page: 0, pages: 1, start: 0, end: 0 });
  assert.deepEqual(pageSlice(0, 5, 0), { page: 0, pages: 1, start: 0, end: 0 });
});

test("the page of an item opens a list at it", () => {
  assert.equal(pageOfIndex(0, 20), 0);
  assert.equal(pageOfIndex(19, 20), 0);
  assert.equal(pageOfIndex(20, 20), 1);
  assert.equal(pageOfIndex(-1, 20), 0);
});

test("a capped list says how many it leaves out", () => {
  const items = [1, 2, 3, 4, 5];
  assert.deepEqual(capped(items, false, 3), { shown: [1, 2, 3], left: 2 });
  assert.deepEqual(capped(items, true, 3), { shown: items, left: 0 });
  assert.deepEqual(capped(items, false, 5), { shown: items, left: 0 });
});
