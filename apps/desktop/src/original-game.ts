// "Original game" on the one decision bar of a spot: neither mod's part
// stays, the place is as the game had it. A spot's choice hides one mod's
// parts; this hides the other mod's parts one by one on top of it, as a
// passage kept as the game has it does (ADR 0117). Kept apart from
// `Collisions.tsx`.

import { isTheGamesOwn } from "./game-plugins.ts";
import type { ObjectRef, SpotPart } from "./generated/rendered-report";
import {
  chooseObject,
  chooseSpot,
  forgetObjects,
  goesWithSide,
  type PatchChoices,
} from "./patch.ts";

/** The objects of `parts` that go when their side goes: not the game's own, not what must stay. */
export function goingObjects(parts: readonly SpotPart[]): ObjectRef[] {
  return parts
    .filter((part) => goesWithSide(part) && !isTheGamesOwn(part.object))
    .map((part) => part.object);
}

/**
 * The choices with neither mod's part left at a spot: the second mod's
 * parts go with the spot's choice, the first mod's one by one.
 */
export function chooseOriginalGame(
  choices: PatchChoices,
  key: string,
  first: readonly SpotPart[],
  second: string,
): PatchChoices {
  let next = chooseSpot(choices, key, second);
  for (const object of goingObjects(first)) {
    next = chooseObject(next, object, true);
  }
  return next;
}

/**
 * The choices with what {@link chooseOriginalGame} added taken back: the
 * first mod's parts are no longer hidden on their own, so that the choice
 * made next is the only one.
 */
export function releaseOriginalGame(
  choices: PatchChoices,
  first: readonly SpotPart[],
): PatchChoices {
  return forgetObjects(choices, goingObjects(first));
}

/**
 * Whether a spot is kept as the game had it: the second mod's parts go
 * with the spot, and every part of the first mod that may go is hidden.
 * `decided` is what the spot's decision names, `isHidden` what the patch
 * hides.
 */
export function isOriginalGame(
  decided: string | null | undefined,
  first: readonly SpotPart[],
  second: string,
  isHidden: (object: ObjectRef) => boolean,
): boolean {
  const going = goingObjects(first);
  return (
    typeof decided === "string" &&
    decided.toLowerCase() === second.toLowerCase() &&
    going.length > 0 &&
    going.every(isHidden)
  );
}
