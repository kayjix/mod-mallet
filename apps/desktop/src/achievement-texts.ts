// The texts of the achievements, the mallet skins and the Steam line
// (package 19): a funny title and one short line each, in both languages.
// What earns one is in `achievements.ts`.

import type { Lang } from "./i18n";

/** The title and the line of one achievement. */
export interface AchievementText {
  title: string;
  line: string;
}

const en: Record<string, AchievementText> = {
  "first-scan": {
    title: "Look before you hammer",
    line: "Your first look at a setup is done.",
  },
  "first-patch": {
    title: "Hammer meets nail",
    line: "You wrote your first patch.",
  },
  "patch-in-game": {
    title: "Live on stage",
    line: "A patch of yours is in the game.",
  },
  "three-patches": {
    title: "Patch collector",
    line: "Three patches of your own, each with its own job.",
  },
  "spots-100": {
    title: "Centurion",
    line: "100 spots decided.",
  },
  "spots-1000": {
    title: "A thousand small mercies",
    line: "1000 spots decided. Skyrim is lighter for it.",
  },
  "all-tidy": {
    title: "Tidy as a Whiterun cupboard",
    line: "Every collision spot of the setup is decided.",
  },
  pathfinder: {
    title: "Every road leads somewhere",
    line: "Every broken path between mods is decided.",
  },
  "night-owl": {
    title: "Night owl",
    line: "You fixed your game after 3 a.m. Sleep is optional.",
  },
  "three-games": {
    title: "Many realms",
    line: "Three games managed with one mallet.",
  },
  "health-90": {
    title: "Serene",
    line: "Your setup is healthier than 90 out of 100.",
  },
  "health-100": {
    title: "Flawless",
    line: "A perfect 100. Frame it.",
  },
  comeback: {
    title: "From the brink",
    line: "From below 50 to over 80. What a comeback.",
  },
  "fix-run": {
    title: "Hands off the wheel",
    line: "You let Fix my Skyrim do a run on its own.",
  },
  "pair-whole": {
    title: "Settled out of court",
    line: "Two mods decided as a whole in one go.",
  },
  "first-move": {
    title: "Feng shui",
    line: "You moved your first object.",
  },
  "door-merge": {
    title: "Door to door",
    line: "You merged your first stacked doors.",
  },
  "place-checked": {
    title: "Boots on the ground",
    line: "You looked at a place in the game and found it fine.",
  },
  "ten-places-checked": {
    title: "Inspector Mallet",
    line: "Ten places checked in the game.",
  },
  "first-duel": {
    title: "Judge of files",
    line: "You decided your first duel between two files.",
  },
  "ten-duels": {
    title: "Referee",
    line: "Ten file duels decided.",
  },
  regular: {
    title: "A regular",
    line: "You came back on seven different days.",
  },
  "secret-game": {
    title: "Found the hideout",
    line: "You found the game hidden in Mal.",
  },
  "game-distance-100": {
    title: "Long throw",
    line: "100 metres in the hidden game.",
  },
};

