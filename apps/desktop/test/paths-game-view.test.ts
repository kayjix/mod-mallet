import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { moveKey } from "../src/moves.ts";
import { stillMoves } from "../src/paths-game-view.ts";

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
});
