// The words of the redesigned Map collisions page (packages 7.3 and 7.4 of
// the plan): the filter button, the grouping with its sentences, the list's
// footer, the head of a spot and the decision bar. Kept apart from
// `i18n.ts`, like the other pages' texts.

import type { Lang } from "./i18n";

export interface CollisionsBarTexts {
  /** The one button of the list's filters, and what its badge counts. */
  filter: string;
  filterActive: (count: number) => string;
  /** The word of the progress bar for a screen reader. */
  progress: (decided: number, total: number) => string;
  /** One sentence for each way of grouping the list. */
  groupHint: Record<"region" | "mods" | "passage", string>;
  /** The list's footer: what the buttons do with the keys that do the same. */
  previousTip: string;
  nextTip: string;
  nextOpenTip: string;
  /** The decision bar. */
  bar: string;
  keep: (mod: string) => string;
  both: string;
  originalGame: string;
  originalGameTip: string;
  keepTip: (mod: string, other: string) => string;
  bothTip: string;
  /** The objects a choice touches, above their list. */
  touched: (mod: string) => string;
  /** The wand's level knob beside a mod's objects. */
  wandLess: string;
  wandMore: string;
  /** What the knob's count says: how many of this mod's objects the wand takes. */
  wandTakes: (count: number, mod: string) => string;
  /** The button that hides what the wand took. */
  hideNear: (count: number) => string;
  /** The line that escalates to a whole mod, and the button that opens its ways out. */
  troubleLine: (mod: string, grade: string) => string;
  troubleWays: string;
}

const en: CollisionsBarTexts = {
  filter: "Filter",
  filterActive: (count) =>
    count === 1 ? "1 filter narrows the list" : `${count} filters narrow the list`,
  progress: (decided, total) => `${decided} of ${total} spots decided`,
  groupHint: {
    region: "Spots by the place they are in: a town, a dungeon, a stretch of land.",
    mods: "Spots by the two mods that collide there, to decide a pair at once.",
    passage:
      "Spots that belong together as one building or stretch, so you can decide the whole of it.",
  },
  previousTip: "Previous spot",
  nextTip: "Next spot",
  nextOpenTip: "Next spot that is still open",
  bar: "What stays here",
  keep: (mod) => `Keep ${mod}`,
  both: "Both",
  originalGame: "Original game",
  originalGameTip:
    "Neither mod's part stays here: the patch hides both, as the game had the place.",
  keepTip: (mod, other) => `Keep ${mod}'s part; the patch hides ${other}'s part.`,
  bothTip: "Keep both: nothing is hidden here.",
  touched: (mod) => `${mod}'s part`,
  wandLess: "Take fewer objects with the magic wand",
  wandMore: "Take more objects with the magic wand",
  wandTakes: (count, mod) =>
    `The wand takes ${count} ${count === 1 ? "object" : "objects"} of ${mod} here, and none of another mod's`,
  hideNear: (count) => `Hide ${count}`,
  troubleLine: (mod, grade) => `${mod} is a troublemaker (${grade})`,
  troubleWays: "Ways out",
};

const de: CollisionsBarTexts = {
  filter: "Filter",
  filterActive: (count) =>
    count === 1 ? "1 Filter schränkt die Liste ein" : `${count} Filter schränken die Liste ein`,
  progress: (decided, total) => `${decided} von ${total} Stellen entschieden`,
  groupHint: {
    region: "Stellen nach dem Ort, an dem sie liegen: eine Stadt, ein Dungeon, ein Stück Land.",
    mods: "Stellen nach den zwei Mods, die dort kollidieren, um ein Paar auf einmal zu entscheiden.",
    passage:
      "Stellen, die zusammengehören, als ein Gebäude oder Stück, damit du das Ganze auf einmal entscheiden kannst.",
  },
  previousTip: "Vorige Stelle",
  nextTip: "Nächste Stelle",
  nextOpenTip: "Nächste Stelle, die noch offen ist",
  bar: "Was hier bleibt",
  keep: (mod) => `${mod} behalten`,
  both: "Beide",
  originalGame: "Originalspiel",
  originalGameTip:
    "Von keiner der beiden Mods bleibt hier etwas: Der Patch blendet beide aus, wie das Spiel den Ort hatte.",
  keepTip: (mod, other) =>
    `Der Teil von ${mod} bleibt; der Patch blendet den Teil von ${other} aus.`,
  bothTip: "Beide behalten: hier wird nichts ausgeblendet.",
  touched: (mod) => `Teil von ${mod}`,
  wandLess: "Mit dem Zauberstab weniger Objekte nehmen",
  wandMore: "Mit dem Zauberstab mehr Objekte nehmen",
  wandTakes: (count, mod) =>
    `Der Zauberstab nimmt hier ${count} ${count === 1 ? "Objekt" : "Objekte"} von ${mod}, keins einer anderen Mod`,
  hideNear: (count) => `${count} ausblenden`,
  troubleLine: (mod, grade) => `${mod} macht Ärger (${grade})`,
  troubleWays: "Auswege",
};

export const collisionsBarTexts: Record<Lang, CollisionsBarTexts> = { en, de };
