// Tests what the view draws for a repair of "Mallet your world": paths
// cut out as removed (red), paths brought back as added (green), the
// legend's entries, nothing where nothing is drawn.

import assert from "node:assert/strict";
import { test } from "node:test";
import { pathsWorldTexts } from "../src/paths-world-texts.ts";
import { mergeDrawn, middleOf, worldDrawn } from "../src/world-drawn.ts";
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

test("the cut in the cells beside the place is drawn with the place's own", () => {
  const beside = check({ ...stables, x: 41 } as typeof stables, [{ type: "dissolve" }]);
  beside.buried = [
    {
      navmesh: "skyrim.esm:0f0974",
      triangles: 120,
      buried: 1,
      carried: 0,
      protected: 0,
      needed: 0,
      dissolved: 1,
      cut: [triangle(-4000)],
    },
  ];
  const drawn = worldDrawn(offered(), [{ type: "dissolve" }], texts, [beside]);
  assert.equal(drawn?.overlay.removed.length, 3);
  // A place with nothing of its own to cut draws the cells beside it alone.
  const alone = worldDrawn(check(stables, []), [], texts, [beside]);
  assert.equal(alone?.overlay.removed.length, 1);
  assert.deepEqual(
    alone?.entries.map((entry) => entry.kind),
    ["removed"],
  );
});

test("what the patch keeps of a cut is drawn with the place's own repair, each legend entry once", () => {
  const cut = worldDrawn(offered(), [{ type: "dissolve" }], texts);
  const relaid = {
    overlay: { removed: [triangle(900)], added: [triangle(1200)] },
    centre: [1, 2, 3] as [number, number, number],
    entries: [
      { kind: "removed" as const, label: "taken out" },
      { kind: "added" as const, label: "laid anew" },
    ],
  };
  const both = mergeDrawn(relaid, cut);
  assert.equal(both?.overlay.removed.length, 3);
  assert.equal(both?.overlay.added.length, 1);
  assert.deepEqual(both?.centre, [1, 2, 3]);
  assert.equal(both?.entries.length, 3);
  assert.equal(mergeDrawn(null, cut), cut);
  assert.equal(mergeDrawn(relaid, null), relaid);
});

test("paths laid anew are drawn green with a legend of their own, and what the region takes out red", () => {
  const base = offered();
  base.relay = {
    build: { location: base.location, objects: [], plugin: "" },
    check: {
      build: { location: base.location, objects: [], plugin: "" },
      takenOut: 1,
      laid: 2,
      laidSquareMetres: 40,
      joined: 1,
      navmeshes: [],
      reached: [],
      lost: [],
      removedTriangles: [triangle(1000)],
      addedTriangles: [triangle(1200), triangle(1400)],
    },
    offerFirst: true,
  } as unknown as typeof base.relay;
  const drawn = worldDrawn(
    base,
    [{ type: "dissolve" }, { type: "relay", within: [0, 0, 100, 100] }],
    texts,
  );
  // The cut's two triangles and the one the region takes out.
  assert.equal(drawn?.overlay.removed.length, 3);
  assert.equal(drawn?.overlay.added.length, 2);
  assert.ok(drawn?.entries.some((entry) => entry.label === texts.legendLaid));
  // Without the step nothing of the region is drawn.
  assert.equal(worldDrawn(base, [{ type: "dissolve" }], texts)?.overlay.added.length, 0);
});

test("open edges over roads that were not looked at are told on the card and in its tooltip", () => {
  const slits = {
    closed: 1,
    leftWide: 0,
    leftWater: 0,
    leftDoor: 0,
    leftAnchor: 0,
    leftBlocked: 2,
    unseenEdges: 4,
  };
  for (const lang of ["en", "de"] as const) {
    const words = pathsWorldTexts[lang];
    assert.match(words.slitsLine(1, 2, 4), /4/);
    assert.equal(words.slitsLine(1, 2, 0), words.slitsLine(1, 2, 0).replace(/4/, ""));
    assert.notEqual(words.slitsLine(0, 0, 4), "");
    const told = words.slitsHint(slits);
    const quiet = words.slitsHint({ ...slits, unseenEdges: 0 });
    assert.ok(told.length > quiet.length);
    assert.ok(told.startsWith(quiet));
    // Data written before the count existed says nothing about it.
    const { unseenEdges: _, ...old } = slits;
    assert.equal(words.slitsHint(old), quiet);
  }
});
