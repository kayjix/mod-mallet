// The texts of the collisions step of the guided review laid out by side
// (ADR 0080): the bar's buttons, the column of each mod, the part lists
// and what is left after a decision. Short: the pictures say the rest.
// Only the words, without React, so that they can be tested; the hook that
// picks the window's language is in `collision-step-texts.ts`.

import type { Lang } from "./i18n";
import type { WorkKind } from "./map-places";
import type { PartKind } from "./part-groups";
import type { PartNote } from "./part-list";

/** The places a batch of suggestions left open, by why, and those decided with spots left open. */
export interface TakeLeft {
  /** Without a clear suggestion. */
  none: number;
  /** Where only parts tied into the game could go. */
  tied: number;
  /** Where characters walk on what would go. */
  walked: number;
  /** Where nothing can go. */
  nothing: number;
  /** Where stacked doors are still open. */
  doors: number;
  /** Where the game's ties or the walks could not be read. */
  unknown: number;
  /** Decided, with spots left open around parts that stay. */
  held: number;
}

export interface CollisionStepTexts {
  measure: (count: number) => string;
  measureTip: string;
  take: (count: number) => string;
  takeTip: string;
  /** What a batch of suggestions taken did: places decided, and those left open by why. */
  /** What a batch did; `chosen` where the user picked the side (a pair's answer), not the suggestion. */
  takeDone: (taken: number, left: TakeLeft, chosen?: boolean) => string;
  /** The head of the list of places where parts tied into the game were left for the user. */
  takeTiedTitle: (count: number) => string;
  openInMap: string;
  openInMapTip: string;
  legendHidden: string;
  alsoHere: string;
  /** What the views pick out, and the way back to everything. */
  showing: (what: string) => string;
  showAll: string;
  goingParts: (count: number, mod: string) => string;
  tiedParts: (count: number, mod: string) => string;
  stayingParts: (count: number, mod: string) => string;
  walkedParts: (count: number, mod: string) => string;
  leftParts: (count: number, mod: string) => string;
  /** A side's column. */
  effectGo: (mod: string, go: number, total: number) => string;
  effectNothing: (mod: string) => string;
  effectNothingTip: string;
  badgeTied: (count: number) => string;
  badgeStay: (count: number) => string;
  badgeResting: (count: number) => string;
  badgeRestingStays: (count: number) => string;
  badgeWalked: (count: number) => string;
  badgeGame: (count: number) => string;
  showThese: string;
  showWhich: string;
  tiedExplain: string;
  stayExplain: string;
  restingExplain: string;
  restingStaysExplain: string;
  gameExplain: string;
  hideSingles: (mod: string) => string;
  keptHere: string;
  /** The part lists. */
  listHint: string;
  picked: (count: number) => string;
  hidePicked: string;
  showPicked: string;
  clearPicked: string;
  oneByOne: string;
  member: (name: string, index: number) => string;
  hiddenOf: (hidden: number, total: number) => string;
  stays: string;
  gameOwn: string;
  hideOne: (name: string) => string;
  showOne: (name: string) => string;
  partsCount: (count: number) => string;
  hiddenCount: (count: number) => string;
  kind: Record<PartKind, string>;
  note: Record<PartNote, string>;
  /** The sections of a place (ADR 0083). */
  sectionsTitle: string;
  sectionShow: string;
  sectionShowTip: string;
  sectionOnly: (mod: string, parts: number) => string;
  sectionBigger: (
    winner: string,
    a: number,
    roomA: string,
    loser: string,
    b: number,
    roomB: string,
  ) => string;
  sectionAlike: (first: string, a: number, second: string, b: number) => string;
  spotKind: Record<WorkKind, string>;
  recommended: string;
  recommendedTip: string;
  otherChoices: string;
  change: string;
  sectionParts: (count: number) => string;
  /** What a section's decision did, in one line, and what of it stays. */
  sectionKept: (section: number, mod: string) => string;
  sectionBoth: (section: number) => string;
  sectionOpen: (section: number, mod: string) => string;
  sectionStays: (count: number, mod: string) => string;
  sectionStaysWhy: (count: number, mod: string) => string;
  /** What is left of the losing mod after a decision. */
  left: (count: number, mod: string) => string;
  leftKeepBoth: string;
  leftKeepBothTip: string;
  leftHide: string;
  leftNeeded: string;
  leftOpen: string;
  /** The leftovers notice in one sentence; the mod goes behind its (i). */
  leftNote: (count: number) => string;
  leftDetails: (mod: string, needed: boolean) => string;
  /** The section note's reason, and its details. */
  staysShort: (count: number) => string;
  staysDetails: (mod: string, count: number) => string;
}

