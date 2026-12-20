// The texts of the window's frame (ADR 0048): the sidebar, the page of all
// games and the overview of one game. Kept apart from `i18n.ts`, like the
// other pages' texts, so that the pages can change side by side.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";

export interface JourneyTexts {
  navOverview: string;
  /** What clicking the game in the sidebar does. */
  gameCardHint: string;

  allGamesTitle: string;
  allGamesNote: string;
  switchTo: string;
  toOverview: string;
  lastScanAt: (when: string) => string;
  soon: string;
  startTasks: string;
  startSpots: string;
  startAssets: string;
  startPatch: string;
  /** What the name in the sidebar does. */
  brandHint: string;
  /** The name of the games page, as the top bar and the sidebar say it. */
  navGames: string;
  inUse: string;
  notScanned: string;
  /** Under the score of the game in use: it is the one of now. */
  scoreNow: string;
  /** Under the last score of another game: from which scan it is. */
  scoreAt: (when: string) => string;

  scanFirst: string;
  spotsWaiting: (count: number) => string;
  patchNone: string;
  assetsNone: string;
}

const en: JourneyTexts = {
  navOverview: "Overview",
  gameCardHint: "The overview of this game",

  allGamesTitle: "Games",
  allGamesNote: "Pick the game to work on. Each game has its own scan, tasks and patch.",
  switchTo: "Switch to this game",
  toOverview: "To the overview",
  lastScanAt: (when) => `scanned ${when}`,
  soon: "soon",
  startTasks: "Things to do",
  startSpots: "Collision spots to decide",
  startAssets: "Pairs of mods to compare",
  startPatch: "Objects hidden by the patch",
  brandHint: "Start: all games",
  navGames: "All games",
  inUse: "In use",
  notScanned: "Not scanned yet",
  scoreNow: "as it stands now",
  scoreAt: (when) => `scan of ${when}`,

  scanFirst: "Scan this game to see how it stands and what there is to do.",
  spotsWaiting: (count) => `${count} decided, not in the patch yet`,
  patchNone: "No patch in the game",
  assetsNone: "No two mods change the same textures, meshes or faces",
};

const de: JourneyTexts = {
  navOverview: "Übersicht",
  gameCardHint: "Die Übersicht dieses Spiels",

  allGamesTitle: "Spiele",
  allGamesNote:
    "Wähle das Spiel, an dem du arbeiten willst. Jedes Spiel hat seinen eigenen Scan, seine Aufgaben und seinen Patch.",
  switchTo: "Zu diesem Spiel wechseln",
  toOverview: "Zur Übersicht",
  lastScanAt: (when) => `geprüft ${when}`,
  soon: "bald",
  startTasks: "Aufgaben",
  startSpots: "Kollisionsstellen offen",
  startAssets: "Mod-Paare zu vergleichen",
  startPatch: "Objekte vom Patch ausgeblendet",
  brandHint: "Start: alle Spiele",
  navGames: "Alle Spiele",
  inUse: "In Arbeit",
  notScanned: "Noch nicht geprüft",
  scoreNow: "Stand jetzt",
  scoreAt: (when) => `Prüfung vom ${when}`,

  scanFirst: "Prüfe dieses Spiel, um zu sehen, wie es steht und was zu tun ist.",
  spotsWaiting: (count) => `${count} entschieden, noch nicht im Patch`,
  patchNone: "Kein Patch im Spiel",
  assetsNone: "Keine zwei Mods ändern dieselben Texturen, Modelle oder Gesichter",
};

export const journeyTexts: Record<Lang, JourneyTexts> = { en, de };

/** The frame's texts in the window's language. */
export function useJourneyTexts(): JourneyTexts {
  return journeyTexts[useSession().lang];
}
