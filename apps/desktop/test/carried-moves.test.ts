// Tests what the views ask the engine about what stands on moved objects:
// only the moves in or near what is shown, the answer as moves the views
// draw, and a move of its own winning over one that only goes along.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  AROUND_VIEW,
  alongMoves,
  movesForWays,
  movesNear,
  withAlong,
} from "../src/carried-moves.ts";
import { moveKey, moveKeysOf } from "../src/moves.ts";
import { matchKey } from "../src/patch.ts";

const boat = { plugin: "midwood isle.esp", localId: 1713811 };
const farm = { plugin: "farm.esp", localId: 7 };
const chair = { plugin: "midwood isle.esp", localId: 2323355 };
const inside = { plugin: "inn.esp", localId: 3 };

const move = (at: [number, number, number], cell: string | null = null) =>
  JSON.stringify({ dx: 975, dy: 420, dz: 0, rz: 0, at, cell });

const choices = {
  [moveKey(boat)]: move([-64436, 92844, -14109]),
  [moveKey(farm)]: move([40000, -8000, 0]),
  [moveKey(inside)]: move([100, 100, 0], "OldTownInn"),
};
const harbour = { world: "Tamriel", centre: [-63488, 92160] as const, radius: 4096 };

test("only the moves outside, in or near what the view shows, are asked about", () => {
  const near = movesNear(choices, harbour);
  assert.deepEqual(
    near.map((each) => each.object),
    [boat],
  );
  assert.deepEqual(near[0]?.offset, [975, 420, 0]);
  // A move just beyond the view still counts: what it carries may stand in it.
  const edge = { ...harbour, centre: [-64436 + 4096 + AROUND_VIEW, 92844] as const };
  assert.equal(movesNear(choices, edge).length, 1);
  const beyond = { ...harbour, centre: [-64436 + 4096 + AROUND_VIEW + 1, 92844] as const };
  assert.equal(movesNear(choices, beyond).length, 0);
});

test("inside, the ways are asked with the moves of the cell", () => {
  const inn = { world: "oldtowninn", centre: [0, 0] as const, radius: 2048 };
  assert.deepEqual(
    movesForWays(choices, inn, true).map((each) => each.object),
    [inside],
  );
  assert.deepEqual(
    movesForWays(choices, harbour, false).map((each) => each.object),
    [boat],
  );
});

test("what goes along is drawn as a move, and a move of its own wins", () => {
  const along = alongMoves([
    { object: chair, cell: null, from: [-64449, 92866, -13951], offset: [975, 420, 0], turn: 0 },
    { object: boat, cell: null, from: [0, 0, 0], offset: [1, 1, 1], turn: 90 },
  ]);
  assert.deepEqual(along.get(matchKey(chair)), {
    dx: 975,
    dy: 420,
    dz: 0,
    rz: 0,
    at: [-64449, 92866, -13951],
    cell: null,
  });
  const drawn = withAlong(moveKeysOf(choices), along);
  assert.equal(drawn.get(matchKey(chair))?.dx, 975);
  // The boat has a move of its own: the engine's answer does not replace it.
  assert.equal(drawn.get(matchKey(boat))?.rz, 0);
  assert.equal(drawn.get(matchKey(boat))?.dx, 975);
  assert.equal(withAlong(moveKeysOf(choices), new Map()).size, moveKeysOf(choices).size);
});
