import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { MAP_HEIGHTS, mapMost } from "../src/review-map-size.ts";

describe("the height of the step's map", () => {
  test("is 330 at 1280x720 and the least in a small window", () => {
    assert.equal(mapMost(720), 330);
    assert.equal(mapMost(300), MAP_HEIGHTS.least);
  });
  test("grows with the window up to the most", () => {
    assert.equal(mapMost(800), 410);
    assert.equal(mapMost(1080), MAP_HEIGHTS.most);
    assert.equal(mapMost(4000), MAP_HEIGHTS.most);
  });
});
