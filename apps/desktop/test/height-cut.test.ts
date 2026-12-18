// Tests of the rules of the height cut of the room views.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  clampMetres,
  cutHeight,
  cutSpan,
  hitsBelowCut,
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
  const hits = [{ z: 10 }, { z: 100 }, { z: 200 }];
  assert.equal(isCutAway(101, 100), true);
  assert.equal(isCutAway(100, 100), false);
  assert.equal(isCutAway(1e6, null), false);
  assert.deepEqual(
    hitsBelowCut(hits, (hit) => hit.z, 100),
    [{ z: 10 }, { z: 100 }],
  );
  assert.equal(hitsBelowCut(hits, (hit) => hit.z, null).length, 3);
  assert.equal(shaderCut(null), NO_CUT);
  assert.equal(shaderCut(35), 35);
});
