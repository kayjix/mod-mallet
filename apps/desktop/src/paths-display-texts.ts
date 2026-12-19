// Texts of the switches for what the page of paths draws of the nets that
// lie over each other, kept apart from `i18n.ts`.

import type { Lang } from "./i18n";
import type { NetsMode } from "./paths-display";

export interface PathsDisplayTexts {
  /** The button for the nets: where they stand now and what a click shows next. */
  nets: (now: string, next: string) => string;
  /** The modes, as they complete "Paths over each other: …". */
  modes: Record<NetsMode, string>;
  /** The switch for what a repair takes out. */
  hideTakenOut: string;
}

export const pathsDisplayTexts: Record<Lang, PathsDisplayTexts> = {
  en: {
    nets: (now, next) => `Paths lying over each other: ${now}. Click to show ${next}`,
    modes: { all: "all of them", repair: "only the repair's", game: "only the game's" },
    hideTakenOut: "Leave out the paths the repair takes out, so that only the new ones show",
  },
  de: {
    nets: (now, next) => `Übereinanderliegende Wege: ${now}. Klick zeigt ${next}`,
    modes: { all: "alle", repair: "nur die der Reparatur", game: "nur die des Spiels" },
    hideTakenOut:
      "Die Wege weglassen, die die Reparatur herausnimmt, damit nur die neuen zu sehen sind",
  },
};
