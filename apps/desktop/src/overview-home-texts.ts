// The texts of the overview as the home of a game: the two big
// buttons, the pinned spots, the places the lower tiles lead to.

import type { Lang } from "./i18n";

export interface OverviewHomeTexts {
  fixMine: string;
  fixMineHint: string;
  fixOne: string;
  fixOneHint: string;
  continueAt: (step: string) => string;
  pinned: (count: number) => string;
  pinnedOpen: string;
  morePages: string;
}

const en: OverviewHomeTexts = {
  fixMine: "Fix my Skyrim",
  fixMineHint:
    "Opens Step by step in Automatic, after a warning you have to read: Mod Mallet decides what is safe and lists the rest.",
  fixOne: "Just fix one thing",
  fixOneHint: "Search for a place, a mod or an object and deal with just that.",
  continueAt: (step) => `Carry on with Step by step: ${step}`,
  pinned: (count) =>
    count === 1 ? "1 spot pinned to solve yourself" : `${count} spots pinned to solve yourself`,
  pinnedOpen: "Open the first",
  morePages: "More",
};

const de: OverviewHomeTexts = {
  fixMine: "Mein Skyrim reparieren",
  fixMineHint:
    "Öffnet Step by step im Automatik-Modus, nach einer Warnung, die du lesen musst: Mod Mallet entscheidet, was sicher ist, und listet den Rest auf.",
  fixOne: "Nur eine Sache fixen",
  fixOneHint: "Such einen Ort, eine Mod oder ein Objekt und kümmere dich nur darum.",
  continueAt: (step) => `Mit Step by step weitermachen: ${step}`,
  pinned: (count) =>
    count === 1 ? "1 Stelle zum Selbstlösen gemerkt" : `${count} Stellen zum Selbstlösen gemerkt`,
  pinnedOpen: "Die erste öffnen",
  morePages: "Mehr",
};

export const overviewHomeTexts: Record<Lang, OverviewHomeTexts> = { en, de };