const en: CollisionStepTexts = {
  measure: (count) => `Measure open places (${count})`,
  measureTip:
    "Reads every open place in the background and measures how much room each mod takes there. Places where one mod is clearly bigger get a suggestion.",
  take: (count) => `Take suggestions (${count})`,
  takeTip:
    "Decides every open place with a clear suggestion: one side takes at least 20 times the room of the other, or both place the same thing twice and one copy is clearly the spare. Only what may go is hidden. What the game needs or ties in stays, places where characters walk on what would go stay open, the game's own objects never go, and what you decided yourself stays as it is. Undo takes the whole batch back.",
  takeDone: (taken, left, chosen) => {
    const open = [
      left.none > 0 ? `${left.none} without a clear suggestion` : null,
      left.walked > 0 ? `${left.walked} where characters walk on what would go` : null,
      left.tied > 0 ? `${left.tied} where only parts tied into the game could go` : null,
      left.nothing > 0 ? `${left.nothing} where nothing can go` : null,
      left.doors > 0 ? `${left.doors} with stacked doors to merge in the door panel` : null,
      left.unknown > 0 ? `${left.unknown} where the game's ties could not be read` : null,
    ].filter((text) => text !== null);
    return `${taken} ${taken === 1 ? "place" : "places"} decided ${chosen === true ? "as you chose" : "as suggested"}${
      left.held > 0
        ? ` (in ${left.held} of them, spots around parts tied into the game are left for you)`
        : ""
    }.${open.length > 0 ? ` Left for you: ${open.join(", ")}.` : ""}`;
  },
  takeTiedTitle: (count) =>
    count === 1
      ? "Parts tied into the game were left standing here; you decide them:"
      : `Parts tied into the game were left standing in ${count} places; you decide them:`,
  openInMap: "Open in Map collisions",
  openInMapTip:
    "The same place in Map collisions, in one big view. The back button brings you here.",
  legendHidden: "already hidden",
  alsoHere: "Also built here:",
  showing: (what) => `Shown: ${what}`,
  showAll: "Show everything",
  goingParts: (count, mod) =>
    count === 1 ? `the 1 ${mod} part that goes` : `the ${count} ${mod} parts that go`,
  tiedParts: (count, mod) => `the ${count} tied ${count === 1 ? "part" : "parts"} of ${mod}`,
  stayingParts: (count, mod) =>
    count === 1 ? `the 1 ${mod} part that stays` : `the ${count} ${mod} parts that stay`,
  walkedParts: (count, mod) =>
    `the ${count} ${mod} ${count === 1 ? "part" : "parts"} characters walk on`,
  leftParts: (count, mod) => `the ${count} ${mod} ${count === 1 ? "part" : "parts"} left`,
  effectGo: (mod, go, total) =>
    go === total
      ? `all ${total} ${mod} ${total === 1 ? "part goes" : "parts go"}`
      : `${go} of ${total} ${mod} parts go`,
  effectNothing: (mod) => `nothing of ${mod} can go`,
  effectNothingTip: "The game needs these parts. “Keep both here” settles the place.",
  badgeTied: (count) => `${count} tied`,
  badgeStay: (count) => `${count} ${count === 1 ? "stays" : "stay"}`,
  badgeResting: (count) => `${count} resting on it ${count === 1 ? "goes" : "go"} too`,
  badgeRestingStays: (count) => `${count} resting on it ${count === 1 ? "stays" : "stay"}`,
  badgeWalked: (count) => `walked on: ${count}`,
  badgeGame: (count) => `${count} the game's own`,
  showThese: "Show these",
  showWhich: "Show which",
  tiedExplain: "Tied into the game: hiding them is possible, but may break something.",
  stayExplain: "The game needs these. They stay.",
  restingExplain: "Things standing on what goes. They go with it:",
  restingStaysExplain: "Things standing on it that stay, and then float:",
  gameExplain: "Objects of the game itself that a mod moved. They stay.",
  hideSingles: (mod) => `Hide single parts of ${mod} here`,
  keptHere: "kept here",
  listHint: "Click to pick · Ctrl or Shift for more",
  picked: (count) => `${count} picked`,
  hidePicked: "Hide",
  showPicked: "Show again",
  clearPicked: "Pick none",
  oneByOne: "One by one",
  member: (name, index) => `${name} · ${index}`,
  hiddenOf: (hidden, total) => (total === 1 ? "hidden" : `${hidden} of ${total} hidden`),
  stays: "needed, stays",
  gameOwn: "the game's own",
  hideOne: (name) => `Hide ${name}`,
  showOne: (name) => `Show ${name} again`,
  partsCount: (count) => (count === 1 ? "1 part" : `${count} parts`),
  hiddenCount: (count) => `${count} hidden`,
  kind: {
    building: "building",
    furniture: "furniture",
    clutter: "small things",
    light: "light",
    door: "door",
    plant: "plant",
    rock: "rock",
    effect: "effect",
    other: "",
  },
  note: {
    rests: "rests on another",
    tied: "tied in",
    needed: "needed",
    walked: "walked on",
    game: "the game's own",
  },
  sectionsTitle: "Sections of this place",
  sectionShow: "Show",
  sectionShowTip: "Shows this section in the views, the rest dimmed",
  sectionOnly: (mod, parts) =>
    `only ${mod}: ${parts} ${parts === 1 ? "part" : "parts"} around the collisions`,
  sectionBigger: (winner, a, roomA, loser, b, roomB) =>
    `${winner} builds more here: ${a} ${a === 1 ? "part" : "parts"} (about ${roomA} m³) against ${b} of ${loser} (about ${roomB} m³)`,
  sectionAlike: (first, a, second, b) =>
    `both build here: ${first} ${a} ${a === 1 ? "part" : "parts"}, ${second} ${b}`,
  spotKind: {
    duplicate: "built twice",
    door: "stacked doors",
    overlap: "inside each other",
    deep: "crossing",
    touch: "touching",
  },
  recommended: "Recommended:",
  recommendedTip: "The bigger version is kept, the other one's parts go. Other choices are below.",
  otherChoices: "Other choices",
  change: "Change",
  sectionParts: (count) => `The ${count} parts`,
  sectionKept: (section, mod) => `Section ${section}: ${mod}'s is kept.`,
  sectionBoth: (section) => `Section ${section}: both stay.`,
  sectionOpen: (section, mod) =>
    `Section ${section} stays open: nothing of ${mod} here can go on its own, and it has no spot of its own to decide.`,
  sectionStays: (count, mod) =>
    count === 1 ? `1 part of ${mod} stays` : `${count} parts of ${mod} stay`,
  sectionStaysWhy: (count, mod) =>
    count === 1
      ? `The 1 ${mod} part here is tied in or walked on: it stays unless you hide it anyway.`
      : `The ${count} ${mod} parts here are tied in or walked on: they stay unless you hide them anyway.`,
  left: (count, mod) =>
    count === 1
      ? `1 ${mod} part remains and still collides here`
      : `${count} ${mod} parts remain and still collide here`,
  leftKeepBoth: "Keep both for those",
  leftKeepBothTip: "Leaves them as they are. Everything else stays as decided.",
  leftHide: "Hide them anyway",
  leftNeeded: "the game needs them",
  leftOpen: "Show them",
  leftNote: (count) =>
    count === 1
      ? "1 part remains and still collides here."
      : `${count} parts remain and still collide here.`,
  leftDetails: (mod, needed) =>
    `Left of ${mod}.${needed ? " The game needs them, so they cannot be hidden." : ""}`,
  staysShort: (count) =>
    count === 1 ? "1 part stays, it is in use." : `${count} parts stay, they are in use.`,
  staysDetails: (mod, count) =>
    `${count} ${count === 1 ? "part" : "parts"} of ${mod} tied in or walked on: they stay unless you hide them anyway.`,
};

