// The words of the cores choice in the settings for "Mallet your world":
// its label and tooltip. The three answers are the module's own words.

import type { Lang } from "./i18n";

export interface PathsWorldCoresTexts {
  label: string;
  note: string;
}

const en: PathsWorldCoresTexts = {
  label: "Cores for Mallet your world",
  note: "How many cores a run of Mallet your world may use at first: few (2), half, or all. It always works at low priority, so the game and this window stay smooth. You can still change it in the module for one run.",
};

const de: PathsWorldCoresTexts = {
  label: "Kerne für Mallet your world",
  note: "Wie viele Kerne ein Lauf von Mallet your world zuerst nutzen darf: wenige (2), die Hälfte oder alle. Er arbeitet immer mit niedriger Priorität, damit das Spiel und dieses Fenster flüssig bleiben. Im Modul kannst du es für einen Lauf noch ändern.",
};

export const pathsWorldCoresTexts: Record<Lang, PathsWorldCoresTexts> = { en, de };
