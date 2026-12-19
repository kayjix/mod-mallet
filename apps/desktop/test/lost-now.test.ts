// Tests where a card's lost places are drawn and whether they still count
// as lost once a move takes them along: asked only where the choices move
// something near, drawn where the engine says they stand, left out where
// characters reach them there.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { LostPlace } from "../src/generated/rendered-report.ts";
import type { SpotsReach } from "../src/generated/spots-reach.ts";
import { lostAsk, lostAskKey, lostNow, reachedAfterMove } from "../src/lost-now.ts";
import { moveKey } from "../src/moves.ts";

const boat = { plugin: "boats.esp", localId: 11 };
const seat = { plugin: "boats.esp", localId: 21 };
const bench = { plugin: "boats.esp", localId: 22 };
const door = { plugin: "town.esp", localId: 5 };

const lost = (
  object: { plugin: string; localId: number },
  position: [number, number, number],
): LostPlace => ({
  how: "cut-off",
  destination: { kind: "furniture", name: null, object, position },
});

const places = [
  lost(seat, [1000, 2000, 50]),
  lost(bench, [1100, 2050, 50]),
  lost(door, [900, 1900, 0]),
];
const harbour = { type: "exterior" as const, world: "Tamriel", x: 0, y: 0 };
const moved = {
  [moveKey(boat)]: JSON.stringify({
    dx: 900,
    dy: 400,
    dz: -4,
    rz: 0,
    at: [1000, 2000, 0],
    cell: null,
  }),
};

const answer = (spots: SpotsReach["spots"]): SpotsReach => ({ place: "Tamriel", spots });

test("nothing is asked where no place is lost or nothing moves near", () => {
  assert.equal(lostAsk(harbour, [], moved), null);
  assert.equal(lostAsk(harbour, places, {}), null);
  const far = {
    [moveKey(boat)]: JSON.stringify({
      dx: 9,
      dy: 0,
      dz: 0,
      rz: 0,
      at: [90000, 2000, 0],
      cell: null,
    }),
  };
  assert.equal(lostAsk(harbour, places, far), null);
  assert.equal(lostAskKey(null), "");
});

test("the places are asked about where the game has them, with the moves near", () => {
  const ask = lostAsk(harbour, places, moved);
  assert.ok(ask !== null);
  assert.equal(ask.place, "Tamriel");
  assert.deepEqual(ask.centre, [1000, 1975]);
  assert.deepEqual(
    ask.spots.map((spot) => spot.at),
    [
      [1000, 2000, 50],
      [1100, 2050, 50],
      [900, 1900, 0],
    ],
  );
  assert.deepEqual(
    ask.moves.map((move) => [move.object, move.offset]),
    [[boat, [900, 400, -4]]],
  );
  assert.deepEqual(ask.builds, []);
  assert.notEqual(lostAskKey(ask), "");
});

test("a region laid anew in the place goes along, one elsewhere does not", () => {
  const relay = (x: number) =>
    JSON.stringify({
      location: { type: "exterior", world: "Tamriel", x, y: 0 },
      plugin: "",
      objects: [],
      relay: { within: [0, 0, 10, 10] },
    });
  const ask = lostAsk(harbour, places, {
    ...moved,
    "pathbuild:relay|tamriel 0,0": relay(0),
    "pathbuild:relay|tamriel 30,0": relay(30),
  });
  assert.deepEqual(
    ask?.builds.map((build) => build.location),
    [{ type: "exterior", world: "Tamriel", x: 0, y: 0 }],
  );
});

test("a place a move takes along is drawn where it stands now", () => {
  const now = lostNow(
    places,
    answer([
      { object: seat, at: [1900, 2400, 46], state: "cut-off" },
      { object: bench, at: [2000, 2450, 46], state: "off-paths" },
      { object: door, at: [900, 1900, 0], state: "cut-off" },
    ]),
  );
  assert.deepEqual(
    now.map((place) => place.destination.position),
    [
      [1900, 2400, 46],
      [2000, 2450, 46],
      [900, 1900, 0],
    ],
  );
  assert.equal(now[0]?.destination.object, seat);
});

test("a moved place characters reach where it stands is not lost", () => {
  const found = answer([
    { object: seat, at: [1900, 2400, 46], state: "reached" },
    { object: bench, at: [2000, 2450, 46], state: "cut-off" },
    // Not moved: the scan's word stands, whatever the paths say now.
    { object: door, at: [900, 1900, 0], state: "reached" },
  ]);
  const now = lostNow(places, found);
  assert.deepEqual(
    now.map((place) => place.destination.object),
    [bench, door],
  );
  assert.equal(reachedAfterMove(places, found), 1);
});

test("without an answer every place stays where the scan found it", () => {
  assert.deepEqual(lostNow(places, null), places);
  assert.deepEqual(lostNow(places, answer([])), places);
  assert.equal(reachedAfterMove(places, null), 0);
});