const de: Record<string, AchievementText> = {
  "first-scan": {
    title: "Erst schauen, dann hämmern",
    line: "Dein erster Blick auf ein Setup ist geschafft.",
  },
  "first-patch": {
    title: "Hammer trifft Nagel",
    line: "Du hast deinen ersten Patch geschrieben.",
  },
  "patch-in-game": {
    title: "Live auf der Bühne",
    line: "Ein Patch von dir ist im Spiel.",
  },
  "three-patches": {
    title: "Patch-Sammler",
    line: "Drei eigene Patches, jeder mit seiner Aufgabe.",
  },
  "spots-100": {
    title: "Zenturio",
    line: "100 Stellen entschieden.",
  },
  "spots-1000": {
    title: "Tausend kleine Gefallen",
    line: "1000 Stellen entschieden. Skyrim ist dadurch leichter.",
  },
  "all-tidy": {
    title: "Ordentlich wie ein Schrank in Weißlauf",
    line: "Jede Überschneidung deines Setups ist entschieden.",
  },
  pathfinder: {
    title: "Alle Wege führen irgendwohin",
    line: "Jeder kaputte Weg zwischen Mods ist entschieden.",
  },
  "night-owl": {
    title: "Nachteule",
    line: "Du hast dein Spiel nach 3 Uhr nachts repariert. Schlaf ist optional.",
  },
  "three-games": {
    title: "Viele Reiche",
    line: "Drei Spiele mit einem Hammer verwaltet.",
  },
  "health-90": {
    title: "Gelassen",
    line: "Dein Setup ist gesünder als 90 von 100.",
  },
  "health-100": {
    title: "Makellos",
    line: "Glatte 100. Rahmen lassen.",
  },
  comeback: {
    title: "Vom Abgrund zurück",
    line: "Von unter 50 auf über 80. Was für ein Comeback.",
  },
  "fix-run": {
    title: "Hände weg vom Steuer",
    line: "Du hast „Mein Skyrim reparieren“ allein laufen lassen.",
  },
  "pair-whole": {
    title: "Außergerichtlich geeinigt",
    line: "Zwei Mods auf einen Schlag als Ganzes entschieden.",
  },
  "first-move": {
    title: "Feng-Shui",
    line: "Du hast dein erstes Objekt verschoben.",
  },
  "door-merge": {
    title: "Tür an Tür",
    line: "Du hast deine ersten gestapelten Türen zusammengelegt.",
  },
  "place-checked": {
    title: "Stiefel auf dem Boden",
    line: "Du hast dir einen Ort im Spiel angesehen und für gut befunden.",
  },
  "ten-places-checked": {
    title: "Inspektor Hammer",
    line: "Zehn Orte im Spiel geprüft.",
  },
  "first-duel": {
    title: "Richter über Dateien",
    line: "Du hast dein erstes Duell zwischen zwei Dateien entschieden.",
  },
  "ten-duels": {
    title: "Schiedsrichter",
    line: "Zehn Datei-Duelle entschieden.",
  },
  regular: {
    title: "Stammgast",
    line: "Du warst an sieben verschiedenen Tagen da.",
  },
  "secret-game": {
    title: "Versteck gefunden",
    line: "Du hast das Spiel entdeckt, das in Mal steckt.",
  },
  "game-distance-100": {
    title: "Weiter Wurf",
    line: "100 Meter im versteckten Spiel.",
  },
};

/** The texts of the achievements by language. */
export const achievementText: Record<Lang, Record<string, AchievementText>> = { en, de };

/** The texts of the window around the achievements. */
export interface AchievementUiTexts {
  /** The tab in the settings. */
  tab: string;
  /** The toast's heading. */
  earnedToast: string;
  /** The toast's button to close it. */
  close: string;
  /** How many are earned. */
  count: (earned: number, total: number) => string;
  /** The date an achievement was earned. */
  earnedOn: (date: string) => string;
  /** The label of a locked one. */
  locked: string;
  /** The skins. */
  skinsTitle: string;
  skinsNote: string;
  skinFree: string;
  skinUnlockedBy: (title: string) => string;
  skinLockedBy: (title: string) => string;
  skinPick: (name: string) => string;
  /** Steam. */
  steamTitle: string;
  steamNote: string;
  steamOn: string;
  steamOff: string;
  steamLine: (game: string, earned: number, total: number, missing: string[]) => string;
  steamUnavailable: string;
  steamLoading: string;
}

