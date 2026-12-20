import assert from "node:assert/strict";
import { test } from "node:test";
import { pluginsInKey } from "../src/switched-off.ts";

test("an empty plugin name is skipped and the search ends", () => {
  assert.deepEqual(pluginsInKey("a.esp+", ["", "a.esp"]), ["a.esp"]);
  assert.deepEqual(pluginsInKey("x", [""]), []);
});

test("a plugin named between the separators of a key is found", () => {
  assert.deepEqual(pluginsInKey("collision:a.esp+|b.esp", ["a.esp", "b.esp", "c.esp"]), [
    "a.esp",
    "b.esp",
  ]);
  assert.deepEqual(pluginsInKey("collision:aa.esp+b.esp", ["a.esp"]), []);
});
