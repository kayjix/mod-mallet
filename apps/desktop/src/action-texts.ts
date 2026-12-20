// The words that say an action failed, in English and German.

import type { Lang } from "./i18n";

export interface ActionTexts {
  /** Said where an action did not work out, with the reason it gave. */
  failed: (reason: string) => string;
  /** Said where the list of games could not be read. */
  gamesFailed: (reason: string) => string;
  /** Said where a path could not be put on the clipboard. */
  copyFailed: string;
  /** Said where a lookup a decision needs could not be read: nothing is hidden or kept meanwhile. */
  unknown: {
    ties: string;
    walks: string;
    chosenFiles: string;
    volumes: string;
    places: string;
    retry: string;
  };
}

const en: ActionTexts = {
  failed: (reason) => `That did not work: ${reason}`,
  gamesFailed: (reason) => `The games could not be read: ${reason}`,
  copyFailed: "The path could not be copied.",
  unknown: {
    ties: "What the game ties in here could not be read, so nothing is hidden for now.",
    walks: "Where characters walk here could not be read, so nothing is hidden for now.",
    chosenFiles: "The files you chose in Assets could not be read, so no file is replaced for now.",
    volumes: "How much room each side has could not be measured, so nothing is suggested.",
    places: "Some places could not be read, so they are left as they are.",
    retry: "Try again",
  },
};

const de: ActionTexts = {
  failed: (reason) => `Das hat nicht geklappt: ${reason}`,
  gamesFailed: (reason) => `Die Spiele konnten nicht gelesen werden: ${reason}`,
  copyFailed: "Der Pfad konnte nicht kopiert werden.",
  unknown: {
    ties: "Was das Spiel hier verknüpft, konnte nicht gelesen werden, darum wird vorerst nichts ausgeblendet.",
    walks:
      "Wo hier Figuren laufen, konnte nicht gelesen werden, darum wird vorerst nichts ausgeblendet.",
    chosenFiles:
      "Die unter Assets gewählten Dateien konnten nicht gelesen werden, darum wird vorerst keine Datei ersetzt.",
    volumes:
      "Wie viel Platz jede Seite hat, konnte nicht gemessen werden, darum wird nichts vorgeschlagen.",
    places: "Manche Orte konnten nicht gelesen werden, darum bleiben sie, wie sie sind.",
    retry: "Erneut versuchen",
  },
};

export const actionTexts: Record<Lang, ActionTexts> = { en, de };
