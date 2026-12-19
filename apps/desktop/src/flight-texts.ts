// Texts of free flight in the 3D views, kept apart from `i18n.ts`.

import type { Lang } from "./i18n";

export interface FlightTexts {
  /** The camera button's tooltip with the keys as bound now: "Fly freely (L): …". */
  tool: (key: string, keys: string) => string;
  /** The same while the flight is on: what leaves it. */
  toolOn: (key: string) => string;
  /** The keys of the flight in one line for the tooltip. */
  keysLine: (move: string, vertical: string, fast: string) => string;
}

export const flightTexts: Record<Lang, FlightTexts> = {
  en: {
    tool: (key, keys) => `Fly freely${key}: ${keys}`,
    toolOn: (key) => `Stop flying${key}: back to turning round the point in front of you`,
    keysLine: (move, vertical, fast) =>
      `${move} fly, ${vertical} up and down, hold the left mouse button to look around, the wheel sets the speed, ${fast} flies faster`,
  },
  de: {
    tool: (key, keys) => `Frei fliegen${key}: ${keys}`,
    toolOn: (key) => `Flug beenden${key}: zurück zum Drehen um den Punkt vor dir`,
    keysLine: (move, vertical, fast) =>
      `${move} fliegen, ${vertical} hoch und runter, linke Maustaste halten zum Umsehen, das Mausrad stellt die Geschwindigkeit ein, ${fast} fliegt schneller`,
  },
};
