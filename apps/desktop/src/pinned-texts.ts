// The words of the pinned list (package 6), in English and German.

import type { Lang } from "./i18n";

export interface PinnedTexts {
  nav: string;
  title: string;
  button: (count: number) => string;
  empty: string;
  emptyHint: string;
  intro: string;
  open: string;
  showOnMap: string;
  unpin: string;
  placeFile: string;
  more: (count: number) => string;
  overview: string;
}

const en: PinnedTexts = {
  nav: "Pinned",
  title: "Pinned to solve later",
  button: (count) => (count === 1 ? "1 pinned" : `${count} pinned`),
  empty: "Nothing is pinned.",
  emptyHint:
    "Pin a collision with the pin button beside it to find it here again. A pin goes away once its spot is decided.",
  intro:
    "Spots you marked to solve yourself later. They stay open and the patch ignores them until you decide each.",
  open: "Decide",
  showOnMap: "Show on map",
  unpin: "Unpin",
  placeFile: "Place file",
  more: (count) => `${count} more`,
  overview: "Pinned for later",
};

const de: PinnedTexts = {
  nav: "Gemerkt",
  title: "Zum späteren Lösen gemerkt",
  button: (count) => (count === 1 ? "1 gemerkt" : `${count} gemerkt`),
  empty: "Nichts ist gemerkt.",
  emptyHint:
    "Merk dir eine Kollision mit dem Pin-Knopf daneben, um sie hier wiederzufinden. Der Pin verschwindet, sobald die Stelle entschieden ist.",
  intro:
    "Stellen, die du dir gemerkt hast, um sie später selbst zu lösen. Sie bleiben offen und der Patch beachtet sie nicht, bis du jede entscheidest.",
  open: "Entscheiden",
  showOnMap: "Auf der Karte zeigen",
  unpin: "Nicht mehr merken",
  placeFile: "Ort-Akte",
  more: (count) => `${count} weitere`,
  overview: "Zum Später gemerkt",
};

export const pinnedTexts: Record<Lang, PinnedTexts> = { en, de };
