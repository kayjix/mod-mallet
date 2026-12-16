// The texts of the passages (ADR 0072): where two mods build the same
// thing twice, decided as a whole. Kept apart from `i18n.ts`, like the
// other pages' texts.

import { useSession } from "./Actions";
import type { MapPassage } from "./generated/rendered-report";
import type { Lang } from "./i18n";

type Severity = MapPassage["severity"];

/** Why a part of the side given up stays, as its line says. */
export type StayWhy =
  | "afar"
  | "door"
  | "quest"
  | "linked"
  | "script"
  | "routine"
  | "loaded"
  | "needed"
  | "game"
  | "walked"
  | "tied";

export interface PassageTexts {
  /** What a passage is, by how serious it is, short. */
  kind: Record<Severity, string>;
  /** What a passage is and why one version has to go, by how serious it is. */
  why: Record<Severity, string>;
  /** A passage named by the place it is nearest. */
  title: (kind: string, place: string) => string;
  /** What each side brings. */
  sides: (first: string, firstParts: number, second: string, secondParts: number) => string;
  spots: (count: number) => string;
  twins: (count: number) => string;
  /** How much of one side stands in the other, in percent. */
  inside: (name: string, percent: number, other: string) => string;
  /** That the choice ends at the passage's edge. */
  bounded: string;
  keepVersion: (name: string) => string;
  /** The way from a spot to the passage it lies in. */
  openPassage: string;
  inPassage: (title: string) => string;
  /** Where the review is among the places, at a passage. */
  passageOf: (index: number, total: number) => string;
  /** The segment of a passage's parts that hang on no spot. */
  looseParts: (index: number) => string;
  /** The worklist's grouping by passage, in Map collisions. */
  groupBy: string;
  groupByHint: string;
  /** The switch in the 3D view: the place now, or with one mod's version only. */
  versionNow: string;
  version: (name: string) => string;
  versionHint: string;
  /** The sections of a passage, under its head. */
  sections: (count: number) => string;
  /** How many parts one side of a passage has. */
  partsOf: (count: number) => string;
  section: (
    index: number,
    first: string,
    firstParts: number,
    second: string,
    secondParts: number,
  ) => string;
  measuring: string;
  /** Why a passage is decided as a whole, short. */
  whyShort: string;
  /** Parts a decision of the whole passage left, as the game ties them in. */
  held: (count: number) => string;
  heldHint: string;
  /** Of the side given up, what stays (named in a list below), and of which mod. */
  stays: (count: number, name: string) => string;
  /** While one version is previewed: what keeping it would leave of the other. */
  wouldStay: (count: number, name: string) => string;
  /** Why such a part stays, in a few words. */
  stayWhy: Record<StayWhy, string>;
  /** Hides the parts that stayed although the game ties them in. */
  hideAnyway: string;
  hideAnywayHint: string;
  /** While a decision of the whole passage asks what the game ties in. */
  deciding: string;
  /** What a decision of the whole passage did. */
  keptDone: (kept: string, hidden: number, other: string) => string;
  keptBoth: string;
  /** The kept side's parts hidden by hand, shown again with its whole version. */
  byHand: (count: number, name: string) => string;
  hideAgain: string;
  /** A passage decided as a whole, with some parts or spots decided otherwise. */
  withExceptions: string;
  /** The small button that keeps the game's version of the passage (ADR 0117). */
  keepGame: string;
  keepGameHint: string;
  /** The view's switch at the game's version. */
  versionGame: string;
  /** The passage kept as the game has it. */
  stateGame: string;
  /** The tick: keeping one version brings back what it stands on. */
  bringBack: string;
  bringBackHint: string;
  /** Of a version previewed or kept: the game's objects it brings back, named, and whose change goes. */
  bringsBack: (count: number, names: string, by: string) => string;
  /** The objects a decision brought back. */
  broughtBack: (count: number) => string;
  /** What keeping the game's version did. */
  keptGame: (hidden: number) => string;
  /** The two mods, both given up. */
  both: (first: string, second: string) => string;
}

