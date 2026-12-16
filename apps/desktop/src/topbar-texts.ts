// The few words of the shell's top bar (ADR 0121).

import type { Lang } from "./i18n";

export interface TopBarTexts {
  /** The name of the breadcrumb for a screen reader. */
  youAreHere: string;
  /** The slot where the global search will sit, for a screen reader. */
  searchSlot: string;
  back: string;
  forward: string;
  /** The keys of back and forward, as a hint after their names. */
  keys: string;
  backTo: (label: string) => string;
  scanning: string;
  /** "Last scan" before the time. */
  lastScan: string;
  neverScanned: string;
}

export const topBarTexts: Record<Lang, TopBarTexts> = {
  en: {
    youAreHere: "You are here",
    searchSlot: "Search",
    back: "Back",
    forward: "Forward",
    keys: "Also with the mouse's side buttons, or Alt+Left and Alt+Right.",
    backTo: (label) => `Back to ${label}`,
    scanning: "Scanning",
    lastScan: "Last scan",
    neverScanned: "Not scanned yet",
  },
  de: {
    youAreHere: "Du bist hier",
    searchSlot: "Suche",
    back: "Zurück",
    forward: "Vorwärts",
    keys: "Auch mit den Seitentasten der Maus oder mit Alt+Links und Alt+Rechts.",
    backTo: (label) => `Zurück zu ${label}`,
    scanning: "Prüft",
    lastScan: "Letzte Prüfung",
    neverScanned: "Noch nicht geprüft",
  },
};
