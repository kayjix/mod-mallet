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

const NO_KEYS: ReadonlySet<string> = new Set<string>();

/**
 * What the scene of the page is told besides the moves: the objects it leaves
 * out (those the patch hides, as the other pages draw them; none in the game
 * view, where the game still has them) and whether the paths a move being
 * made carries are undone (in the game view, where the game has no such move).
 */
export function sceneProps(
  asInGame: boolean,
  hidden: Set<string>,
): { hidden: Set<string>; carriedUndone: boolean } {
  return { hidden: asInGame ? (NO_KEYS as Set<string>) : hidden, carriedUndone: asInGame };
}

/**
 * The moves a view draws: the decided ones with the move being made, and
 * `preview` laid over them. In the game view (`asInGame`) the game has no
 * move being made, so only `preview` is drawn: the objects the patch moves
 * stand back at their place, and an object it does not move, though a move
 * is being made on it, stands where the game has it.
 */
export function movesDrawn(
  drawn: ReadonlyMap<string, Move>,
  preview: ReadonlyMap<string, Move> | null,
  asInGame: boolean,
): Map<string, Move> {
  if (asInGame) {
    return new Map(preview ?? []);
  }
  return preview === null ? new Map(drawn) : new Map([...drawn, ...preview]);
}
