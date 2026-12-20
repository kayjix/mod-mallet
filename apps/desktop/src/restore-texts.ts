// The texts of putting an object of the game back as the game had it, from
// an object's card (ADR 0117). Kept apart from `i18n.ts`, like the other
// pages' texts.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";

export interface RestoreTexts {
  /** The small button on the card, and its tooltip. */
  open: string;
  openHint: string;
  /** Once it is back: takes the mod's version back in. */
  takeBackAgain: (mod: string) => string;
  title: string;
  /** The card's line for an object whose version is taken back: whose version it is drawn as. */
  versionTakenBack: (from: string, by: string) => string;
  levelsHint: string;
  clickHint: string;
  /** The check: what would float, and what would stand inside a version brought back. */
  floatingWhy: string;
  insideWhy: string;
  add: string;
  /** The button that draws the game's version in place, short, and its tooltip. */
  preview: string;
  checking: string;
  unavailableShort: string;
  checkedShort: string;
  /** Where the models of the game's versions could not be read for the check. */
  unavailable: string;
  checked: string;
  /** Paths are told about, not repaired. */
  pathsTold: string;
  /** The gist: what comes back in words, and what of the mod goes. */
  gistSwapped: (game: string, mod: string, modName: string) => string;
  gistMoved: (game: string, modName: string) => string;
  gistPlain: string;
  /** How many objects are touched, and the action that lights them all. */
  touched: (count: number) => string;
  highlightAll: string;
  notInView: string;
  highlightHint: string;
  /** The two choices, the default first, with their tooltips. */
  choiceWith: string;
  choiceOnly: string;
  choiceWithHint: string;
  choiceOnlyHint: string;
  /** The details, folded: their title and groups. */
  details: string;
  groupBack: string;
  groupHidden: string;
  groupFloating: string;
  groupInside: string;
  /** Warning chips. */
  floatingChip: (count: number) => string;
  insideChip: (count: number) => string;
  addAll: string;
  /** What an entry of the details does when clicked. */
  entryHint: string;
  /** Entries left out of the list for room; the rest stay counted. */
  more: (count: number) => string;
  after: string;
  cancel: string;
  apply: string;
  /** What it did. */
  done: (back: number, hidden: number) => string;
}

const objects = (count: number) => (count === 1 ? "1 object" : `${count} objects`);
const objekte = (count: number) => (count === 1 ? "1 Objekt" : `${count} Objekte`);

const en: RestoreTexts = {
  open: "Back to the game's version",
  openHint:
    "Puts this object back as the game had it, with what of the same mod stands on it or inside it. You choose how far, and see what else would be affected, before anything is decided.",
  takeBackAgain: (mod) => `Use ${mod}'s version again`,
  title: "Back to the game's version",
  versionTakenBack: (from, by) => `Taken back: drawn as ${from} has it, not as ${by} changed it`,
  levelsHint: "How much goes back with it",
  clickHint: "Shift-click in the view to add an object, Ctrl-click to take one out.",
  floatingWhy:
    "Objects you did not pick stand on what goes back. Add them to take them along; left alone they would float.",
  insideWhy: "Objects you keep would stand inside what comes back. Add them to take them along.",
  add: "Add",
  preview: "Preview",
  checking: "Checking what would float or stand inside…",
  unavailableShort: "Cannot check",
  checkedShort: "Nothing would float",
  unavailable: "The check could not read every model of the game's versions, so it cannot say.",
  checked: "Nothing would float, and nothing stands inside what comes back.",
  gistSwapped: (game, mod, modName) =>
    mod === ""
      ? `Brings back the game's “${game}”; ${modName}'s version goes.`
      : `Brings back the game's “${game}”; ${modName}'s “${mod}” goes.`,
  gistMoved: (game, modName) =>
    `Brings back the game's “${game}” the way the game had it; ${modName}'s change goes.`,
  gistPlain: "Brings back the game's version of this object.",
  touched: (count) => `${objects(count)} touched`,
  highlightAll: "Highlight all",
  notInView: "Not in view",
  highlightHint: "Lights every object this touches in the 3D view for a moment.",
  choiceWith: "With what stands on it",
  choiceOnly: "This object only",
  choiceWithHint:
    "Also what the same mod put on it, hung on it or inside it: the cabinets in a tower, the plates on the cabinets. Neighbours stay.",
  choiceOnlyHint: "Only this object comes back; what stands on it stays and may float.",
  details: "Details",
  groupBack: "Come back as the game had them",
  groupHidden: "Of the mod, hidden",
  groupFloating: "Would float",
  groupInside: "You keep, standing inside",
  floatingChip: (count) => `${count} would float`,
  insideChip: (count) => `${count} stand inside`,
  addAll: "Add all",
  entryHint: "Show it in the 3D view",
  more: (count) => `and ${count} more`,
  pathsTold:
    "Characters' paths here stay as they are: where they ran over the mod's version, check them on the page Paths afterwards.",
  after: "Show the game's version",
  cancel: "Cancel",
  apply: "Bring back",
  done: (back, hidden) =>
    hidden === 0
      ? `${objects(back)} back as the game had ${back === 1 ? "it" : "them"}.`
      : `${objects(back)} back as the game had ${back === 1 ? "it" : "them"}, ${objects(hidden)} of the mod hidden.`,
};

