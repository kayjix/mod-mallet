import assert from "node:assert/strict";
import { test } from "node:test";
import { anchorsByKey, isLocked, readAnchorsAnswer } from "../src/anchor-lookup.ts";

const anchor = (plugin: string, localId: number, verdict: "locked" | "free" | "careful") => ({
  object: { plugin, localId },
  verdict,
  reasons: [],
});
const object = (plugin: string, localId: number, anchored?: boolean) => ({
  id: { plugin, localId },
  anchored,
});

test("an answer belongs to its object whatever order the objects were asked in", () => {
  const found = anchorsByKey([anchor("A.esp", 1, "locked"), anchor("B.esp", 2, "free")]);
  assert.equal(isLocked(found, object("B.esp", 2)), false);
  assert.equal(isLocked(found, object("A.esp", 1)), true);
  // The plugin's case does not matter.
  assert.equal(isLocked(found, object("a.esp", 1)), true);
});

test("without an answer for an object, the scan's own flag stands in", () => {
  const found = anchorsByKey([anchor("A.esp", 1, "free")]);
  assert.equal(isLocked(found, object("C.esp", 3, true)), true);
  assert.equal(isLocked(found, object("C.esp", 3, false)), false);
  assert.equal(isLocked(null, object("A.esp", 1, true)), true);
  assert.equal(isLocked(undefined, object("A.esp", 1)), false);
});

test("an answer without ties says which plugins could not be read", () => {
  const none = readAnchorsAnswer({ unknown: { why: "plugins-unreadable", plugins: ["A.esp"] } });
  assert.equal(none.anchors, null);
  assert.deepEqual(none.plugins, ["A.esp"]);
  assert.equal(readAnchorsAnswer(null).anchors, null);
  assert.deepEqual(readAnchorsAnswer({ anchors: [] }), { anchors: [], plugins: [] });
});
