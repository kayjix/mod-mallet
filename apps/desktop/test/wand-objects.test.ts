// Tests of the per-mod wand (ADR 0103): a mod's wand takes that mod's
// objects only, the plugin is matched without regard to case, and what the
// flags tie is told apart from what nothing ties.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { AreaObject } from "../src/generated/area-objects";
import { objectsWithWand, type WandLayer } from "../src/wand-objects.ts";

const object = (plugin: string, localId: number, anchored = false): AreaObject =>
  ({
    id: { plugin, localId },
    anchored,
    model: "m.nif",
    plugin,
    position: [0, 0, 0],
    rotation: [0, 0, 0],
    scale: 1,
  }) as unknown as AreaObject;

const part = (plugin: string, localId: number) => ({ object: { plugin, localId } }) as never;

const area = {
  objects: [
    object("Rock.esp", 1),
    object("Rock.esp", 2),
    object("Rock.esp", 3, true),
    object("Other.esp", 9),
  ],
};

/** A wand that reaches every object of the area, whatever the plugin. */
const reachesAll: WandLayer = { wand: () => area.objects };

test("a mod's wand takes only that mod's objects, matching the plugin without case", () => {
  const sides = [
    { plugin: "rock.ESP", parts: [part("Rock.esp", 1)] },
    { plugin: "other.esp", parts: [part("Other.esp", 9)] },
  ];
  const taken = objectsWithWand(sides, area, reachesAll, 3);
  const rock = taken.get("rock.esp");
  assert.deepEqual(
    rock?.free.map((id) => id.localId),
    [1, 2],
  );
  assert.deepEqual(
    rock?.tied.map((id) => id.localId),
    [3],
  );
  const other = taken.get("other.esp");
  assert.deepEqual(
    other?.free.map((id) => id.localId),
    [9],
  );
  assert.deepEqual(other?.tied, []);
});

test("without a layer a side takes its own parts that the view shows", () => {
  const taken = objectsWithWand(
    [{ plugin: "Rock.esp", parts: [part("rock.esp", 2)] }],
    area,
    null,
    0,
  );
  assert.deepEqual(
    taken.get("rock.esp")?.free.map((id) => id.localId),
    [2],
  );
});

test("a side whose parts the view does not hold is null, not empty", () => {
  const taken = objectsWithWand(
    [{ plugin: "Rock.esp", parts: [part("Rock.esp", 77)] }],
    area,
    reachesAll,
    1,
  );
  assert.equal(taken.get("rock.esp"), null);
  assert.equal(
    objectsWithWand([{ plugin: "Rock.esp", parts: [part("Rock.esp", 1)] }], null, null, 1).get(
      "rock.esp",
    ),
    null,
  );
});
