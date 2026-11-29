// Tests the choices that build paths for things a mod placed without any
// (ADR 0118): kept as `pathbuild:<mod>|<place>` with the JSON of the build,
// taken back by removing the choice, and carried into the patch's plugin
// of paths in a fixed order.
//
// Made up: a wall of Busy Streets.esp in Tamriel 6,1 and a stage of
// Old Town.esp in the inn.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { PathBuild } from "../src/generated/path-build-check.ts";
import {
  isBuilt,
  pathBuildKey,
  pathBuildsOf,
  readPathBuild,
  withPathBuild,
} from "../src/path-builds.ts";
import { pathsUnlaidTexts } from "../src/paths-unlaid-texts.ts";

const wall: PathBuild = {
  location: { type: "exterior", world: "Tamriel", x: 6, y: 1 },
  plugin: "Busy Streets.esp",
  objects: [{ plugin: "busy streets.esp", localId: 0x820 }],
};

const stage: PathBuild = {
  location: { type: "interior", cell: "OldTownInn" },
  plugin: "Old Town.esp",
  objects: [{ plugin: "old town.esp", localId: 0x900 }],
};

test("the key names the mod and the place in lower case, as the engine does", () => {
  assert.equal(pathBuildKey(wall), "pathbuild:busy streets.esp|tamriel 6,1");
  assert.equal(pathBuildKey(stage), "pathbuild:old town.esp|oldtowninn");
});

test("a build is kept, read back and taken back", () => {
  const kept = withPathBuild({}, wall, true);
  assert.ok(isBuilt(kept, wall));
  assert.ok(!isBuilt(kept, stage));
  assert.deepEqual(readPathBuild(kept[pathBuildKey(wall)]), wall);
  const back = withPathBuild(kept, wall, false);
  assert.ok(!isBuilt(back, wall));
  assert.deepEqual(back, {});
});

test("the patch carries every kept build, in the order of their keys", () => {
  const choices = withPathBuild(withPathBuild({ other: "x" }, wall, true), stage, true);
  assert.deepEqual(pathBuildsOf(choices), [wall, stage]);
  // A value that is no build is left out.
  assert.deepEqual(pathBuildsOf({ "pathbuild:broken|place": "nonsense" }), []);
  assert.equal(readPathBuild(null), null);
});

test("every refusal is said in both languages", () => {
  const reasons = [
    "other-game",
    "not-read",
    "nothing-to-do",
    "too-large",
    "nothing-joins",
    "mesh-taken",
    "not-copied",
  ] as const;
  for (const lang of ["en", "de"] as const) {
    for (const type of reasons) {
      assert.ok(pathsUnlaidTexts[lang].refusal({ type }).length > 10);
    }
  }
});
