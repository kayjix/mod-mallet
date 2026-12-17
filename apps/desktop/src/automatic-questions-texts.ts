// Texts of the questions that start "Fix my Skyrim" (`automatic-questions`),
// and the lines the run says about the answers it carried out.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";

export interface AutomaticQuestionTexts {
  /** The heading of the list. */
  title: (count: number) => string;
  /** Tooltip beside it. */
  info: string;
  start: string;
  startHint: string;
  notNow: string;
  preparing: string;
  /** A mod that makes trouble. */
  modAsk: (name: string) => string;
  remove: string;
  removeHint: string;
  slim: string;
  slimHint: string;
  keep: string;
  keepHint: string;
  /** A pair of mods. */
  pairAsk: (first: string, second: string) => string;
  prefer: (mod: string) => string;
  both: string;
  bothHint: string;
  later: string;
  laterHint: string;
  hardPlaces: (count: number) => string;
  /** The game's version. */
  gameAsk: (first: string, second: string, objects: number) => string;
  gameYes: string;
  gameYesHint: string;
  gameNo: string;
  /** Moving apart. */
  apartAsk: (first: string, second: string, metres: number) => string;
  apartYes: string;
  apartYesHint: string;
  apartNo: string;
  /** Paths rated okay. */
  pathsAsk: (place: string) => string;
  pathsYes: string;
  pathsYesHint: string;
  pathsNo: string;
  /** What the run says about the answers it carried out. */
  carried: (counts: {
    removed: number;
    slimmed: number;
    rules: number;
    restored: number;
    moved: number;
    paths: number;
  }) => string;
  noAnswers: string;
  gameBack: (count: number) => string;
  removeNotAsked: (count: number) => string;
  /** The in-game check list after the run. */
  checkTitle: string;
}

const en: AutomaticQuestionTexts = {
  title: (count) =>
    count === 1 ? "1 question before the run" : `${count} questions before the run`,
  info: "Mod Mallet decides everything else on its own, the careful way. Whatever you answer here is part of the run, and one button takes the whole run back.",
  start: "Start the run",
  startHint: "Carries out your answers, then goes through every step.",
  notNow: "Not now",
  preparing: "Looking at your setup for what to ask…",
  modAsk: (name) => `${name} makes a lot of trouble`,
  remove: "Remove",
  removeHint: "Asks Vortex to switch the mod off. Switching it on again takes it back.",
  slim: "Slim down",
  slimHint:
    "Hides this mod's objects where they collide with another mod's, and takes back its changes to paths there. Nothing is deleted.",
  keep: "Keep",
  keepHint: "Leave the mod as it is.",
  pairAsk: (first, second) => `${first} or ${second}?`,
  prefer: (mod) => `Prefer ${mod}`,
  both: "Keep both",
  bothHint: "Neither mod is hidden at these places.",
  later: "Decide later",
  laterHint: "The run leaves these places open for Guided.",
  hardPlaces: (count) =>
    count === 1 ? "1 place without a clear side" : `${count} places without a clear side`,
  gameAsk: (first, second, objects) =>
    `${first} and ${second} both change ${objects === 1 ? "1 object" : `${objects} objects`} of the original game. Should the original game's version apply there?`,
  gameYes: "Use the original game",
  gameYesHint: "Puts the objects as the game would have them without either mod.",
  gameNo: "Keep the mods' version",
  apartAsk: (first, second, metres) => `Move ${first} and ${second} about ${metres} m apart?`,
  apartYes: "Move apart",
  apartYesHint: "Moves one side by the proposed distance; nothing is hidden.",
  apartNo: "Leave",
  pathsAsk: (place) => `Build paths at ${place}?`,
  pathsYes: "Build",
  pathsYesHint: "Rated okay: it covers most of the ground but not every door is reached.",
  pathsNo: "Leave",
  carried: (c) => {
    const parts = [
      c.removed > 0 && (c.removed === 1 ? "1 mod to remove" : `${c.removed} mods to remove`),
      c.slimmed > 0 && (c.slimmed === 1 ? "1 mod slimmed down" : `${c.slimmed} mods slimmed down`),
      c.rules > 0 && (c.rules === 1 ? "1 pair answered" : `${c.rules} pairs answered`),
      c.restored > 0 && `${c.restored} objects of the game brought back`,
      c.moved > 0 && `${c.moved} objects moved apart`,
      c.paths > 0 && (c.paths === 1 ? "1 path built" : `${c.paths} paths built`),
    ].filter((part): part is string => part !== false);
    return parts.length === 0 ? "" : `Your answers: ${parts.join(", ")}.`;
  },
  noAnswers: "No questions: everything was clear.",
  gameBack: (count) =>
    count === 1
      ? "1 object of the game brought back as the game had it"
      : `${count} objects of the game brought back as the game had them`,
  removeNotAsked: (count) =>
    count === 1
      ? "1 mod to remove, left for you: Vortex is not linked"
      : `${count} mods to remove, left for you: Vortex is not linked`,
  checkTitle: "Try it in the game",
};

