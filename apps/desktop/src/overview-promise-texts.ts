// The texts of the overview as a greeting with a promise (package 10): the
// greeting by situation, the two promise cards, the forecast ladder, what
// waits for the user and the menu of the head. No mod or plugin names here:
// the overview speaks in player words.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";

export interface PromiseTexts {
  /** Mal's greeting before there is a scan. */
  greetScan: (game: string) => string;
  /** The default greeting. */
  greet: (game: string) => string;
  /** When the game is likely to crash. */
  greetCrash: (game: string) => string;
  /** When only a few things are left. */
  greetAlmost: (left: number) => string;
  /** When nothing waits. */
  greetDone: (game: string) => string;

  /** Under the primary card; with the forecast where it promises something. */
  fixMineBody: (now: number, after: number | null) => string;
  fixOneBody: string;
  continueAt: (step: string) => string;

  ladderNow: string;
  ladderClick: string;
  ladderHelp: string;
  /** "about 70" */
  about: (score: number) => string;
  /** A row of the ladder: what it is about. */
  rowSpots: string;
  rowWaiting: string;
  rowCount: (from: number, to: number) => string;
  rowPoints: (from: number, to: number) => string;
  stubborn: (count: number) => string;
  noRows: string;
  forecastNote: string;

  waitsTitle: string;
  waitsNothing: string;
  waitSpots: string;
  waitFiles: string;
  waitPaths: string;
  waitChecks: string;
  everything: string;
  everythingTitle: string;

  more: string;
  readTitle: string;
  close: string;
  /** A line of the run's report: the promise and what came of it. */
  forecastVsReal: (promised: number, real: number) => string;
  versionDismiss: string;
}

const en: PromiseTexts = {
  greetScan: (game) => `Hi! Let's take a look at your ${game || "game"}.`,
  greet: (game) => `Hi! Let's repair your ${game}.`,
  greetCrash: (game) => `Hi! Your ${game} is likely to crash. Let's repair it.`,
  greetAlmost: (left) =>
    left === 1 ? "Almost there - one thing left." : `Almost there - ${left} things left.`,
  greetDone: (game) => `Your ${game} is in good shape. Nothing needs you.`,

  fixMineBody: (now, after) =>
    after === null
      ? "One click, a few questions. Mod Mallet does what is safe."
      : `One click, a few questions. Afterwards about ${after} instead of ${now}.`,
  fixOneBody: "Something bothers you? Tell me where.",
  continueAt: (step) => `Carry on with Step by step: ${step}`,

  ladderNow: "Now",
  ladderClick: "After one click",
  ladderHelp: "With your help",
  about: (score) => `about ${score}`,
  rowSpots: "Places where two mods overlap",
  rowWaiting: "Decided places that are not in the game yet",
  rowCount: (from, to) => `${from} → ${to}`,
  rowPoints: (from, to) => `−${from} → −${to}`,
  stubborn: (count) =>
    count === 1
      ? "One thing stays: it sits in the mod itself. That is fine, the game stays playable."
      : `${count} things stay: they sit in the mods themselves. That is fine, the game stays playable.`,
  noRows: "Nothing lowers the score.",
  forecastNote:
    "A forecast, not a promise: it follows the rules of the automatic run and is rounded to 5. After a run the report shows the real number next to it.",

  waitsTitle: "What waits for you",
  waitsNothing: "Nothing waits for you.",
  waitSpots: "Places where you choose how it looks",
  waitFiles: "Pairs of files to choose between",
  waitPaths: "Paths between places to check",
  waitChecks: "Places to check in the game",
  everything: "Everything that is open",
  everythingTitle: "Everything that is open",

  more: "More",
  readTitle: "What was read",
  close: "Close",
  forecastVsReal: (promised, real) => `Forecast: about ${promised}. Real: ${real}.`,
  versionDismiss: "Got it",
};

const de: PromiseTexts = {
  greetScan: (game) => `Hi! Schauen wir uns dein ${game || "Spiel"} an.`,
  greet: (game) => `Hi! Lass uns dein ${game} reparieren.`,
  greetCrash: (game) => `Hi! Dein ${game} stürzt vermutlich ab. Lass es uns reparieren.`,
  greetAlmost: (left) =>
    left === 1 ? "Fast geschafft - noch eine Sache." : `Fast geschafft - noch ${left} Sachen.`,
  greetDone: (game) => `Dein ${game} ist in guter Form. Nichts braucht dich.`,

  fixMineBody: (now, after) =>
    after === null
      ? "Ein Klick, ein paar Fragen. Mod Mallet erledigt, was sicher ist."
      : `Ein Klick, ein paar Fragen. Danach etwa ${after} statt ${now}.`,
  fixOneBody: "Etwas stört dich? Sag mir, wo.",
  continueAt: (step) => `Mit Step by step weitermachen: ${step}`,

  ladderNow: "Jetzt",
  ladderClick: "Nach einem Klick",
  ladderHelp: "Mit deiner Hilfe",
  about: (score) => `etwa ${score}`,
  rowSpots: "Stellen, an denen sich zwei Mods überlappen",
  rowWaiting: "Entschiedene Stellen, die noch nicht im Spiel sind",
  rowCount: (from, to) => `${from} → ${to}`,
  rowPoints: (from, to) => `−${from} → −${to}`,
  stubborn: (count) =>
    count === 1
      ? "Eine Sache bleibt: sie steckt in der Mod selbst. Das ist in Ordnung, das Spiel bleibt spielbar."
      : `${count} Sachen bleiben: sie stecken in den Mods selbst. Das ist in Ordnung, das Spiel bleibt spielbar.`,
  noRows: "Nichts senkt den Wert.",
  forecastNote:
    "Eine Prognose, kein Versprechen: sie folgt den Regeln des automatischen Laufs und ist auf 5 gerundet. Nach einem Lauf zeigt der Bericht die echte Zahl daneben.",

  waitsTitle: "Was auf dich wartet",
  waitsNothing: "Nichts wartet auf dich.",
  waitSpots: "Stellen, an denen du über das Aussehen entscheidest",
  waitFiles: "Dateipaare zum Entscheiden",
  waitPaths: "Wege zwischen Orten zum Prüfen",
  waitChecks: "Orte zum Prüfen im Spiel",
  everything: "Alles, was offen ist",
  everythingTitle: "Alles, was offen ist",

  more: "Mehr",
  readTitle: "Was gelesen wurde",
  close: "Schließen",
  forecastVsReal: (promised, real) => `Prognose: etwa ${promised}. Wirklich: ${real}.`,
  versionDismiss: "Verstanden",
};

export const promiseTexts: Record<Lang, PromiseTexts> = { en, de };

/** The overview's texts of the greeting and the promise, in the window's language. */
export function usePromiseTexts(): PromiseTexts {
  return promiseTexts[useSession().lang];
}
