// Tests of moving one side of a collision apart: a variant of the engine's
// proposal becomes the moves the move mode records, and the automatic mode
// only lists questions.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  type ApartSpot,
  canMoveApart,
  distinctPoints,
  generationGuard,
  groupPoints,
  listApartQuestions,
  metres,
  movedKeys,
  moveOfProposal,
  previewMoves,
  sidesForEngine,
  variantChanges,
} from "../src/apart.ts";
import type {
  SeparationProposals,
  SeparationVariant,
} from "../src/generated/separation-proposals.ts";

const ref = (plugin: string, localId: number) => ({ plugin, localId });

const variant = (turn: number): SeparationVariant => ({
  kind: "nearest",
  score: 90,
  distance: 420,
  turn,
  notes: [],
  moves: [
    {
      object: ref("Boats.esp", 1),
      from: [1000, 2000, 5],
      offset: [420, 0, 0],
      turn,
      headingFrom: 10,
      headingTo: 10 + turn,
    },
    {
      object: ref("Boats.esp", 2),
      from: [1100, 2000, 60],
      offset: [400, -20, 3],
      turn,
      headingFrom: 0,
      headingTo: turn,
    },
  ],
  paths: null,
});

const proposals = (variants: SeparationVariant[]): SeparationProposals => ({
  place: "Tamriel",
  groups: [],
  moving: 1,
  none: variants.length === 0 ? "no-free-place" : null,
  variants,
});

test("a proposed move is the move the choices keep, the turn counted forwards", () => {
  const move = moveOfProposal(variant(-15).moves[0]!);
  assert.deepEqual(move, { dx: 420, dy: 0, dz: 0, rz: 345, at: [1000, 2000, 5], cell: null });
  assert.equal(moveOfProposal(variant(0).moves[0]!).rz, 0);
});

test("a variant becomes one move per object, shown under the key the views use", () => {
  const changes = variantChanges(variant(90));
  assert.equal(changes.length, 2);
  assert.equal(changes[1]?.move.dz, 3);
  const shown = previewMoves(variant(90));
  assert.deepEqual([...shown.keys()], ["boats.esp:1", "boats.esp:2"]);
  assert.deepEqual([...movedKeys(variant(90))], ["boats.esp:1", "boats.esp:2"]);
});

test("only collisions inside each other or crossing deeply, outside, can be moved apart", () => {
  assert.equal(canMoveApart("overlap", true), true);
  assert.equal(canMoveApart("touch", true), true);
  assert.equal(canMoveApart("duplicate", true), false);
  assert.equal(canMoveApart("door", true), false);
  assert.equal(canMoveApart("overlap", false), false);
});

test("each side is sent once with what the wand takes", () => {
  const sides = sidesForEngine([
    { plugin: "A.esp", parts: [ref("A.esp", 1)], extra: [ref("a.esp", 1), ref("A.esp", 2)] },
    { plugin: "B.esp", parts: [ref("B.esp", 9)], extra: [] },
  ]);
  assert.deepEqual(sides, [[ref("A.esp", 1), ref("A.esp", 2)], [ref("B.esp", 9)]]);
});

test("a distance is given in metres", () => {
  assert.equal(metres(700), 10);
  assert.equal(metres(35), 0.5);
});

test("the automatic mode gets questions only for what can be moved and has a variant", async () => {
  const spot = (key: string, kind: string, place: string | null): ApartSpot => ({
    key,
    place,
    centre: place === null ? null : [100, 200],
    kind,
    sides: [
      { plugin: "A.esp", parts: [ref("A.esp", 1)], extra: [] },
      { plugin: "B.esp", parts: [ref("B.esp", 2)], extra: [] },
    ],
  });
  const asked: string[] = [];
  const api = {
    separationProposals: async (place: string) => {
      asked.push(place);
      return place === "Tamriel" ? proposals([variant(0)]) : proposals([]);
    },
  };
  const questions = await listApartQuestions(api, [
    spot("a", "overlap", "Tamriel"),
    spot("b", "duplicate", "Tamriel"),
    spot("c", "overlap", null),
    spot("d", "touch", "Elsewhere"),
  ]);
  assert.deepEqual(
    questions.map((question) => question.spotKey),
    ["a"],
  );
  // Only the two that could be moved were asked.
  assert.deepEqual(asked, ["Tamriel", "Elsewhere"]);
  assert.equal(questions[0]?.best.turn, 0);
});

