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
  /** The wand's three levels while it picks what goes back, short, and what each takes. */
  level: [string, string, string];
  levelHint: [string, string, string];
  levelsHint: string;
  /** What bringing back the picked objects does. */
  summary: (back: number, hidden: number, mod: string) => string;
  clickHint: string;
  /** The check: what would float, and what would stand inside a version brought back. */
  floating: (count: number, names: string) => string;
  inside: (count: number, names: string) => string;
  add: string;
  checking: string;
  /** Where the models of the game's versions could not be read for the check. */
  unavailable: string;
  checked: string;
  /** Paths are told about, not repaired. */
  pathsTold: string;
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
  level: ["This object", "With what stands on it", "With the mod's changes around it"],
  levelHint: [
    "Only this object goes back to the game's version.",
    "Also what the same mod put on it, hung on it or inside it: the cabinets in a tower, the plates on the cabinets. Neighbours stay.",
    "Also the same mod's changes built onto it, such as a wall piece joined to the house, with what stands on those.",
  ],
  levelsHint: "How much goes back with it",
  summary: (back, hidden, mod) =>
    hidden === 0
      ? `Brings back ${objects(back)} as the game had ${back === 1 ? "it" : "them"}.`
      : `Brings back ${objects(back)} as the game had ${back === 1 ? "it" : "them"} and hides ${objects(hidden)} ${mod} put on ${back === 1 ? "it" : "them"}.`,
  clickHint: "Shift-click in the view to add an object, Ctrl-click to take one out.",
  floating: (count, names) =>
    `${count === 1 ? "1 object stands" : `${count} objects stand`} on what goes back and would float: ${names}.`,
  inside: (count, names) =>
    `${count === 1 ? "1 object you keep stands" : `${count} objects you keep stand`} inside what comes back: ${names}.`,
  add: "Add",
  checking: "Checking what would float or stand inside…",
  unavailable: "The check could not read every model of the game's versions, so it cannot say.",
  checked: "Nothing would float, and nothing stands inside what comes back.",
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
  level: ["Dieses Objekt", "Mit dem, was darauf steht", "Mit den Änderungen der Mod daran"],
  levelHint: [
    "Nur dieses Objekt kommt zurück, wie das Spiel es hatte.",
    "Auch was dieselbe Mod daraufgestellt, darangehängt oder hineingestellt hat: die Schränke im Turm, die Teller auf den Schränken. Nachbarn bleiben.",
    "Auch die Änderungen derselben Mod, die daran gebaut sind, etwa ein Mauerstück am Haus, mit dem, was darauf steht.",
  ],
  levelsHint: "Wie viel mit zurückkommt",
  summary: (back, hidden, mod) =>
    hidden === 0
      ? `Holt ${objekte(back)} zurück, wie das Spiel ${back === 1 ? "es" : "sie"} hatte.`
      : `Holt ${objekte(back)} zurück, wie das Spiel ${back === 1 ? "es" : "sie"} hatte, und blendet ${objekte(hidden)} von ${mod} darauf aus.`,
  clickHint:
    "Mit Umschalt-Klick in der Ansicht nimmst du ein Objekt dazu, mit Strg-Klick nimmst du eins heraus.",
  floating: (count, names) =>
    `${count === 1 ? "1 Objekt steht" : `${count} Objekte stehen`} auf dem, was zurückkommt, und würde${count === 1 ? "" : "n"} schweben: ${names}.`,
  inside: (count, names) =>
    `${count === 1 ? "1 Objekt, das du behältst, steht" : `${count} Objekte, die du behältst, stehen`} in dem, was zurückkommt: ${names}.`,
  add: "Dazunehmen",
  checking: "Prüfe, was schweben oder darin stehen würde…",
  unavailable:
    "Die Prüfung konnte nicht alle Modelle der Spielversionen lesen und kann deshalb nichts sagen.",
  checked: "Nichts würde schweben, und nichts steht in dem, was zurückkommt.",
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
