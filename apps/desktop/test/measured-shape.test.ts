import assert from "node:assert/strict";
import { test } from "node:test";
import { parseMeasured } from "../src/measured-shape.ts";

test("a list of places with their sections is accepted", () => {
  assert.deepEqual(parseMeasured('[["a",[]],["b",[]]]'), [
    ["a", []],
    ["b", []],
  ]);
});

test("anything else is refused, not cast", () => {
  assert.equal(parseMeasured("{}"), null);
  assert.equal(parseMeasured('[["a"]]'), null);
  assert.equal(parseMeasured("[[1,[]]]"), null);
  assert.equal(parseMeasured('[["a","x"]]'), null);
});
