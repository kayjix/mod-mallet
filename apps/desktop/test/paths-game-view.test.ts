import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { moveKey, moveKeysOf } from "../src/moves.ts";
import { sceneProps, stillMoves } from "../src/paths-game-view.ts";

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
