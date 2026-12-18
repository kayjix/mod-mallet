// What the view draws once a place's paths were laid anew.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { PathBuildCheck } from "../src/generated/path-build-check";
import { relayDrawn } from "../src/relay-drawn.ts";

const texts = { legendRemoved: "taken out", legendAdded: "laid anew" };
type Triangle = PathBuildCheck["addedTriangles"][number];
const triangle = (x: number): Triangle => [
  [x, 0, 0],
  [x + 10, 0, 0],
  [x, 10, 0],
];
const check = (added: Triangle[], removed: Triangle[], refusal?: unknown): PathBuildCheck =>
  ({
    addedTriangles: added,
    removedTriangles: removed,
    refusal: refusal ?? null,
  }) as unknown as PathBuildCheck;

test("draws the new paths and what they replace, so they show in the view", () => {
  // Before, a place with a mod conflict laid its paths anew and the view drew nothing of it (0.13.2).
  const drawn = relayDrawn(check([triangle(0), triangle(20)], [triangle(100)]), texts);
  assert.ok(drawn !== null);
  assert.equal(drawn.overlay.added.length, 2);
  assert.equal(drawn.overlay.removed.length, 1);
  assert.deepEqual(
    drawn.entries.map((entry) => entry.kind),
    ["removed", "added"],
  );
});

test("looks at the middle of the new paths", () => {
  const drawn = relayDrawn(check([triangle(0)], []), texts);
  assert.deepEqual(drawn?.centre, [10 / 3, 10 / 3, 0]);
  assert.deepEqual(
    drawn?.entries.map((entry) => entry.kind),
    ["added"],
  );
});

test("draws the place as it is before a result and where it was refused", () => {
  assert.equal(relayDrawn(null, texts), null);
  assert.equal(relayDrawn(check([triangle(0)], [], { type: "nothing-to-do" }), texts), null);
});
