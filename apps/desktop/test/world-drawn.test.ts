// Tests what the view draws for a repair of "Mallet your world": paths
// cut out as removed (red), paths brought back as added (green), the
// legend's entries, nothing where nothing is drawn.

import assert from "node:assert/strict";
import { test } from "node:test";
import { pathsWorldTexts } from "../src/paths-world-texts.ts";
import { middleOf, worldDrawn } from "../src/world-drawn.ts";
import { check, stables } from "./support/world-fixtures.ts";

const texts = pathsWorldTexts.en;
const triangle = (
  x: number,
): [[number, number, number], [number, number, number], [number, number, number]] => [
  [x, 0, 0],
  [x + 100, 0, 0],
  [x, 100, 0],
];

function offered() {
  const base = check(stables, [
    { type: "dissolve" },
    { type: "graft", navmesh: "skyrim.esm:0a1b3", loser: "Riften Outskirts.esp" },
  ]);
  base.buried = [
    {
      navmesh: "skyrim.esm:0a1b3",
      triangles: 50,
      buried: 2,
      carried: 0,
      protected: 0,
      needed: 0,
      dissolved: 2,
      cut: [triangle(0), triangle(200)],
    },
  ];
  base.grafts = [
    {
      navmesh: "skyrim.esm:0a1b3",
      class: "preventive",
      fix: {
        type: "graft",
        loser: "Riften Outskirts.esp",
        doors: [],
        leftOut: 0,
        neighbours: 0,
        restored: 1,
        triangles: 1,
      },
      removed: [triangle(400)],
      added: [triangle(600), triangle(800)],
    },
  ];
  return base;
}

test("dissolving is drawn as paths cut out, red, and nothing else", () => {
  const drawn = worldDrawn(offered(), [{ type: "dissolve" }], texts);
  assert.equal(drawn?.overlay.removed.length, 2);
  assert.equal(drawn?.overlay.added.length, 0);
  assert.deepEqual(
    drawn?.entries.map((entry) => entry.kind),
    ["removed"],
  );
});

test("a graft is drawn as the winner's paths cut out and the earlier mod's brought back", () => {
  const drawn = worldDrawn(
    offered(),
    [{ type: "graft", navmesh: "skyrim.esm:0a1b3", loser: "Riften Outskirts.esp" }],
    texts,
  );
  assert.equal(drawn?.overlay.removed.length, 1);
  assert.equal(drawn?.overlay.added.length, 2);
  assert.equal(drawn?.entries[1]?.label, "Paths of Riften Outskirts.esp brought back");
});

test("both steps are drawn together, and the view looks at their middle", () => {
  const drawn = worldDrawn(offered(), offered().choice?.steps ?? null, texts);
  assert.equal(drawn?.overlay.removed.length, 3);
  assert.equal(drawn?.entries.length, 2);
  assert.ok(drawn?.centre);
});

test("a step the check does not know, or no check, draws nothing", () => {
  assert.equal(worldDrawn(null, [{ type: "dissolve" }], texts), null);
  assert.equal(worldDrawn(offered(), null, texts), null);
  assert.equal(worldDrawn(offered(), [{ type: "graft", navmesh: "x", loser: "y" }], texts), null);
});

test("the middle of nothing is nothing", () => {
  assert.equal(middleOf([]), null);
  assert.deepEqual(middleOf([triangle(0)]), [100 / 3, 100 / 3, 0]);
});

test("closing slits is drawn as paths laid, green, with an entry of its own", () => {
  const base = offered();
  base.slits = {
    closed: 2,
    leftWide: 1,
    leftWater: 0,
    leftDoor: 0,
    leftAnchor: 0,
    leftBlocked: 0,
    laid: [triangle(1000), triangle(1200)],
  };
  const drawn = worldDrawn(base, [{ type: "slits", closed: 2 }], texts);
  assert.equal(drawn?.overlay.removed.length, 0);
  assert.equal(drawn?.overlay.added.length, 2);
  assert.deepEqual(drawn?.entries, [{ kind: "added", label: texts.legendSlits }]);
  // Nothing laid, nothing drawn.
  assert.equal(worldDrawn(offered(), [{ type: "slits", closed: 0 }], texts), null);
});

test("holes over roads that stay open are only shown, as rings with a legend entry", () => {
  const base = offered();
  base.slits = {
    closed: 0,
    leftWide: 2,
    leftWater: 0,
    leftDoor: 0,
    leftAnchor: 0,
    leftBlocked: 0,
    laid: [],
    leftAt: [
      [100, 200, 0],
      [300, 400, 10],
    ],
  };
  // Even where the choice has no step at all, the open holes are drawn.
  const drawn = worldDrawn(base, null, texts);
  assert.equal(drawn?.overlay.removed.length, 0);
  assert.equal(drawn?.overlay.added.length, 0);
  assert.deepEqual(
    Array.from(drawn?.overlay.marks?.[0]?.points ?? []),
    [100, 200, 0, 300, 400, 10],
  );
  assert.equal(drawn?.overlay.marks?.[0]?.shape, "ring");
  assert.deepEqual(drawn?.entries, [{ kind: "open", label: texts.legendSlitsOpen }]);
  assert.deepEqual(drawn?.centre, [200, 300, 5]);
});
