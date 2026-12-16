// What is remembered of the models standing at places read in the window.

import assert from "node:assert/strict";
import { beforeEach, describe, test } from "node:test";
import type { AreaObjects } from "../src/generated/area-objects.ts";
import {
  forgetModels,
  modelsAt,
  noteArea,
  noteModels,
  placesOfModel,
  placesRead,
} from "../src/model-uses.ts";

const object = (model: string, x: number, y: number) => ({ model, position: [x, y, 0] });
const area = (world: string, objects: ReturnType<typeof object>[]) =>
  ({ world, centre: [0, 0], radius: 100, objects }) as unknown as AreaObjects;

describe("model uses", () => {
  beforeEach(forgetModels);

  test("an interior is noted under its cell, in any spelling of the model", () => {
    noteArea(
      area("WhiterunBreezehome", [
        object("Furniture\\Chair.nif", 0, 0),
        object("furniture/chair.nif", 1, 1),
      ]),
      true,
    );
    const found = placesOfModel("meshes/furniture/chair.nif");
    assert.equal(found.length, 1);
    assert.equal(found[0]?.count, 2);
    assert.deepEqual(found[0]?.place, { type: "interior", cell: "WhiterunBreezehome" });
  });

  test("objects outside are noted under the cell each stands in", () => {
    noteArea(area("Tamriel", [object("a.nif", 100, 100), object("a.nif", 5000, 100)]), false);
    const found = placesOfModel("a.nif");
    assert.equal(found.length, 2);
    assert.equal(placesRead(), 2);
  });

  test("reading a cell again does not count its objects twice", () => {
    const again = area("Tamriel", [object("a.nif", 100, 100)]);
    noteArea(again, false);
    noteArea(again, false);
    assert.equal(placesOfModel("a.nif")[0]?.count, 1);
  });

  test("a place read again replaces what was noted, and the busiest place comes first", () => {
    noteModels({ type: "interior", cell: "One" }, ["a.nif"]);
    noteModels({ type: "interior", cell: "Two" }, ["a.nif", "a.nif"]);
    assert.equal(placesOfModel("a.nif")[0]?.count, 2);
    noteModels({ type: "interior", cell: "Two" }, []);
    assert.equal(placesOfModel("a.nif").length, 1);
    assert.equal(modelsAt({ type: "interior", cell: "one" }).get("meshes/a.nif"), 1);
  });

  test("nothing is found for a model nobody noted, or for no area", () => {
    noteArea(null, true);
    assert.deepEqual(placesOfModel("none.nif"), []);
  });
});
