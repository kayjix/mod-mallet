// The words that say an action failed, in English and German.

import type { Lang } from "./i18n";

export interface ActionTexts {
  /** Said where an action did not work out, with the reason it gave. */
  failed: (reason: string) => string;
  /** Said where the list of games could not be read. */
  gamesFailed: (reason: string) => string;
  /** Said where a path could not be put on the clipboard. */
  copyFailed: string;
}

const en: ActionTexts = {
  failed: (reason) => `That did not work: ${reason}`,
  gamesFailed: (reason) => `The games could not be read: ${reason}`,
  copyFailed: "The path could not be copied.",
};

const de: ActionTexts = {
  failed: (reason) => `Das hat nicht geklappt: ${reason}`,
  gamesFailed: (reason) => `Die Spiele konnten nicht gelesen werden: ${reason}`,
  copyFailed: "Der Pfad konnte nicht kopiert werden.",
};

export const actionTexts: Record<Lang, ActionTexts> = { en, de };
