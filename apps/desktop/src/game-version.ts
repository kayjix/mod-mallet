// The game's version in Automatic (ADR 0116, 0117): where the mod that is
// kept stands on an object of the game that the other mod swapped for
// another base object (a stone bridge for a wooden one), the object of the
// game comes back, as the game would have it without the other mod. This
// is the safe default of `automaticHooks.gameVersion`; every other case of
// taking back a version stays a question or the user's own click. Pure, so
// that a script can test it.

import type { MapPassage, ObjectRef, PassageGameObject } from "./generated/rendered-report";
import type { PatchChoices } from "./patch.ts";
import { passageRestores, type Restore, withRestores } from "./restores.ts";

/** An object of the game to bring back, with the version that returns. */
export interface GameVersionRestore {
  object: ObjectRef;
  restore: Restore;
  game: PassageGameObject;
}

/**
 * The objects of the game a passage brings back by default when side
 * `kept` stays: those the other side changed, that the kept side's parts
 * stand on, hang from or are set into, and that the other side swapped
 * for another base object. A version that switches the object off, or
 * that only moves it, is never taken without a question.
 */
export function safeGameVersion(passage: MapPassage, kept: 0 | 1): GameVersionRestore[] {
  const other = kept === 0 ? 1 : 0;
  return passageRestores(passage, kept).filter(({ game, restore }) => {
    return (
      game.changed[other] &&
      game.reliedOn[kept] &&
      !restore.off &&
      restore.name !== "" &&
      restore.name !== game.name
    );
  });
}

/**
 * What the game's version would bring back at a passage beyond the safe
 * default: the whole game's version, where it brings back more than
 * `safeGameVersion` of the kept side. Empty where there is nothing to ask.
 */
export function askedGameVersion(passage: MapPassage, kept: 0 | 1): GameVersionRestore[] {
  const safe = new Set(safeGameVersion(passage, kept).map(({ object }) => key(object)));
  const all = passageRestores(passage, "game");
  return all.some(({ object }) => !safe.has(key(object))) ? all : [];
}

const key = (object: ObjectRef) => `${object.plugin.toLowerCase()}|${object.localId}`;

/** The choices with the versions of `restores` taken back. */
export function withGameVersion(
  choices: PatchChoices,
  restores: readonly GameVersionRestore[],
): PatchChoices {
  return restores.length === 0 ? choices : withRestores(choices, [...restores]);
}
