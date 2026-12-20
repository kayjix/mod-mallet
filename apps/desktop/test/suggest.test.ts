import assert from "node:assert/strict";
import { test } from "node:test";
import type { MapPassage } from "../src/generated/rendered-report.ts";
import { suggestionOfPassage } from "../src/suggest.ts";

const parts = (count: number) =>
  Array.from({ length: count }, (_, index) => ({ name: `part ${index}` }));

function passage(volumes: [number, number], counts: [number, number]): MapPassage {
  return { parts: [parts(counts[0]), parts(counts[1])], volumes } as unknown as MapPassage;
}

test("no room measured on either side suggests nothing", () => {
  assert.equal(suggestionOfPassage(passage([0, 0], [1, 1])), null);
  assert.equal(suggestionOfPassage(passage([0, 0], [10, 1])), null);
});

test("a side with a lot more room than the other is suggested", () => {
  assert.equal(suggestionOfPassage(passage([1_000_000, 1000], [1, 1]))?.side, 0);
  assert.equal(suggestionOfPassage(passage([1000, 1_000_000], [1, 1]))?.side, 1);
});

test("room measured on one side only is not a clear keep", () => {
  assert.equal(suggestionOfPassage(passage([5000, 0], [1, 1]))?.side ?? null, null);
});
