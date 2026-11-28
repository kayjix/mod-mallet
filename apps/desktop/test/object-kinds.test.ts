// Tests of what the badges of the 3D views count an object as (ADR 0095),
// with made-up model paths. Run by `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { countKinds, kindOf, kindOfAction } from "../src/object-kinds.ts";

test("action places count by what characters do there", () => {
  assert.equal(kindOf("furniture/madeup/bench01.nif", "sit"), "sit");
  assert.equal(kindOf("", "lean"), "lean");
  assert.equal(kindOf("furniture/madeup/bed.nif", "sleep"), "sleep");
  assert.equal(kindOf("clutter/madeup/anvil.nif", "smith"), "work");
  assert.equal(kindOf("clutter/madeup/woodblock.nif", "chop-wood"), "work");
  // Praying or standing has no badge of its own: the object counts by its model.
  assert.equal(kindOf("", "stand"), "marker");
  assert.equal(kindOfAction("pray"), null);
});

test("models tell markers, effects, lights, doors and plants", () => {
  assert.equal(kindOf(""), "marker");
  assert.equal(kindOf("effects/madeup/fxfire01.nif"), "effect");
  assert.equal(kindOf("madeup/smokesmall.nif", null, false), "effect");
  assert.equal(kindOf("madeup/lights/postlantern.nif"), "light");
  assert.equal(kindOf("clutter/madeup/firebrazier01.nif"), "light");
  assert.equal(kindOf("architecture/madeup/gatedoor01.nif"), "door");
  assert.equal(kindOf("architecture/madeup/outdoorstairs.nif"), "object");
  assert.equal(kindOf("plants/madeup/shrub01.nif"), "plant");
  assert.equal(kindOf("architecture/madeup/archwall01.nif"), "object");
});

test("counts keep the badges' order and leave out kinds with none", () => {
  const models = [
    "effects/fx01.nif",
    "architecture/a.nif",
    "",
    "architecture/b.nif",
    "lights/c.nif",
  ];
  assert.deepEqual(
    countKinds(models, (model) => kindOf(model)),
    [
      { kind: "object", count: 2 },
      { kind: "light", count: 1 },
      { kind: "effect", count: 1 },
      { kind: "marker", count: 1 },
    ],
  );
  assert.deepEqual(
    countKinds([], (model: string) => kindOf(model)),
    [],
  );
});
