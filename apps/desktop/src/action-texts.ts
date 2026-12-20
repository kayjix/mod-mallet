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
  /** Said where a lookup a decision needs could not be read: nothing is hidden or kept meanwhile. */
  unknown: {
    ties: string;
    walks: string;
    anchors: string;
    retry: string;
    /** The plugins that could not be read, after the notice. */
    unreadable: (plugins: string) => string;
  };
}

const en: ActionTexts = {
  failed: (reason) => `That did not work: ${reason}`,
  gamesFailed: (reason) => `The games could not be read: ${reason}`,
  copyFailed: "The path could not be copied.",
  bookUnread: "The patches are not read yet, so this choice was not kept. Reading them again.",
  unknown: {
    ties: "What the game ties in here could not be read, so nothing is hidden for now.",
    walks: "Where characters walk here could not be read, so nothing is hidden for now.",
    anchors:
      "What the game relies on here could not be read, so only the marks on the objects are used.",
    retry: "Try again",
    unreadable: (plugins) => `Could not be read: ${plugins}`,
  },
};

const de: ActionTexts = {
  failed: (reason) => `Das hat nicht geklappt: ${reason}`,
  gamesFailed: (reason) => `Die Spiele konnten nicht gelesen werden: ${reason}`,
  copyFailed: "Der Pfad konnte nicht kopiert werden.",
  bookUnread:
    "Die Patches sind noch nicht gelesen, deshalb wurde diese Auswahl nicht behalten. Sie werden erneut gelesen.",
  unknown: {
    ties: "Was das Spiel hier verknüpft, konnte nicht gelesen werden, darum wird vorerst nichts ausgeblendet.",
    walks:
      "Wo hier Figuren laufen, konnte nicht gelesen werden, darum wird vorerst nichts ausgeblendet.",
    anchors:
      "Worauf sich das Spiel hier verlässt, konnte nicht gelesen werden, darum gelten nur die Markierungen an den Objekten.",
    retry: "Erneut versuchen",
    unreadable: (plugins) => `Nicht lesbar: ${plugins}`,
  },
};

export const actionTexts: Record<Lang, ActionTexts> = { en, de };