const de: CollisionStepTexts = {
  measure: (count) => `Offene Bereiche ausmessen (${count})`,
  measureTip:
    "Liest jeden offenen Bereich im Hintergrund und misst, wie viel Raum jeder Mod dort einnimmt. Wo ein Mod klar größer ist, gibt es einen Vorschlag.",
  take: (count) => `Vorschläge übernehmen (${count})`,
  takeTip:
    "Entscheidet jeden offenen Bereich mit klarem Vorschlag: eine Seite nimmt mindestens 20-mal so viel Raum ein wie die andere, oder beide stellen dasselbe doppelt hin und eine Kopie ist klar die überzählige. Ausgeblendet wird nur, was weg darf. Was das Spiel braucht oder einbindet, bleibt; Bereiche, in denen Figuren auf dem laufen, was weg würde, bleiben offen; die Objekte des Spiels selbst bleiben immer; und was du selbst entschieden hast, bleibt, wie es ist. Rückgängig nimmt alle auf einmal zurück.",
  takeDone: (taken, left, chosen) => {
    const open = [
      left.none > 0 ? `${left.none} ohne klaren Vorschlag` : null,
      left.walked > 0 ? `${left.walked}, in denen Figuren auf dem laufen, was weg würde` : null,
      left.tied > 0 ? `${left.tied}, in denen nur ins Spiel Eingebundenes weg könnte` : null,
      left.nothing > 0 ? `${left.nothing}, in denen nichts weg kann` : null,
      left.doors > 0
        ? `${left.doors} mit gestapelten Türen, die im Türen-Feld zusammengelegt werden`
        : null,
      left.unknown > 0
        ? `${left.unknown}, in denen die Verknüpfungen des Spiels nicht gelesen werden konnten`
        : null,
    ].filter((text) => text !== null);
    return `${taken} ${taken === 1 ? "Bereich" : "Bereiche"} ${chosen === true ? "nach deiner Wahl" : "nach Vorschlag"} entschieden${
      left.held > 0
        ? ` (in ${left.held} davon bleiben Stellen um ins Spiel Eingebundenes für dich offen)`
        : ""
    }.${open.length > 0 ? ` Für dich bleiben: ${open.join(", ")}.` : ""}`;
  },
  takeTiedTitle: (count) =>
    count === 1
      ? "Hier blieben ins Spiel eingebundene Teile stehen; die entscheidest du:"
      : `In ${count} Bereichen blieben ins Spiel eingebundene Teile stehen; die entscheidest du:`,
  openInMap: "In Karten-Kollisionen öffnen",
  openInMapTip:
    "Derselbe Bereich in Karten-Kollisionen, in einer großen Ansicht. Mit Zurück kommst du hierher.",
  legendHidden: "schon ausgeblendet",
  alsoHere: "Hier baut auch:",
  showing: (what) => `Gezeigt: ${what}`,
  showAll: "Alles zeigen",
  goingParts: (count, mod) =>
    count === 1
      ? `das 1 Teil von ${mod}, das wegfällt`
      : `die ${count} Teile von ${mod}, die wegfallen`,
  tiedParts: (count, mod) =>
    count === 1
      ? `das 1 eingebundene Teil von ${mod}`
      : `die ${count} eingebundenen Teile von ${mod}`,
  stayingParts: (count, mod) =>
    count === 1
      ? `das 1 Teil von ${mod}, das bleibt`
      : `die ${count} Teile von ${mod}, die bleiben`,
  walkedParts: (count, mod) =>
    count === 1
      ? `das 1 Teil von ${mod}, auf dem Figuren laufen`
      : `die ${count} Teile von ${mod}, auf denen Figuren laufen`,
  leftParts: (count, mod) =>
    count === 1 ? `das 1 übrige Teil von ${mod}` : `die ${count} übrigen Teile von ${mod}`,
  effectGo: (mod, go, total) =>
    go === total
      ? `${total === 1 ? "das 1 Teil" : `alle ${total} Teile`} von ${mod} ${total === 1 ? "fällt" : "fallen"} weg`
      : `${go} von ${total} Teilen von ${mod} fallen weg`,
  effectNothing: (mod) => `von ${mod} kann nichts weg`,
  effectNothingTip: "Das Spiel braucht diese Teile. „Hier beide behalten“ entscheidet den Bereich.",
  badgeTied: (count) => `${count} eingebunden`,
  badgeStay: (count) => `${count} ${count === 1 ? "bleibt" : "bleiben"}`,
  badgeResting: (count) => `${count} darauf ${count === 1 ? "geht" : "gehen"} mit`,
  badgeRestingStays: (count) => `${count} darauf ${count === 1 ? "bleibt" : "bleiben"}`,
  badgeWalked: (count) => `Figuren laufen auf ${count}`,
  badgeGame: (count) => `${count} vom Spiel`,
  showThese: "Diese zeigen",
  showWhich: "Zeigen, welche",
  tiedExplain: "Ins Spiel eingebunden: ausblenden geht, kann aber etwas stören.",
  stayExplain: "Das Spiel braucht diese Teile. Sie bleiben.",
  restingExplain: "Was auf dem steht, das wegfällt. Es geht mit:",
  restingStaysExplain: "Was darauf steht und bleibt, schwebt dann:",
  gameExplain: "Objekte des Spiels selbst, die ein Mod verschoben hat. Sie bleiben.",
  hideSingles: (mod) => `Einzelne Teile von ${mod} hier ausblenden`,
  keptHere: "hier behalten",
  listHint: "Klicken wählt aus · Strg oder Umschalt für mehrere",
  picked: (count) => `${count} ausgewählt`,
  hidePicked: "Ausblenden",
  showPicked: "Wieder zeigen",
  clearPicked: "Auswahl aufheben",
  oneByOne: "Einzeln",
  member: (name, index) => `${name} · ${index}`,
  hiddenOf: (hidden, total) =>
    total === 1 ? "ausgeblendet" : `${hidden} von ${total} ausgeblendet`,
  stays: "gebraucht, bleibt",
  gameOwn: "vom Spiel",
  hideOne: (name) => `${name} ausblenden`,
  showOne: (name) => `${name} wieder zeigen`,
  partsCount: (count) => (count === 1 ? "1 Teil" : `${count} Teile`),
  hiddenCount: (count) => `${count} ausgeblendet`,
  kind: {
    building: "Gebäude",
    furniture: "Möbel",
    clutter: "Kleinkram",
    light: "Licht",
    door: "Tür",
    plant: "Pflanze",
    rock: "Fels",
    effect: "Effekt",
    other: "",
  },
  note: {
    rests: "liegt auf",
    tied: "eingebunden",
    needed: "gebraucht",
    walked: "begangen",
    game: "vom Spiel",
  },
  sectionsTitle: "Abschnitte dieses Bereichs",
  sectionShow: "Zeigen",
  sectionShowTip: "Zeigt diesen Abschnitt in den Ansichten, den Rest abgedunkelt",
  sectionOnly: (mod, parts) =>
    `nur ${mod}: ${parts} ${parts === 1 ? "Teil" : "Teile"} rund um die Kollisionen`,
  sectionBigger: (winner, a, roomA, loser, b, roomB) =>
    `${winner} baut hier mehr: ${a} ${a === 1 ? "Teil" : "Teile"} (etwa ${roomA} m³) gegen ${b} von ${loser} (etwa ${roomB} m³)`,
  sectionAlike: (first, a, second, b) =>
    `beide bauen hier: ${first} ${a} ${a === 1 ? "Teil" : "Teile"}, ${second} ${b}`,
  spotKind: {
    duplicate: "doppelt gebaut",
    door: "gestapelte Türen",
    overlap: "ineinander",
    deep: "kreuzt sich",
    touch: "berührt sich",
  },
  recommended: "Empfohlen:",
  recommendedTip:
    "Die größere Fassung bleibt, die Teile der anderen fallen weg. Andere Möglichkeiten stehen darunter.",
  otherChoices: "Andere Möglichkeiten",
  change: "Ändern",
  sectionParts: (count) => `Die ${count} Teile`,
  sectionKept: (section, mod) => `Abschnitt ${section}: die Fassung von ${mod} bleibt.`,
  sectionBoth: (section) => `Abschnitt ${section}: beide bleiben.`,
  sectionOpen: (section, mod) =>
    `Abschnitt ${section} bleibt offen: von ${mod} kann hier nichts von selbst weg, und er hat keine eigene Stelle zum Entscheiden.`,
  sectionStays: (count, mod) =>
    count === 1 ? `1 Teil von ${mod} bleibt` : `${count} Teile von ${mod} bleiben`,
  sectionStaysWhy: (count, mod) =>
    count === 1
      ? `Das 1 Teil von ${mod} hier ist eingebunden oder wird begangen: es bleibt, außer du blendest es trotzdem aus.`
      : `Die ${count} Teile von ${mod} hier sind eingebunden oder werden begangen: sie bleiben, außer du blendest sie trotzdem aus.`,
  left: (count, mod) =>
    count === 1
      ? `1 Teil von ${mod} bleibt und kollidiert hier noch`
      : `${count} Teile von ${mod} bleiben und kollidieren hier noch`,
  leftKeepBoth: "Dort beide behalten",
  leftKeepBothTip: "Lässt sie, wie sie sind. Alles andere bleibt, wie entschieden.",
  leftHide: "Trotzdem ausblenden",
  leftNeeded: "das Spiel braucht sie",
  leftOpen: "Zeigen",
  leftNote: (count) =>
    count === 1
      ? "1 Teil bleibt und kollidiert hier noch."
      : `${count} Teile bleiben und kollidieren hier noch.`,
  leftDetails: (mod, needed) =>
    `Übrig von ${mod}.${needed ? " Das Spiel braucht sie, darum lassen sie sich nicht ausblenden." : ""}`,
  staysShort: (count) =>
    count === 1
      ? "1 Teil bleibt, es wird gebraucht."
      : `${count} Teile bleiben, sie werden gebraucht.`,
  staysDetails: (mod, count) =>
    `${count} ${count === 1 ? "Teil" : "Teile"} von ${mod} eingebunden oder begangen: ${count === 1 ? "es bleibt" : "sie bleiben"}, außer du blendest ${count === 1 ? "es" : "sie"} trotzdem aus.`,
};

export const collisionStepTexts: Record<Lang, CollisionStepTexts> = { en, de };
