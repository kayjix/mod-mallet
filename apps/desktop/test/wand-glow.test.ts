import assert from "node:assert/strict";
import { test } from "node:test";
import { cornersOf, glowGroups, glowSide } from "../src/wand-glow.ts";

test("a box has eight distinct corners at its half sizes", () => {
  const corners = cornersOf({
    centre: [10, 20, 30],
    axes: [
      [1, 0, 0],
      [0, 1, 0],
      [0, 0, 1],
    ],
    half: [1, 2, 3],
  });
  assert.equal(corners.length, 8);
  assert.equal(new Set(corners.map((c) => c.join())).size, 8);
  assert.deepEqual(corners[0], [9, 18, 27]);
  assert.deepEqual(corners[7], [11, 22, 33]);
});

test("R9 only the column whose knob was turned glows, never the other mod's", () => {
  const sides = [{ plugin: "A.esp" }, { plugin: "B.esp" }];
  const objects = (plugin: string) => (plugin === "a.esp" ? [1, 2] : [9]);
  assert.deepEqual(glowGroups(sides, objects, "a.esp"), [
    { at: 0, objects: [1, 2] },
    { at: 1, objects: [] },
  ]);
  assert.deepEqual(glowGroups(sides, objects, "b.esp"), [
    { at: 0, objects: [] },
    { at: 1, objects: [9] },
  ]);
  assert.deepEqual(
    glowGroups(sides, objects, null).map((group) => group.objects.length),
    [0, 0],
  );
});

test("R9 a level left over from elsewhere glows the first column that takes something", () => {
  const sides = [{ plugin: "A.esp" }, { plugin: "B.esp" }];
  const count = (plugin: string) => (plugin === "b.esp" ? 3 : 0);
  assert.equal(glowSide(null, sides, count), "b.esp");
  assert.equal(glowSide("a.esp", sides, count), "a.esp");
  assert.equal(glowSide("gone.esp", sides, count), "b.esp");
  assert.equal(
    glowSide(null, sides, () => 0),
    null,
  );
});
