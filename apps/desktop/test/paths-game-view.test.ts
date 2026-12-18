import assert from "node:assert/strict";
import { describe, test } from "node:test";
import type { Move } from "../src/moves.ts";
import { moveKey, moveKeysOf } from "../src/moves.ts";
import { movesDrawn, sceneProps, stillMoves } from "../src/paths-game-view.ts";

describe("the game as it is now", () => {
  test("puts every moved object back and keeps no other", () => {
    const object = { plugin: "Mod.esp", localId: 7 };
    const choices = {
      [moveKey(object)]: JSON.stringify({
        dx: 10,
        dy: -4,
        dz: 2,
        rz: 90,
        at: [1, 2, 3],
        cell: null,
      }),
      other: "x",
    };
    const still = stillMoves(choices);
    assert.equal(still.size, 1);
    const [move] = [...still.values()];
    assert.deepEqual(move, { dx: 0, dy: 0, dz: 0, rz: 0, at: [1, 2, 3], cell: null });
  });
  test("is empty without moves", () => {
    assert.equal(stillMoves({}).size, 0);
  });
  test("uses the keys the 3D views draw moves by", () => {
    const choices = {
      [moveKey({ plugin: "Mod.ESP", localId: 7 })]: JSON.stringify({
        dx: 1,
        dy: 0,
        dz: 0,
        rz: 0,
        at: [1, 2, 3],
        cell: null,
      }),
    };
    assert.deepEqual([...stillMoves(choices).keys()], [...moveKeysOf(choices).keys()]);
    assert.deepEqual([...stillMoves(choices).keys()], ["mod.esp:7"]);
  });
});

describe("what the scene of the page draws", () => {
  const hidden = new Set(["mod.esp:7"]);
  test("hides what the patch hides, with the repair, and keeps carried paths", () => {
    const props = sceneProps(false, hidden);
    assert.equal(props.hidden, hidden);
    assert.equal(props.carriedUndone, false);
  });
  test("hides nothing and undoes carried paths in the game view", () => {
    const props = sceneProps(true, hidden);
    assert.equal(props.hidden.size, 0);
    assert.equal(props.carriedUndone, true);
    assert.equal(hidden.size, 1);
  });
});

describe("the moves a view draws", () => {
  const made: Move = { dx: 50, dy: 0, dz: 0, rz: 0, at: [1, 2, 3], cell: null };
  const still: Move = { ...made, dx: 0 };
  // "a:1" is moved by the patch, "b:2" only by the move being made.
  const drawn = new Map([
    ["a:1", made],
    ["b:2", made],
  ]);
  const preview = new Map([["a:1", still]]);
  test("lays the preview over the decided moves and the move being made", () => {
    const shown = movesDrawn(drawn, preview, false);
    assert.equal(shown.get("a:1"), still);
    assert.equal(shown.get("b:2"), made);
  });
  test("draws no move being made in the game view", () => {
    const shown = movesDrawn(drawn, preview, true);
    assert.deepEqual([...shown.keys()], ["a:1"]);
    assert.equal(shown.get("a:1"), still);
    assert.equal(drawn.size, 2);
  });
  test("draws nothing moved in the game view without a preview", () => {
    assert.equal(movesDrawn(drawn, null, true).size, 0);
    assert.equal(movesDrawn(drawn, null, false).size, 2);
  });
});
