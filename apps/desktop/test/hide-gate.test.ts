import assert from "node:assert/strict";
import { test } from "node:test";
import { hideHeldBack } from "../src/hide-gate.ts";

const known = { walks: false, ties: false };

test("nothing is held back when walks and ties are known", () => {
  assert.equal(hideHeldBack("side", known), null);
  assert.equal(hideHeldBack("around", known), null);
});

test("unknown walks hold back the keys, the menu entry and the hide-near button", () => {
  const unknown = { walks: true, ties: false };
  assert.equal(hideHeldBack("side", unknown), "walks");
  assert.equal(hideHeldBack("around", unknown), "walks");
});

test("unknown ties hold back only what hides what the wand takes", () => {
  const unknown = { walks: false, ties: true };
  assert.equal(hideHeldBack("side", unknown), null);
  assert.equal(hideHeldBack("around", unknown), "ties");
});

test("walks are named first when both are unknown", () => {
  const unknown = { walks: true, ties: true };
  assert.equal(hideHeldBack("around", unknown), "walks");
  assert.equal(hideHeldBack("side", unknown), "walks");
});
