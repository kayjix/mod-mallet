// The breadcrumb names the page, the place on it and the spot, only where each
// is known (ADR 0121).

import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { crumbsOf, shortCrumb, spotPlace } from "../src/breadcrumb.ts";
import type { MapSpot } from "../src/generated/rendered-report.ts";

const exterior = {
  location: { type: "exterior", world: "Tamriel", x: 3, y: -4 },
  objects: "Chair, Table",
} as unknown as MapSpot;
const interior = {
  location: { type: "interior", cell: "Dragonsreach" },
  objects: "Throne",
} as unknown as MapSpot;

describe("crumbsOf", () => {
  test("a page alone is one crumb", () => {
    assert.deepEqual(crumbsOf({ view: "overview" }, "Overview"), ["Overview"]);
    assert.deepEqual(crumbsOf({ view: "collisions" }, "Map collisions"), ["Map collisions"]);
  });

  test("collisions at a spot: page, place, spot", () => {
    assert.deepEqual(crumbsOf({ view: "collisions", workSpot: exterior }, "Map collisions"), [
      "Map collisions",
      "Tamriel",
      "Chair, Table",
    ]);
    assert.deepEqual(crumbsOf({ view: "collisions", workSpot: interior }, "Map collisions"), [
      "Map collisions",
      "Dragonsreach",
      "Throne",
    ]);
  });

  test("collisions of a pair of mods", () => {
    assert.deepEqual(crumbsOf({ view: "collisions", pairAt: ["A", "B"] }, "Map collisions"), [
      "Map collisions",
      "A + B",
    ]);
  });

  test("the map at a spot or filtered to a mod", () => {
    assert.deepEqual(crumbsOf({ view: "map", focus: exterior }, "Map"), [
      "Map",
      "Tamriel",
      "Chair, Table",
    ]);
    assert.deepEqual(crumbsOf({ view: "map", mapMod: "Lux" }, "Map"), ["Map", "Lux"]);
  });

  test("mods at a mod or a plugin, and the patch at an entry", () => {
    assert.deepEqual(crumbsOf({ view: "mods", modsAt: { mod: "SkyUI" } }, "Mods"), [
      "Mods",
      "SkyUI",
    ]);
    assert.deepEqual(crumbsOf({ view: "mods", modsAt: { plugin: "a.esp" } }, "Mods"), [
      "Mods",
      "a.esp",
    ]);
    assert.deepEqual(crumbsOf({ view: "patch", patchAt: { label: "Patch: Door" } }, "Patch"), [
      "Patch",
      "Patch: Door",
    ]);
  });

  test("a place that carries nothing for another page is ignored", () => {
    assert.deepEqual(crumbsOf({ view: "toolbox", mapMod: "Lux" }, "Toolbox"), ["Toolbox"]);
  });
});

describe("shortCrumb", () => {
  test("keeps short names and cuts long ones with an ellipsis", () => {
    assert.equal(shortCrumb("  Short  "), "Short");
    const cut = shortCrumb("x".repeat(100));
    assert.equal(cut.length, 40);
    assert.ok(cut.endsWith("…"));
  });
});

describe("spotPlace", () => {
  test("is the world or the cell", () => {
    assert.equal(spotPlace(exterior), "Tamriel");
    assert.equal(spotPlace(interior), "Dragonsreach");
  });
});