const de: RestoreTexts = {
  open: "Zurück zur Fassung des Spiels",
  openHint:
    "Setzt dieses Objekt zurück, wie das Spiel es hatte, mit dem, was dieselbe Mod darauf oder hinein gestellt hat. Du wählst, wie weit, und siehst, was sonst betroffen wäre, bevor etwas entschieden ist.",
  takeBackAgain: (mod) => `Wieder die Fassung von ${mod} nehmen`,
  title: "Zurück zur Fassung des Spiels",
  versionTakenBack: (from, by) =>
    `Zurückgeholt: so gezeichnet, wie ${from} es hat, nicht wie ${by} es geändert hat`,
  levelsHint: "Wie viel mit zurückkommt",
  clickHint:
    "Mit Umschalt-Klick in der Ansicht nimmst du ein Objekt dazu, mit Strg-Klick nimmst du eins heraus.",
  floatingWhy:
    "Objekte, die du nicht gewählt hast, stehen auf dem, was zurückgeht. Nimm sie dazu; allein würden sie schweben.",
  insideWhy: "Objekte, die du behältst, würden in dem stehen, was zurückkommt. Nimm sie dazu.",
  add: "Dazunehmen",
  preview: "Vorschau",
  checking: "Prüfe, was schweben oder darin stehen würde…",
  unavailableShort: "Prüfung nicht möglich",
  checkedShort: "Nichts würde schweben",
  unavailable:
    "Die Prüfung konnte nicht alle Modelle der Spielversionen lesen und kann deshalb nichts sagen.",
  checked: "Nichts würde schweben, und nichts steht in dem, was zurückkommt.",
  gistSwapped: (game, mod, modName) =>
    mod === ""
      ? `Holt „${game}“ des Spiels zurück; die Fassung von ${modName} fällt weg.`
      : `Holt „${game}“ des Spiels zurück; „${mod}“ von ${modName} fällt weg.`,
  gistMoved: (game, modName) =>
    `Holt „${game}“ des Spiels so zurück, wie das Spiel es hatte; die Änderung von ${modName} fällt weg.`,
  gistPlain: "Holt die Fassung des Spiels für dieses Objekt zurück.",
  touched: (count) => `${objekte(count)} betroffen`,
  highlightAll: "Alle hervorheben",
  notInView: "Nicht in der Ansicht",
  highlightHint: "Lässt jedes betroffene Objekt kurz in der 3D-Ansicht leuchten.",
  choiceWith: "Mit dem, was darauf steht",
  choiceOnly: "Nur dieses Objekt",
  choiceWithHint:
    "Auch was dieselbe Mod daraufgestellt, darangehängt oder hineingestellt hat: die Schränke im Turm, die Teller auf den Schränken. Nachbarn bleiben.",
  choiceOnlyHint: "Nur dieses Objekt kommt zurück; was darauf steht, bleibt und könnte schweben.",
  details: "Einzelheiten",
  groupBack: "Kommen zurück, wie das Spiel sie hatte",
  groupHidden: "Von der Mod, ausgeblendet",
  groupFloating: "Würden schweben",
  groupInside: "Behältst du, stehen darin",
  floatingChip: (count) => `${count} würden schweben`,
  insideChip: (count) => `${count} stehen darin`,
  addAll: "Alle dazunehmen",
  entryHint: "In der 3D-Ansicht zeigen",
  more: (count) => `und ${count} weitere`,
  pathsTold:
    "Die Wege der Figuren hier bleiben, wie sie sind: Wo sie über die Fassung der Mod liefen, prüf sie danach auf der Seite Wege.",
  after: "Fassung des Spiels zeigen",
  cancel: "Abbrechen",
  apply: "Zurückholen",
  done: (back, hidden) =>
    hidden === 0
      ? `${objekte(back)} wieder, wie das Spiel ${back === 1 ? "es" : "sie"} hatte.`
      : `${objekte(back)} wieder, wie das Spiel ${back === 1 ? "es" : "sie"} hatte, ${objekte(hidden)} der Mod ausgeblendet.`,
};

export const restoreTexts: Record<Lang, RestoreTexts> = { en, de };

/** The texts in the language of the session. */
export function useRestoreTexts(): RestoreTexts {
  const { lang } = useSession();
  return restoreTexts[lang];
}
