// Texts of the floor control of the interior views: kept apart from
// `i18n.ts`, as every package does.

import type { Lang } from "./i18n";

export interface FloorTexts {
  /** "Floor 2 of 3". */
  floor: (number: number, count: number) => string;
  /** The buttons, with their keys as bound now ("" leaves one out). */
  up: (key: string) => string;
  down: (key: string) => string;
  all: string;
  allHint: string;
  /** What the control is, for a screen reader. */
  group: string;
}

const keyed = (what: string, key: string) => (key === "" ? what : `${what} (${key})`);

export const floorTexts: Record<Lang, FloorTexts> = {
  en: {
    floor: (number, count) => `Floor ${number} of ${count}`,
    up: (key) => keyed("Paths of the floor above", key),
    down: (key) => keyed("Paths of the floor below", key),
    all: "All floors",
    allHint:
      "Show the paths of every floor at once. They show through the ceilings, which makes them hard to read.",
    group: "Floor of the paths",
  },
  de: {
    floor: (number, count) => `Stockwerk ${number} von ${count}`,
    up: (key) => keyed("Wege des Stockwerks darüber", key),
    down: (key) => keyed("Wege des Stockwerks darunter", key),
    all: "Alle Stockwerke",
    allHint:
      "Die Wege aller Stockwerke auf einmal zeigen. Sie scheinen durch die Decken und sind dann schwer zu lesen.",
    group: "Stockwerk der Wege",
  },
};
