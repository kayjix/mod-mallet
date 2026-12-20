import assert from "node:assert/strict";
import { test } from "node:test";
import { texturesOf, texturesToDelete, unusedTextures } from "../src/texture-use.ts";

test("only textures no kept block names are let go, each once", () => {
  assert.deepEqual(unusedTextures(["a", "b", "a", "c"], ["b"]), ["a", "c"]);
  assert.deepEqual(unusedTextures([], ["b"]), []);
});

test("a freed block lets go of the textures only it names, once they are made", () => {
  const made = { gpu: "a" };
  const other = { gpu: "b" };
  const textures = new Map<string, typeof made | "loading" | "missing">([
    ["only.dds", made],
    ["shared.dds", other],
    ["loading.dds", "loading"],
    ["missing.dds", "missing"],
  ]);
  const block = (...paths: string[]) => ({
    land: paths.map((texture) => ({ texture })),
    objects: "loading",
  });
  const freed = [block("only.dds", "shared.dds", "loading.dds", "missing.dds")];
  const kept = [block("shared.dds"), { land: "missing", objects: [{ texture: null }] }];
  assert.deepEqual(texturesToDelete(textures, freed, kept), [{ path: "only.dds", texture: made }]);
  // Nothing kept: the shared one goes too.
  assert.deepEqual(
    texturesToDelete(textures, freed, []).map((one) => one.path),
    ["only.dds", "shared.dds"],
  );
  assert.deepEqual(texturesOf(block("a.dds", "b.dds")), ["a.dds", "b.dds"]);
  assert.deepEqual(texturesOf({ land: "loading", objects: "missing" }), []);
});
