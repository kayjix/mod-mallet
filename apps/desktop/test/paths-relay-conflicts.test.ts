import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { conflictPoints } from "../src/dev/conflict-points.ts";
import type { PathConflict, PathStack } from "../src/generated/rendered-report";

const here = { type: "exterior", world: "Tamriel", x: -16, y: 22 } as const;
const elsewhere = { type: "exterior", world: "Tamriel", x: 0, y: 0 } as const;

const stack = (location: PathStack["location"], at: [number, number]): PathStack =>
  ({
    location,
    firstTriangles: [
      [
        [at[0], at[1], 0],
        [at[0] + 10, at[1], 0],
        [at[0], at[1] + 10, 0],
      ],
    ],
    secondTriangles: [],
  }) as unknown as PathStack;

const broken = (location: PathConflict["location"], at: [number, number]): PathConflict =>
  ({
    location,
    state: {
      type: "broken",
      loser: "x.esp",
      lost: [{ destination: { position: [at[0], at[1], 0] } }],
    },
  }) as unknown as PathConflict;

test("the conflicts of the cell near the move give their points, others none", () => {
  const points = conflictPoints(
    here,
    [broken(here, [100, 100]), broken(elsewhere, [100, 100]), broken(here, [9000, 9000])],
    [stack(here, [200, 200]), stack(elsewhere, [200, 200])],
    [0, 0],
  );
  assert.deepEqual(points, [
    [100, 100],
    [200, 200],
    [210, 200],
    [200, 210],
  ]);
});

test("a conflict whose winner works has no points of its own", () => {
  const works = { location: here, state: { type: "works" } } as unknown as PathConflict;
  assert.deepEqual(conflictPoints(here, [works], [], [0, 0]), []);
});

// The engine reads the same file (`conflict_points` in relay_proposal.rs), so that
// the region the window keeps in a choice is the region the engine lays.
test("the window and the engine find the same points in the shared cases", () => {
  const shared = JSON.parse(
    readFileSync(
      new URL("../../../crates/mallet-engine/tests/data/conflict-points.json", import.meta.url),
      "utf8",
    ),
  );
  assert.deepEqual(
    conflictPoints(shared.location, shared.conflicts, shared.stacks, shared.around),
    shared.expected,
  );
});