test("a place that cannot be read is left out, not an error", async () => {
  const api = {
    separationProposals: async () => {
      throw new Error("no");
    },
  };
  const questions = await listApartQuestions(api, [
    {
      key: "a",
      place: "Tamriel",
      centre: [0, 0],
      kind: "overlap",
      sides: [],
    },
  ]);
  assert.deepEqual(questions, []);
});

test("a generation guard makes earlier tickets stale", () => {
  const guard = generationGuard();
  const first = guard.next();
  assert.equal(guard.current(first), true);
  guard.next();
  assert.equal(guard.current(first), false);
});

test("the moved places where characters do something are asked at their new spots", async () => {
  const { movedSpots, reachSummary } = await import("../src/apart.ts");
  const move = (
    local: number,
    from: [number, number, number],
    offset: [number, number, number],
  ) => ({
    object: { plugin: "a.esp", localId: local },
    from,
    offset,
    turn: 0,
    headingFrom: 0,
    headingTo: 0,
  });
  const variant = {
    kind: "nearest",
    score: 90,
    distance: 100,
    turn: 0,
    notes: [],
    moves: [move(1, [10, 20, 30], [5, 5, 0]), move(2, [0, 0, 0], [1, 1, 1])],
  } as unknown as Parameters<typeof movedSpots>[0];
  const asked = movedSpots(variant, (object) => object.localId === 1);
  assert.deepEqual(asked, [{ object: { plugin: "a.esp", localId: 1 }, at: [15, 25, 30] }]);
  assert.deepEqual(
    reachSummary([{ state: "reached" }, { state: "cut-off" }, { state: "off-paths" }]),
    { total: 3, lost: 2 },
  );
});

test("the region of a move takes in conflicts along the whole group", () => {
  const group: SeparationVariant = {
    ...variant(0),
    moves: [
      {
        object: ref("a.esp", 1),
        from: [0, 0, 0],
        offset: [100, 0, 0],
        headingFrom: 0,
        headingTo: 0,
      },
      {
        object: ref("a.esp", 2),
        from: [4000, 900, 0],
        offset: [100, 0, 0],
        headingFrom: 0,
        headingTo: 0,
      },
    ],
  };
  const points = groupPoints(group.moves, [2000, 450]);
  assert.deepEqual(points[0], [2000, 450]);
  assert.equal(points.length, 5);
  // The corners of the box around where the group stood and stands.
  assert.deepEqual(points.slice(1), [
    [0, 0],
    [0, 900],
    [4100, 0],
    [4100, 900],
  ]);
  // A move that touches nothing keeps to the collision's middle.
  assert.deepEqual(groupPoints([], [10.4, 20.6]), [[10, 21]]);
  assert.deepEqual(
    distinctPoints([
      [
        [100, 200],
        [300, 400],
      ],
      [
        [300, 400],
        [500, 600],
      ],
    ]),
    [
      [100, 200],
      [300, 400],
      [500, 600],
    ],
  );
  // The same conflict told by several corners, a few units apart, counts once.
  const told = (shift: number): [number, number][] =>
    [0, 1, 2, 3].map((index): [number, number] => [1000 * index + shift, 500]);
  const all = distinctPoints([told(0), told(5), told(-9), told(12)]);
  assert.equal(all.length, 4);
  assert.deepEqual(all[0], [0, 500]);
});