const en: PassageTexts = {
  kind: {
    doubled: "Built twice",
    inside: "Inside each other",
    crossing: "Across each other",
  },
  why: {
    doubled:
      "A big package of duplicates, close to and inside each other. Keep one version or the other: otherwise the game loads the same models twice in the same place, which can make it crash.",
    inside:
      "The two mods build the same thing here, their parts standing inside each other. Keep one version: both together flicker and block the way.",
    crossing:
      "The two mods build the same thing here, their parts crossing each other. Keep one version, or both if they fit together.",
  },
  title: (kind, place) => `${kind}: ${place}`,
  sides: (first, firstParts, second, secondParts) =>
    `${first}: ${firstParts} ${firstParts === 1 ? "part" : "parts"} · ${second}: ${secondParts} ${
      secondParts === 1 ? "part" : "parts"
    }`,
  spots: (count) => (count === 1 ? "1 spot" : `${count} spots`),
  twins: (count) =>
    count === 1
      ? "1 part twice (the same model within a few cm)"
      : `${count} parts twice (the same model within a few cm)`,
  inside: (name, percent, other) => `${percent} % of ${name} stands inside ${other}`,
  bounded:
    "Only the parts inside this passage go, with what rests on them. Everything else of either mod stays.",
  keepVersion: (name) => `Keep ${name}'s version here`,
  openPassage: "Decide the whole passage",
  inPassage: (title) => `Part of the passage ${title}`,
  passageOf: (index, total) => `Passage ${index} of ${total}`,
  looseParts: (index) => `Section ${index} · the passage's other parts`,
  groupBy: "Passage",
  groupByHint:
    "Where two mods build the same thing twice, each passage is a group of its own: pick its name to decide it as a whole, or a spot in it to decide that one alone. The other spots follow by region.",
  versionNow: "Now",
  version: (name) => `${name}'s version`,
  versionHint:
    "How the place looks in the game: as the patch has it now, or with only one mod's version of the passage. Looking decides nothing.",
  sections: (count) => (count === 1 ? "1 section" : `${count} sections`),
  partsOf: (count) => (count === 1 ? "1 part" : `${count} parts`),
  section: (index, first, firstParts, second, secondParts) =>
    `Section ${index} · ${first}: ${firstParts} · ${second}: ${secondParts}`,
  measuring: "Measuring the passage…",
  whyShort: "Why as a whole",
  held: (count) =>
    count === 1
      ? "1 part stays: the game relies on it"
      : `${count} parts stay: the game relies on them`,
  heldHint: "Pick such a part in the view to see why, and decide it on its own.",
  stays: (count, name) =>
    count === 1
      ? `1 part of ${name} stays, as the game relies on it:`
      : `${count} parts of ${name} stay, as the game relies on them:`,
  wouldStay: (count, name) =>
    count === 1
      ? `Keeping this version leaves 1 part of ${name} standing, as the game relies on it:`
      : `Keeping this version leaves ${count} parts of ${name} standing, as the game relies on them:`,
  stayWhy: {
    afar: "drawn from afar",
    door: "a door that leads somewhere",
    quest: "a quest uses it",
    linked: "other things are linked to it",
    script: "a script names it",
    routine: "a character's routine uses it",
    loaded: "the game keeps it loaded",
    needed: "the game needs it",
    game: "part of the game itself",
    walked: "characters walk on it",
    tied: "the game may miss it",
  },
  hideAnyway: "Hide them anyway",
  hideAnywayHint:
    "Hides these parts too. They may still show from afar until the distant view is generated again, or something may miss them; pick one in the view to see why, or to move it instead. Parts the game needs and the game's own stay.",
  deciding: "Checking what the game relies on…",
  keptDone: (kept, hidden, other) =>
    `Kept ${kept}'s version here: ${hidden} ${hidden === 1 ? "part" : "parts"} of ${other} hidden.`,
  keptBoth: "Kept both versions here.",
  byHand: (count, name) =>
    count === 1
      ? `1 part of ${name} you had hidden yourself is shown again, as its whole version stays.`
      : `${count} parts of ${name} you had hidden yourself are shown again, as its whole version stays.`,
  hideAgain: "Hide them again",
  withExceptions: "decided, with exceptions",
  keepGame: "Original game",
  keepGameHint:
    "Puts the place back as the game had it: both mods' parts here hidden, and the game's own objects either mod changed or switched off brought back.",
  versionGame: "The game's",
  stateGame: "the game's version",
  bringBack: "Bring back what it stands on",
  bringBackHint:
    "Keeping one version also brings back the game's own objects the other mod changed or switched off here, as the game had them: the bridge its towers stand on, the wall its shields hang on. Untick to leave them as the other mod has them.",
  bringsBack: (_count, names, by) => `Brings back the game's ${names}, which ${by} had changed.`,
  broughtBack: (count) =>
    count === 1
      ? "1 object of the game is back as the game had it."
      : `${count} objects of the game are back as the game had them.`,
  keptGame: (hidden) =>
    `Put the place back as the game had it: ${hidden} ${hidden === 1 ? "part" : "parts"} of both mods hidden.`,
  both: (first, second) => `${first} and ${second}`,
};

