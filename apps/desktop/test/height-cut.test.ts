// Tests of the rules of the height cut of the room views.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  clampMetres,
  cutHeight,
  cutSpan,
  isCutAway,
  keyMetres,
  metresLabel,
  metresToUnits,
  NO_CUT,
  pickMetres,
  shaderCut,
  startMetres,
  unitsToMetres,
  wheelMetres,
} from "../src/height-cut.ts";

test("metres and units are 70 to one and back", () => {
  assert.equal(metresToUnits(2), 140);
  assert.equal(unitsToMetres(350), 5);
  assert.equal(unitsToMetres(metresToUnits(3.5)), 3.5);
});

test("the slider spans whole metres, at least one", () => {
  assert.equal(cutSpan(0, 700), 10);
  assert.equal(cutSpan(0, 701), 11);
  assert.equal(cutSpan(-70, 0), 1);
  assert.equal(cutSpan(100, 100), 1);
  assert.equal(cutSpan(100, 50), 1);
  assert.equal(cutSpan(Number.NaN, 50), 1);
});

test("the cut stays within the slider and starts just below the top", () => {
  assert.equal(clampMetres(-3, 10), 0);
  assert.equal(clampMetres(12, 10), 10);
  assert.equal(clampMetres(Number.NaN, 10), 10);
  assert.equal(startMetres(10), 9);
  assert.equal(startMetres(1), 0);
  assert.equal(cutHeight(3, -140), 70);
});

test("arrow keys step a metre, Shift five, Home the top, End the bottom", () => {
  assert.equal(keyMetres(4, 10, "ArrowUp", false), 5);
  assert.equal(keyMetres(4, 10, "ArrowDown", false), 3);
  assert.equal(keyMetres(4, 10, "ArrowUp", true), 9);
  assert.equal(keyMetres(4, 10, "ArrowDown", true), 0);
  assert.equal(keyMetres(9, 10, "ArrowUp", true), 10);
  assert.equal(keyMetres(4, 10, "Home", false), 10);
  assert.equal(keyMetres(4, 10, "End", false), 0);
  assert.equal(keyMetres(4, 10, "PageUp", false), 9);
  assert.equal(keyMetres(4, 10, "a", false), null);
});

test("the wheel steps up for a turn away and down for a turn toward", () => {
  assert.equal(wheelMetres(4, 10, -100, false), 5);
  assert.equal(wheelMetres(4, 10, 100, false), 3);
  assert.equal(wheelMetres(4, 10, 100, true), 0);
  assert.equal(wheelMetres(4, 10, 0, false), 4);
});

test("a pick sets the cut two and a half metres above the point", () => {
  // The lowest floor at -70 units; a point 140 units higher is 2 m up.
  assert.equal(pickMetres(70, -70, 20), 4.5);
  assert.equal(pickMetres(-70, -70, 20), 2.5);
  assert.equal(pickMetres(10000, -70, 20), 20);
  assert.equal(pickMetres(-5000, -70, 20), 0);
});

test("the cut is shown in metres with a decimal only where needed", () => {
  assert.equal(metresLabel(4), "4 m");
  assert.equal(metresLabel(4.5), "4.5 m");
  assert.equal(metresLabel(4.04), "4 m");
});

test("what is above the cut is left out of the hits", () => {
  assert.equal(isCutAway(101, 100), true);
  assert.equal(isCutAway(100, 100), false);
  assert.equal(isCutAway(1e6, null), false);
  assert.equal(shaderCut(null), NO_CUT);
  assert.equal(shaderCut(35), 35);
});

test("the ends of the band keep apart and within the slider", async () => {
  const { clampLower, clampUpper, MIN_GAP_METRES } = await import("../src/height-cut.ts");
  assert.equal(clampUpper(12, 0, 10), 10);
  assert.equal(clampUpper(-3, 0, 10), MIN_GAP_METRES);
  // The upper end does not go below the lower one.
  assert.equal(clampUpper(2, 4, 10), 4 + MIN_GAP_METRES);
  // The lower end stays below the upper one and at least at the bottom.
  assert.equal(clampLower(-1, 6, 10), 0);
  assert.equal(clampLower(9, 6, 10), 6 - MIN_GAP_METRES);
  assert.equal(clampLower(3, 6, 10), 3);
  assert.equal(clampLower(3, 0.2, 10), 0);
});

test("a pick sets the upper end as the cut, the lower end only where there is one", async () => {
  const { pickBand, PICK_ABOVE_METRES, PICK_BELOW_METRES } = await import("../src/height-cut.ts");
  // No lower end: as the cut alone.
  assert.deepEqual(pickBand(70 * 4, 0, 20, { lower: 0, upper: 20 }), {
    lower: 0,
    upper: 4 + PICK_ABOVE_METRES,
  });
  // A lower end moves with the level, a metre below the point.
  assert.deepEqual(pickBand(70 * 8, 0, 20, { lower: 2, upper: 20 }), {
    lower: 8 - PICK_BELOW_METRES,
    upper: 8 + PICK_ABOVE_METRES,
  });
  // A point at the bottom leaves the lower end at the bottom.
  assert.equal(pickBand(0, 0, 20, { lower: 2, upper: 20 }).lower, 0);
});

test("the band's slice is open where an end is not set", async () => {
  const { bandSlice } = await import("../src/height-cut.ts");
  assert.deepEqual(bandSlice({ lower: 0, upper: 5 }, 100, false), [
    Number.NEGATIVE_INFINITY,
    Number.POSITIVE_INFINITY,
  ]);
  assert.deepEqual(bandSlice({ lower: 2, upper: 5 }, 100, true), [100 + 140, 100 + 350]);
});

test("slices meet where both hold", async () => {
  const { intersect } = await import("../src/height-cut.ts");
  assert.equal(intersect(null, null), null);
  assert.deepEqual(intersect(null, [1, 5]), [1, 5]);
  assert.deepEqual(intersect([0, 4], null), [0, 4]);
  assert.deepEqual(intersect([0, 4], [2, 9]), [2, 4]);
});

test("the height range of corners and of two ranges", async () => {
  const { heightRangeOf, joinRanges } = await import("../src/height-cut.ts");
  assert.equal(heightRangeOf([]), null);
  assert.equal(heightRangeOf([undefined, new Float32Array(0)]), null);
  assert.deepEqual(
    heightRangeOf([new Float32Array([0, 0, 5, 1, 1, -3, 2, 2, 9]), undefined]),
    [-3, 9],
  );
  assert.deepEqual(heightRangeOf([[0, 0, Number.NaN, 0, 0, 2]]), [2, 2]);
  assert.deepEqual(joinRanges([0, 5], [-2, 3]), [-2, 5]);
  assert.deepEqual(joinRanges(null, [1, 2]), [1, 2]);
  assert.equal(joinRanges(null, null), null);
});
