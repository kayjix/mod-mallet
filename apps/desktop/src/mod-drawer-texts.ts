// The texts of a mod's side panel on the Mods page (package 7.11).

import { useSession } from "./Actions";
import type { Lang } from "./i18n";
import type { ModTab } from "./mod-state";

export interface ModDrawerTexts {
  /** What the panel is, for a screen reader: "Details of ‹mod›". */
  label: (mod: string) => string;
  close: string;
  tabs: Record<ModTab, string>;
  /** What the tabs choose between, for a screen reader. */
  tabsLabel: string;
  /** What a tab with nothing in it says. */
  empty: Record<"findings" | "collisions" | "overridden", string>;
}

const en: ModDrawerTexts = {
  label: (mod) => `Details of ${mod}`,
  close: "Close",
  tabs: {
    findings: "Findings",
    collisions: "Collisions",
    overridden: "Overridden",
    dependencies: "Dependencies",
    trouble: "Trouble",
  },
  tabsLabel: "What to show about the mod",
  empty: {
    findings: "Mod Mallet found nothing wrong with this mod.",
    collisions: "This mod collides with no other mod.",
    overridden: "Nothing of this mod is covered by another, and it covers nothing of another.",
  },
};

const de: ModDrawerTexts = {
  label: (mod) => `Einzelheiten zu ${mod}`,
  close: "Schließen",
  tabs: {
    findings: "Befunde",
    collisions: "Kollisionen",
    overridden: "Überschrieben",
    dependencies: "Abhängigkeiten",
    trouble: "Ärger",
  },
  tabsLabel: "Was zur Mod gezeigt wird",
  empty: {
    findings: "Mod Mallet hat an dieser Mod nichts Auffälliges gefunden.",
    collisions: "Diese Mod kollidiert mit keiner anderen.",
    overridden:
      "Nichts von dieser Mod wird von einer anderen verdeckt, und sie verdeckt nichts von einer anderen.",
  },
};

export const modDrawerTexts: Record<Lang, ModDrawerTexts> = { en, de };

/** The texts in the window's language. */
export function useModDrawerTexts(): ModDrawerTexts {
  return modDrawerTexts[useSession().lang];
}
