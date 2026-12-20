// The words that say an action failed, in English and German.

import type { Lang } from "./i18n";

export interface ActionTexts {
  /** Said where an action did not work out, with the reason it gave. */
  failed: (reason: string) => string;
  /** Said where the list of games could not be read. */
  gamesFailed: (reason: string) => string;
  /** Said where a path could not be put on the clipboard. */
  copyFailed: string;
  /** Said where a choice was refused because the stored patches are not read (yet). */
  bookUnread: string;
}

const en: ActionTexts = {
  failed: (reason) => `That did not work: ${reason}`,
  gamesFailed: (reason) => `The games could not be read: ${reason}`,
  copyFailed: "The path could not be copied.",
  bookUnread: "The patches are not read yet, so this choice was not kept. Reading them again.",
};

const de: ActionTexts = {
  failed: (reason) => `Das hat nicht geklappt: ${reason}`,
  gamesFailed: (reason) => `Die Spiele konnten nicht gelesen werden: ${reason}`,
  copyFailed: "Der Pfad konnte nicht kopiert werden.",
  bookUnread:
    "Die Patches sind noch nicht gelesen, deshalb wurde diese Auswahl nicht behalten. Sie werden erneut gelesen.",
};

export const actionTexts: Record<Lang, ActionTexts> = { en, de };
