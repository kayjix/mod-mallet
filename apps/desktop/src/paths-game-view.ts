// The page of paths "as in the game now": the objects stand where the game
// places them, so the moves the patch makes are put back. Pure, so that a
// test can run it.

import type { Move } from "./moves.ts";
import { movesOf } from "./moves.ts";
import type { PatchChoices } from "./patch.ts";

/**
 * For every object the choices move, a move that changes nothing: laid over
 * the real moves it puts the object back where the game has it.
 */
export function stillMoves(choices: PatchChoices): Map<string, Move> {
  const still = new Map<string, Move>();
  for (const [key, { move }] of movesOf(choices)) {
    still.set(key, { ...move, dx: 0, dy: 0, dz: 0, rz: 0 });
  }
  return still;
}
