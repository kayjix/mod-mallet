import assert from "node:assert/strict";
import { test } from "node:test";
import { unusedTextures } from "../src/texture-use.ts";

test("only textures no kept block names are let go, each once", () => {
  assert.deepEqual(unusedTextures(["a", "b", "a", "c"], ["b"]), ["a", "c"]);
  assert.deepEqual(unusedTextures([], ["b"]), []);
});