const de: AutomaticQuestionTexts = {
  title: (count) => (count === 1 ? "1 Frage vor dem Lauf" : `${count} Fragen vor dem Lauf`),
  info: "Alles andere entscheidet Mod Mallet allein, auf die vorsichtige Art. Was du hier antwortest, gehört zum Lauf, und ein Knopf nimmt den ganzen Lauf zurück.",
  start: "Lauf starten",
  startHint: "Setzt deine Antworten um und geht dann jeden Schritt durch.",
  notNow: "Jetzt nicht",
  preparing: "Mod Mallet sucht, was es fragen muss …",
  modAsk: (name) => `${name} macht viel Ärger`,
  remove: "Entfernen",
  removeHint: "Bittet Vortex, die Mod auszuschalten. Wieder einschalten nimmt es zurück.",
  slim: "Abspecken",
  slimHint:
    "Versteckt die Objekte dieser Mod dort, wo sie mit denen einer anderen kollidieren, und nimmt ihre Änderungen an den Wegen dort zurück. Nichts wird gelöscht.",
  keep: "Behalten",
  keepHint: "Die Mod bleibt, wie sie ist.",
  pairAsk: (first, second) => `${first} oder ${second}?`,
  prefer: (mod) => `${mod} bevorzugen`,
  both: "Beide behalten",
  bothHint: "An diesen Orten wird keine der beiden Mods versteckt.",
  later: "Später entscheiden",
  laterHint: "Der Lauf lässt diese Orte für Geführt offen.",
  hardPlaces: (count) =>
    count === 1 ? "1 Ort ohne klare Seite" : `${count} Orte ohne klare Seite`,
  gameAsk: (first, second, objects) =>
    `${first} und ${second} verändern beide ${objects === 1 ? "1 Objekt" : `${objects} Objekte`} des ursprünglichen Spiels. Soll dort die Version des ursprünglichen Spiels gelten?`,
  gameYes: "Ursprüngliches Spiel nehmen",
  gameYesHint: "Stellt die Objekte so hin, wie das Spiel sie ohne beide Mods hätte.",
  gameNo: "Version der Mods behalten",
  apartAsk: (first, second, metres) =>
    `${first} und ${second} um etwa ${metres} m auseinanderschieben?`,
  apartYes: "Auseinanderschieben",
  apartYesHint: "Schiebt eine Seite um die vorgeschlagene Strecke; nichts wird versteckt.",
  apartNo: "Lassen",
  pathsAsk: (place) => `Bei ${place} Wege bauen?`,
  pathsYes: "Bauen",
  pathsYesHint:
    "Ordentlich bewertet: Es deckt das meiste des Bodens ab, aber nicht jede Tür wird erreicht.",
  pathsNo: "Lassen",
  carried: (c) => {
    const parts = [
      c.removed > 0 && (c.removed === 1 ? "1 Mod zu entfernen" : `${c.removed} Mods zu entfernen`),
      c.slimmed > 0 && (c.slimmed === 1 ? "1 Mod abgespeckt" : `${c.slimmed} Mods abgespeckt`),
      c.rules > 0 && (c.rules === 1 ? "1 Paar beantwortet" : `${c.rules} Paare beantwortet`),
      c.restored > 0 && `${c.restored} Objekte des Spiels zurückgeholt`,
      c.moved > 0 && `${c.moved} Objekte auseinandergeschoben`,
      c.paths > 0 && (c.paths === 1 ? "1 Weg gebaut" : `${c.paths} Wege gebaut`),
    ].filter((part): part is string => part !== false);
    return parts.length === 0 ? "" : `Deine Antworten: ${parts.join(", ")}.`;
  },
  noAnswers: "Keine Fragen: Alles war klar.",
  gameBack: (count) =>
    count === 1
      ? "1 Objekt des Spiels so zurückgeholt, wie das Spiel es hatte"
      : `${count} Objekte des Spiels so zurückgeholt, wie das Spiel sie hatte`,
  removeNotAsked: (count) =>
    count === 1
      ? "1 Mod zu entfernen, bleibt dir überlassen: Vortex ist nicht verbunden"
      : `${count} Mods zu entfernen, bleibt dir überlassen: Vortex ist nicht verbunden`,
  checkTitle: "Im Spiel ausprobieren",
};

export const automaticQuestionTexts: Record<Lang, AutomaticQuestionTexts> = { en, de };

/** The texts in the window's language. */
export function useAutomaticQuestionTexts(): AutomaticQuestionTexts {
  return automaticQuestionTexts[useSession().lang];
}
