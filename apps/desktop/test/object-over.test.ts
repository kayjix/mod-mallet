import assert from "node:assert/strict";
import { test } from "node:test";
import { objectOverOnPin } from "../src/object-over.ts";

test("a pin under the pointer clears the name and redraws a set highlight", () => {
  assert.deepEqual(objectOverOnPin("a.esp:12"), { key: null, name: null, redraw: true });
});

test("a pin without a highlight set needs no redraw, and the name is still dropped", () => {
  assert.deepEqual(objectOverOnPin(null), { key: null, name: null, redraw: false });
});
