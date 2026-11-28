// Tests of what the move panel and the paths mode make of the paths
// carried along with a move (ADR 0096), with made-up answers of the
// engine: no view, no game files. Run by `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { objectMoves, reachLost, withCarried } from "../src/carried-paths.ts";
import type { MovedPaths } from "../src/generated/moved-paths";

const pier = { plugin: "Docks.esp", localId: 0x820 };
const lantern = { plugin: "Docks.esp", localId: 0x821 };

/** A made-up answer: a deck of two triangles goes along, a door is no longer reached. */
function answer(): MovedPaths {
  const triangle = (x: number): [number, number, number][] => [
    [x, 0, 44],
    [x + 100, 0, 44],
    [x + 100, 100, 44],
  ];
  return {
    place: "Tamriel",
    carrying: 1,
    carried: 2,
    joined: 0,
    open: 1,
    blocked: 0,
    laid: 1,
    doorsFollowed: 0,
    doorsLeft: [],
    lostDoors: [],
    navmeshes: [
      {
        navmesh: "skyrim.esm:000210",
        plugin: "Docks.esp",
        cell: "Tamriel 5,3",
        removed: [triangle(0), triangle(100)],
        added: [triangle(-200)],
        moved: [triangle(600), triangle(700)],
        water: 0,
        writable: true,
      },
    ],
    reach: {
      place: "Tamriel",
      after: "moved",
      checked: 3,
      changes: [
        {
          outcome: "cut-off",
          destination: {
            object: { plugin: "Docks.esp", localId: 0x900 },
            kind: "door",
            name: "Boathouse door",
            usedBy: null,
            position: [0, 0, 0],
            cell: null,
          },
          from: null,
          before: null,
          after: null,
        },
        {
          outcome: "longer",
          destination: {
            object: { plugin: "Docks.esp", localId: 0x901 },
            kind: "furniture",
            name: "Bench",
            usedBy: null,
            position: [0, 0, 0],
            cell: null,
          },
          from: null,
          before: null,
          after: null,
        },
      ],
    },
  };
}

test("the moves of a group go to the engine as the plugin of moves takes them, still ones left out", () => {
  const moves = objectMoves([
    {
      object: pier,
      move: { dx: 600, dy: 0, dz: 0, rz: 30, at: [1000, 700, 0], cell: null },
    },
    {
      object: lantern,
      move: { dx: 0, dy: 0, dz: 0, rz: 360, at: [900, 700, 0], cell: null },
    },
  ]);
  assert.deepEqual(moves, [
    { object: pier, cell: null, from: [1000, 700, 0], offset: [600, 0, 0], turn: 30 },
  ]);
});

test("a place cut off counts as lost, a long way round on its own", () => {
  assert.deepEqual(reachLost(answer()), { lost: 1, longer: 1 });
});

test("the paths mode draws where the carried paths were and where they now stand", () => {
  const mode = { removed: [], added: [], groups: [], marks: [] };
  const drawn = withCarried(mode, answer());
  assert.equal(drawn?.removed.length, 2);
  // Laid anew and carried along, both in green.
  assert.equal(drawn?.added.length, 3);
  assert.deepEqual(drawn?.added[1]?.[0], [600, 0, 44]);
});

test("without the paths mode, or while asking, nothing more is drawn", () => {
  const repair = { removed: [], added: [] };
  assert.equal(withCarried(repair, answer()), repair);
  assert.equal(withCarried(null, answer()), null);
  const mode = { removed: [], added: [], groups: [] };
  assert.equal(withCarried(mode, undefined), mode);
  assert.equal(withCarried(mode, null), mode);
});