const de: PassageTexts = {
  kind: {
    doubled: "Doppelt gebaut",
    inside: "Ineinander",
    crossing: "Übereinander",
  },
  why: {
    doubled:
      "Ein großes Paket voller Duplikate, dicht bei- und ineinander. Behalte die eine oder die andere Fassung: Sonst lädt das Spiel dieselben Modelle doppelt an derselben Stelle, und das kann es abstürzen lassen.",
    inside:
      "Die beiden Mods bauen hier dasselbe, ihre Teile stecken ineinander. Behalte eine Fassung: Beide zusammen flackern und versperren den Weg.",
    crossing:
      "Die beiden Mods bauen hier dasselbe, ihre Teile kreuzen einander. Behalte eine Fassung, oder beide, wenn sie zusammenpassen.",
  },
  title: (kind, place) => `${kind}: ${place}`,
  sides: (first, firstParts, second, secondParts) =>
    `${first}: ${firstParts} ${firstParts === 1 ? "Teil" : "Teile"} · ${second}: ${secondParts} ${
      secondParts === 1 ? "Teil" : "Teile"
    }`,
  spots: (count) => (count === 1 ? "1 Stelle" : `${count} Stellen`),
  twins: (count) =>
    count === 1
      ? "1 Teil doppelt (dasselbe Modell auf wenige cm)"
      : `${count} Teile doppelt (dasselbe Modell auf wenige cm)`,
  inside: (name, percent, other) => `${percent} % von ${name} stecken in ${other}`,
  bounded:
    "Nur die Teile innerhalb dieser Passage verschwinden, mit dem, was auf ihnen liegt. Alles andere beider Mods bleibt.",
  keepVersion: (name) => `Hier die Fassung von ${name} behalten`,
  openPassage: "Die ganze Passage entscheiden",
  inPassage: (title) => `Teil der Passage ${title}`,
  passageOf: (index, total) => `Passage ${index} von ${total}`,
  looseParts: (index) => `Abschnitt ${index} · die übrigen Teile der Passage`,
  groupBy: "Passage",
  groupByHint:
    "Wo zwei Mods dasselbe doppelt bauen, ist jede Passage eine eigene Gruppe: Wähl ihren Namen, um sie als Ganzes zu entscheiden, oder eine Stelle darin, um nur diese zu entscheiden. Die übrigen Stellen folgen nach Region.",
  versionNow: "Jetzt",
  version: (name) => `Fassung von ${name}`,
  versionHint:
    "Wie der Ort im Spiel aussieht: so, wie der Patch ihn jetzt hat, oder nur mit der Fassung einer Mod für die Passage. Anschauen entscheidet nichts.",
  sections: (count) => (count === 1 ? "1 Abschnitt" : `${count} Abschnitte`),
  partsOf: (count) => (count === 1 ? "1 Teil" : `${count} Teile`),
  section: (index, first, firstParts, second, secondParts) =>
    `Abschnitt ${index} · ${first}: ${firstParts} · ${second}: ${secondParts}`,
  measuring: "Die Passage wird vermessen…",
  whyShort: "Warum als Ganzes",
  held: (count) =>
    count === 1
      ? "1 Teil bleibt: Das Spiel stützt sich darauf"
      : `${count} Teile bleiben: Das Spiel stützt sich darauf`,
  heldHint: "Wähl so ein Teil in der Ansicht, um zu sehen, warum, und entscheide es einzeln.",
  stays: (count, name) =>
    count === 1
      ? `1 Teil von ${name} bleibt, weil sich das Spiel darauf stützt:`
      : `${count} Teile von ${name} bleiben, weil sich das Spiel darauf stützt:`,
  wouldStay: (count, name) =>
    count === 1
      ? `Diese Fassung zu behalten lässt 1 Teil von ${name} stehen, weil sich das Spiel darauf stützt:`
      : `Diese Fassung zu behalten lässt ${count} Teile von ${name} stehen, weil sich das Spiel darauf stützt:`,
  stayWhy: {
    afar: "von Weitem zu sehen",
    door: "eine Tür, die woandershin führt",
    quest: "eine Quest nutzt es",
    linked: "anderes ist damit verknüpft",
    script: "ein Skript nennt es",
    routine: "der Tagesablauf einer Figur nutzt es",
    loaded: "das Spiel hält es geladen",
    needed: "das Spiel braucht es",
    game: "Teil des Spiels selbst",
    walked: "Figuren laufen darauf",
    tied: "das Spiel könnte es vermissen",
  },
  hideAnyway: "Trotzdem ausblenden",
  hideAnywayHint:
    "Blendet auch diese Teile aus. Sie können von Weitem noch zu sehen sein, bis die Fernsicht neu erzeugt ist, oder etwas könnte sie vermissen; wähl eins in der Ansicht, um zu sehen, warum, oder um es stattdessen zu verschieben. Was das Spiel braucht und was zum Spiel selbst gehört, bleibt.",
  deciding: "Prüfe, worauf sich das Spiel stützt…",
  keptDone: (kept, hidden, other) =>
    `Hier die Fassung von ${kept} behalten: ${hidden} ${hidden === 1 ? "Teil" : "Teile"} von ${other} ausgeblendet.`,
  keptBoth: "Hier beide Fassungen behalten.",
  byHand: (count, name) =>
    count === 1
      ? `1 Teil von ${name}, das du selbst ausgeblendet hattest, ist wieder zu sehen: Die ganze Fassung bleibt.`
      : `${count} Teile von ${name}, die du selbst ausgeblendet hattest, sind wieder zu sehen: Die ganze Fassung bleibt.`,
  hideAgain: "Wieder ausblenden",
  withExceptions: "entschieden, mit Ausnahmen",
  keepGame: "Originalspiel",
  keepGameHint:
    "Setzt den Ort zurück, wie das Spiel ihn hatte: Die Teile beider Mods hier werden ausgeblendet, und die eigenen Objekte des Spiels, die eine der Mods verändert oder abgeschaltet hat, kommen zurück.",
  versionGame: "Des Spiels",
  stateGame: "Fassung des Spiels",
  bringBack: "Zurückholen, worauf es steht",
  bringBackHint:
    "Wer eine Fassung behält, holt auch die eigenen Objekte des Spiels zurück, die die andere Mod hier verändert oder abgeschaltet hat, so wie das Spiel sie hatte: die Brücke, auf der die Türme stehen, die Mauer, an der die Schilde hängen. Abwählen lässt sie, wie die andere Mod sie hat.",
  bringsBack: (count, names, by) =>
    count === 1
      ? `Holt das Objekt ${names} des Spiels zurück, das ${by} verändert hatte.`
      : `Holt die Objekte ${names} des Spiels zurück, die ${by} verändert hatte.`,
  broughtBack: (count) =>
    count === 1
      ? "1 Objekt des Spiels ist wieder, wie das Spiel es hatte."
      : `${count} Objekte des Spiels sind wieder, wie das Spiel sie hatte.`,
  keptGame: (hidden) =>
    `Den Ort zurückgesetzt, wie das Spiel ihn hatte: ${hidden} ${hidden === 1 ? "Teil" : "Teile"} beider Mods ausgeblendet.`,
  both: (first, second) => `${first} und ${second}`,
};

export const passageTexts: Record<Lang, PassageTexts> = { en, de };

/** The passages' texts in the language of the session. */
export function usePassageTexts(): PassageTexts {
  const { lang } = useSession();
  return passageTexts[lang];
}
