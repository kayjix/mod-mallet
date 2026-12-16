// The pinned list finds spots again from their keys.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { MapSpot } from "../src/generated/rendered-report.ts";
import { spotKey } from "../src/patch.ts";
import { pinnedCount, pinnedSpots } from "../src/pinned.ts";

const spotIn = (cell: string, id: number) =>
  ({
    finding: "f",
    location: { type: "interior", cell },
    objects: `Thing ${id}`,
    parts: [
      {
        object: { plugin: "a.esp", localId: id },
        plugin: "a.esp",
        name: "x",
        hideable: true,
        suggested: false,
      },
    ],
  }) as unknown as MapSpot;

test("pinned spots are listed by place, and pins of spots that are gone are not", () => {
  const [one, two, three] = [spotIn("Zed", 1), spotIn("Alpha", 2), spotIn("Alpha", 3)];
  assert.ok(one && two && three);
  const keys = [one, two].map((spot) => spotKey(spot) ?? "");
  const pins = new Set([...keys, "spot:f|gone"]);
  const listed = pinnedSpots(pins, [one, two, three]);
  assert.deepEqual(
    listed.map((each) => each.spot),
    [two, one],
  );
  assert.equal(pinnedCount(pins, [one, two, three]), 2);
  assert.deepEqual(pinnedSpots(new Set(), [one]), []);
});