const uiEn: AchievementUiTexts = {
  tab: "Achievements",
  earnedToast: "Achievement earned",
  close: "Close",
  count: (earned, total) => `${earned} of ${total} earned`,
  earnedOn: (date) => `Earned ${date}`,
  locked: "Not earned yet",
  skinsTitle: "Mallet skins",
  skinsNote:
    "Mal and every hammer in the window wear the skin you pick. Some are free, some are earned.",
  skinFree: "Free",
  skinUnlockedBy: (title) => `Earned with “${title}”`,
  skinLockedBy: (title) => `Earn “${title}” to unlock`,
  skinPick: (name) => `Use the ${name} skin`,
  steamTitle: "Steam achievements",
  steamNote:
    "Shows on the overview how many of the game's Steam achievements you have. Read from Steam's files on this computer; nothing is sent and nothing is unlocked in Steam.",
  steamOn: "On",
  steamOff: "Off",
  steamLine: (game, earned, total, missing) => {
    if (earned >= total) {
      return `All ${total} achievements in ${game} - you did it all.`;
    }
    if (total - earned === 1) {
      return missing.length === 1 && missing[0] !== undefined
        ? `${earned} of ${total} achievements in ${game} - only “${missing[0]}” is left`
        : `${earned} of ${total} achievements in ${game} - only one left`;
    }
    return `${earned} of ${total} achievements in ${game} - ${total - earned} to go`;
  },
  steamUnavailable: "Steam's files for this game could not be read, so there is nothing to show.",
  steamLoading: "Reading Steam's files",
};

const uiDe: AchievementUiTexts = {
  tab: "Erfolge",
  earnedToast: "Erfolg erreicht",
  close: "Schließen",
  count: (earned, total) => `${earned} von ${total} erreicht`,
  earnedOn: (date) => `Erreicht am ${date}`,
  locked: "Noch nicht erreicht",
  skinsTitle: "Hammer-Skins",
  skinsNote:
    "Mal und jeder Hammer im Fenster tragen den Skin, den du wählst. Manche sind frei, manche verdient man sich.",
  skinFree: "Frei",
  skinUnlockedBy: (title) => `Verdient mit „${title}“`,
  skinLockedBy: (title) => `Schalte „${title}“ frei, um ihn zu bekommen`,
  skinPick: (name) => `Skin ${name} verwenden`,
  steamTitle: "Steam-Erfolge",
  steamNote:
    "Zeigt auf der Übersicht, wie viele der Steam-Erfolge des Spiels du hast. Gelesen aus den Steam-Dateien auf diesem Rechner; nichts wird gesendet und nichts in Steam freigeschaltet.",
  steamOn: "An",
  steamOff: "Aus",
  steamLine: (game, earned, total, missing) => {
    if (earned >= total) {
      return `Alle ${total} Erfolge in ${game} - du hast alles geschafft.`;
    }
    if (total - earned === 1) {
      return missing.length === 1 && missing[0] !== undefined
        ? `${earned} von ${total} Erfolgen in ${game} - nur „${missing[0]}“ fehlt noch`
        : `${earned} von ${total} Erfolgen in ${game} - nur einer fehlt noch`;
    }
    return `${earned} von ${total} Erfolgen in ${game} - noch ${total - earned} offen`;
  },
  steamUnavailable:
    "Die Steam-Dateien für dieses Spiel ließen sich nicht lesen, darum gibt es nichts zu zeigen.",
  steamLoading: "Steam-Dateien werden gelesen",
};

/** The window's texts of the achievements by language. */
export const achievementUiTexts: Record<Lang, AchievementUiTexts> = { en: uiEn, de: uiDe };

/** The mallet skins' names by language. */
export const skinNames: Record<Lang, Record<string, string>> = {
  en: {
    classic: "Classic",
    oak: "Oak and night",
    sunset: "Sunset",
    glass: "Glass",
    dwarven: "Dwarven metal",
    ebony: "Ebony",
    gold: "Golden",
    frost: "Frost",
  },
  de: {
    classic: "Klassik",
    oak: "Eiche und Nacht",
    sunset: "Abendrot",
    glass: "Glas",
    dwarven: "Zwergenmetall",
    ebony: "Ebenholz",
    gold: "Golden",
    frost: "Frost",
  },
};
