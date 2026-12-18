// Tests what the eye of the page of paths switches: the repair drawn over
// the place, or the place as the game has it today, for every kind of card.

import assert from "node:assert/strict";
import { describe, test } from "node:test";
import type { PathGroup } from "../src/paths-layer.ts";
import {
  drawnGroups,
  otherView,
  pieceStyle,
  repairView,
  repairVisible,
  showsGame,
} from "../src/paths-repair-view.ts";

const triangle = [
  [0, 0, 0],
  [10, 0, 0],
  [0, 10, 0],
];
const repair = { removed: [triangle], added: [triangle, triangle] };
const look = { glow: 0, proposed: false };
const around: PathGroup[] = [
  { corners: new Float32Array(9), colour: [0.3, 0.6, 0.9, 1], pattern: "solid", edges: false },
];

describe("the eye of the paths view", () => {
  test("starts with the repair and switches both ways", () => {
    assert.equal(repairView.get(), "repair");
    assert.equal(repairVisible(repairView.get()), true);
    assert.equal(otherView("repair"), "game");
    assert.equal(otherView("game"), "repair");
    assert.equal(showsGame("game"), true);
    assert.equal(showsGame("repair"), false);
  });

  test("with the repair, its groups are drawn over the paths around", () => {
    const groups = drawnGroups(around, repair, "repair", look);
    assert.equal(groups.length, 3);
    assert.equal(groups[0], around[0]);
  });

  test("as in the game, no repair is drawn, whatever the card", () => {
    const groups = drawnGroups(around, repair, "game", look);
    assert.deepEqual(groups, around);
    // A proposal that is only a preview (Mal's, the paths laid anew) is no exception.
    assert.deepEqual(drawnGroups(around, repair, "game", { glow: 1, proposed: true }), around);
    assert.deepEqual(drawnGroups([], repair, "game", look), []);
  });

  test("the paths around step back only while the repair is shown and a part is lit", () => {
    const lit = { ...look, lit: "added" as const };
    assert.ok((drawnGroups(around, repair, "repair", lit)[0]?.colour[3] ?? 1) < 1);
    assert.equal(drawnGroups(around, repair, "game", lit)[0]?.colour[3], 1);
  });

  test("without a repair the view is the paths around, in either state", () => {
    assert.deepEqual(drawnGroups(around, null, "repair", look), around);
    assert.deepEqual(drawnGroups(around, null, "game", look), around);
  });

  test("one value shared by the eye and the legend switch", () => {
    repairView.set("game");
    assert.equal(repairView.get(), "game");
    repairView.set((now) => otherView(now));
    assert.equal(repairView.get(), "repair");
  });
});

describe("the pieces of path of the place as the game has it", () => {
  test("a repair of Mod Mallet is drawn green, and left out in the game's picture", () => {
    assert.equal(pieceStyle("repair", false, false), "repaired");
    assert.equal(pieceStyle("repair", false, true), null);
  });

  test("what the repair took out is an outline, and an ordinary piece in the game's picture", () => {
    assert.equal(pieceStyle("game", true, false), "takenOut");
    assert.equal(pieceStyle("game", true, true), "game");
    assert.equal(pieceStyle("mod", true, true), "mod");
  });

  test("the paths of the game and of mods are drawn alike in both", () => {
    for (const asInGame of [false, true]) {
      assert.equal(pieceStyle("game", false, asInGame), "game");
      assert.equal(pieceStyle("mod", false, asInGame), "mod");
    }
  });
});
