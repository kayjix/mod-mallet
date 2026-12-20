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
  buildOffers,
  isBuilt,
  isRelayKept,
  LISTED_BUILDS,
  mergedRelay,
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
  // A build without a real place, or a stored null, is not one.
  assert.equal(readPathBuild("null"), null);
  assert.equal(readPathBuild(JSON.stringify({ ...wall, location: null })), null);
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

test("repair all safe lists the largest places to build paths for, to look at first", () => {
  const place = (name: string, blocked: number, finding: string) => ({
    place: name,
    location: { type: "interior" as const, cell: name },
    plugin: "Walls.esp",
    objects: [{ plugin: "walls.esp", localId: 0x800 }],
    blocked: 1,
    blockedSquareMetres: blocked,
    groundSquareMetres: 0,
    triangles: [],
    finding,
  });
  const places = [
    place("SmallCell", 3, "f:walls"),
    place("LargeCell", 40, "f:walls"),
    ...Array.from({ length: LISTED_BUILDS }, (_, index) => place(`Cell${index}`, 10, "f:walls")),
  ];
  const offers = buildOffers(places);
  assert.equal(offers.length, LISTED_BUILDS);
  assert.equal(offers[0]?.places[0]?.place, "LargeCell");
  assert.ok(!offers.some((found) => found.places[0]?.place === "SmallCell"));
  for (const found of offers) {
    assert.equal(found.kind, "build");
    assert.deepEqual(found.safety, { type: "look-first" });
    assert.deepEqual(readPathBuild(found.decision.value)?.plugin, "Walls.esp");
    assert.ok(found.decision.key.startsWith("pathbuild:walls.esp|"));
  }
  // A finding set aside lists none of its places.
  assert.deepEqual(buildOffers(places, new Set(["f:walls"])), []);
});

/** The sentence of a build that makes no new meshes, written out. */
const EXPECTED_PLAIN = {
  en: "4 pieces of path taken out, 20 laid anew (about 50 m²), joined to the paths around in 2 places.",
  de: "4 Wegstücke herausgenommen, 20 neu gelegt (etwa 50 m²), an 2 Stellen mit den Wegen ringsum verbunden.",
};

test("a build that only makes new meshes is not described as taking paths out", () => {
  for (const lang of ["en", "de"] as const) {
    const texts = pathsUnlaidTexts[lang];
    const fresh = texts.built(0, 120, 300, 0, 3);
    assert.ok(fresh.includes("3"), fresh);
    assert.ok(!/\b0 /.test(fresh), fresh);
    // Joined to the paths around, with some meshes new.
    const mixed = texts.built(4, 20, 50, 2, 1);
    assert.ok(mixed.includes("4") && mixed.includes("2"), mixed);
    // Without new meshes the sentence is the old one.
    const plain = texts.built(4, 20, 50, 2, 0);
    assert.equal(plain, EXPECTED_PLAIN[lang]);
    assert.notEqual(plain, mixed);
    for (const tier of ["good", "okay", "experimental"] as const) {
      assert.ok(texts.tier[tier].length > 1);
      assert.ok(texts.tierHint[tier].length > 20);
    }
    assert.ok(texts.newMeshes(2).includes("2"));
  }
});

test("rows of one place share one relay choice but each knows its own region", () => {
  const location = { type: "interior" as const, cell: "OldTownInn" };
  const near: PathBuild = {
    location,
    plugin: "",
    objects: [],
    relay: { within: [0, 0, 100, 100] },
  };
  const far: PathBuild = {
    location,
    plugin: "",
    objects: [],
    relay: { within: [500, 500, 600, 600] },
  };
  const kept = withPathBuild({}, near, true);
  assert.equal(isRelayKept(kept, near), true);
  assert.equal(isRelayKept(kept, far), false);
  const both = withPathBuild(kept, mergedRelay(kept, far), true);
  assert.equal(isRelayKept(both, near), true);
  assert.equal(isRelayKept(both, far), true);
});
