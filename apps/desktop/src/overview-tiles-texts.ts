// The texts of the tiles under the score on the overview: the name of each
// sort of problem in a word or two, the sentence behind it for the tooltip,
// the two buttons and the question before "Fix it now". Player words only:
// no mod names, no jargon.

import { useSession } from "./Actions";
import type { AutoScope } from "./automatic-plan";
import type { Lang } from "./i18n";
import type { TileKind } from "./overview-tiles";

export interface TileTexts {
  /** The name of a tile: one or two words. */
  name: Record<TileKind, string>;
  /** What a sort of problem is, where the report has no sentence of its own for it. */
  sentence: Partial<Record<TileKind, string>>;
  fixNow: string;
  fixYourself: string;
  /** The tooltip of "Fix it now". */
  fixNowHint: string;
  /** The tooltip of "Fix it yourself". */
  fixYourselfHint: string;
  /** The tooltip of the big numbers. */
  costHint: (now: number, after: number, fixable: boolean) => string;
  /** The tooltip of the count. */
  countHint: (now: number, after: number) => string;
  /** The question before a run: the title, with the tile's name. */
  askTitle: (name: string) => string;
  /** The question itself. */
  ask: string;
  /** What the run does, by what it is limited to. */
  does: Record<Exclude<AutoScope, "all">, string>;
  /** What it brings: the score from now to after. */
  brings: (now: number, after: number) => string;
  undoNote: string;
  yes: string;
  no: string;
  /** The title of the panel while the run goes and after. */
  runTitle: (name: string) => string;
  nothingLowers: string;
}

const en: TileTexts = {
  name: {
    walking: "Character movement",
    unpathed: "Missing paths",
    stacked: "Doubled paths",
    places: "Overlaps",
    unwritten: "Choices to apply",
    files: "Competing files",
    leftovers: "Leftovers",
    versions: "Wrong versions",
    crashes: "Crash causes",
    missing: "Missing parts",
    models: "Broken models",
    mods: "Whole mods",
    other: "Other problems",
  },
  sentence: {
    places: "Places where two mods put objects on top of each other.",
    unwritten:
      "You already chose how these places should look. The choices only reach the game once Mod Mallet writes them into your patch.",
  },
  fixNow: "Fix it now",
  fixYourself: "Fix it yourself",
  fixNowHint:
    "Mod Mallet does what it can do safely for this sort of problem, in one go. You are asked first, and the whole run can be taken back.",
  fixYourselfHint: "Opens the page where you handle this sort of problem yourself.",
  costHint: (now, after, fixable) =>
    fixable
      ? `This takes ${now} points off the score. After "Fix it now" about ${after}.`
      : `This takes ${now} points off the score. Mod Mallet cannot reduce it on its own.`,
  countHint: (now, after) =>
    now === after ? `${now} found` : `${now} found, about ${after} left after "Fix it now"`,
  askTitle: (name) => `Fix "${name}" now?`,
  ask: "Are you sure? Mod Mallet will make these changes for you.",
  does: {
    cleanup: "It asks your mod manager to switch off what was left behind.",
    files:
      "It decides the pairs of files where one side is clearly the right one, and asks your mod manager for it.",
    places:
      "It decides the places where one side is clearly the better one, and keeps the choices in your patch.",
    paths: "It repairs the paths that are safe to repair and keeps the repairs in your patch.",
    patch: "It writes your choices into your patch and puts the patch into your mod manager.",
  },
  brings: (now, after) => `Afterwards the score is about ${after} instead of ${now}.`,
  undoNote: "Nothing is final: one button takes the whole run back.",
  yes: "Yes, fix it",
  no: "Cancel",
  runTitle: (name) => `Fixing "${name}"`,
  nothingLowers: "Nothing lowers the score.",
};

const de: TileTexts = {
  name: {
    walking: "Figuren-Wege",
    unpathed: "Fehlende Wege",
    stacked: "Doppelte Wege",
    places: "Überlappungen",
    unwritten: "Wahl anwenden",
    files: "Konkurrierende Dateien",
    leftovers: "Altlasten",
    versions: "Falsche Versionen",
    crashes: "Absturz-Ursachen",
    missing: "Fehlende Teile",
    models: "Defekte Modelle",
    mods: "Ganze Mods",
    other: "Weitere Probleme",
  },
  sentence: {
    places: "Stellen, an denen zwei Mods Objekte übereinander setzen.",
    unwritten:
      "Du hast schon gewählt, wie diese Stellen aussehen sollen. Die Wahl kommt erst ins Spiel, wenn Mod Mallet sie in deinen Patch schreibt.",
  },
  fixNow: "Jetzt beheben",
  fixYourself: "Selbst beheben",
  fixNowHint:
    "Mod Mallet erledigt für diese Art von Problem, was sich sicher erledigen lässt, in einem Rutsch. Du wirst vorher gefragt, und der ganze Lauf lässt sich zurücknehmen.",
  fixYourselfHint: "Öffnet die Seite, auf der du diese Art von Problem selbst bearbeitest.",
  costHint: (now, after, fixable) =>
    fixable
      ? `Das kostet ${now} Punkte im Wert. Nach „Jetzt beheben“ etwa ${after}.`
      : `Das kostet ${now} Punkte im Wert. Mod Mallet kann es nicht allein senken.`,
  countHint: (now, after) =>
    now === after ? `${now} gefunden` : `${now} gefunden, nach „Jetzt beheben“ etwa ${after} übrig`,
  askTitle: (name) => `„${name}“ jetzt beheben?`,
  ask: "Bist du sicher? Mod Mallet nimmt diese Änderungen für dich vor.",
  does: {
    cleanup: "Es bittet deinen Mod-Manager, abzuschalten, was zurückgeblieben ist.",
    files:
      "Es entscheidet die Dateipaare, bei denen eine Seite klar die richtige ist, und bittet deinen Mod-Manager darum.",
    places:
      "Es entscheidet die Stellen, bei denen eine Seite klar die bessere ist, und hält die Wahl in deinem Patch fest.",
    paths:
      "Es repariert die Wege, die sich sicher reparieren lassen, und hält die Reparaturen in deinem Patch fest.",
    patch: "Es schreibt deine Wahl in deinen Patch und legt den Patch in deinen Mod-Manager.",
  },
  brings: (now, after) => `Danach steht der Wert bei etwa ${after} statt ${now}.`,
  undoNote: "Nichts ist endgültig: ein Knopf nimmt den ganzen Lauf zurück.",
  yes: "Ja, beheben",
  no: "Abbrechen",
  runTitle: (name) => `„${name}“ wird behoben`,
  nothingLowers: "Nichts senkt den Wert.",
};

export const tileTexts: Record<Lang, TileTexts> = { en, de };

/** The tiles' texts in the window's language. */
export function useTileTexts(): TileTexts {
  return tileTexts[useSession().lang];
}
