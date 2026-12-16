// Which tab of the catalogue a set (an outfit) is listed under.

import type { Group } from "./catalogue-texts";

/** The parts of a set that decide where it is listed. */
export interface SetShape {
  worn: readonly unknown[];
  weapons: readonly unknown[];
  /** How many characters wear it. */
  characters: number;
}

/**
 * Whether a set belongs under the tab `group`: weapons for sets whose
 * wearers carry weapons, apparel for sets with worn pieces, characters for
 * sets some character wears; not under the items or the rest.
 */
export function setInGroup(set: SetShape, group: Group): boolean {
  switch (group) {
    case "weapons":
      return set.weapons.length > 0;
    case "apparel":
      return set.worn.length > 0;
    case "characters":
      return set.characters > 0;
    default:
      return false;
  }
}
