// The pinned list finds spots again from their keys.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { MapSpot } from "../src/generated/rendered-report.ts";
import {
  chooseSpot,
  lookAgainOf,
  pinsOf,
  setPins,
  spotKey,
  withoutDecidedPins,
} from "../src/patch.ts";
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

test("a pin on a decided spot to look again stays; a plain pin goes once the spot is decided", () => {
  const [one, two] = [spotIn("Alpha", 1), spotIn("Alpha", 2)];
  assert.ok(one && two);
  const [first, second] = [spotKey(one) ?? "", spotKey(two) ?? ""];
  const spots = new Map([["f", [one, two]]]);
  // One spot pinned open, one pinned after it was decided.
  let choices = setPins({}, [first], true);
  choices = setPins(chooseSpot(choices, second, null), [second], true, true);
  assert.deepEqual([...pinsOf(choices)].sort(), [first, second].sort());
  assert.deepEqual([...lookAgainOf(choices)], [second]);
  // Deciding the open one clears its pin and leaves the other.
  const decided = withoutDecidedPins(chooseSpot(choices, first, null), spots);
  assert.equal(decided.cleared, 1);
  assert.deepEqual([...pinsOf(decided.choices)], [second]);
  // Unpinning takes the marker too.
  const off = setPins(decided.choices, [second], false);
  assert.equal(pinsOf(off).size, 0);
  assert.equal(lookAgainOf(off).size, 0);
});
