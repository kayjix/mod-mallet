// Texts of the collisions' page that came with ADR 0048 (package B): kept
// apart from `i18n.ts`, as every package of that plan does.

import type { Lang } from "./i18n";

export interface CollisionsTexts {
  also: string;
  alsoNote: string;
  /** Open spots of the kinds switched off, which the head's count leaves out. */
  notShown: (count: number, kinds: string) => string;
  openThePair: string;
  showOnMap: string;
  compareFiles: string;
  aroundWaiting: string;
  aroundPreview: (plugin: string) => string;
  aroundCareful: (count: number) => string;
  aroundCarefulHint: string;
  /** An object a decision about a switched-off mod would hide (ADR 0061). */
  hiddenWhenOn: string;
  hideHint: string;
  /** The middle column of a spot: what concerns both mods. */
  common: string;
  /** How many spots the two mods collide at, where they are few. */
  pairSpots: (first: string, second: string, spots: number) => string;
  /** Hiding one mod's part at every spot of the passage. */
  passageHide: (spots: number) => string;
  /**
   * Hiding one mod's objects here with what the magic wand takes from its
   * part at its level (ADR 0103): how many, and the level, 1 to 6.
   */
  aroundHideHere: (count: number, level: number) => string;
  aroundHideHint: string;
  /** With the magic wand off, how to hide more of a mod here at once. */
  aroundRaise: string;
  partsShow: (count: number) => string;
  partsHide: (count: number) => string;
  partsSomeTied: (count: number) => string;
  /** The orders of the worklist's groups, as the sorting button steps through them. */
  orders: Record<"open-down" | "open-up" | "spots-down" | "spots-up", string>;
}

export const collisionsTexts: Record<Lang, CollisionsTexts> = {
  en: {
    also: "Also",
    alsoNote: "Collisions of these mods that name no spot to look at.",
    notShown: (count, kinds) =>
      `${count} more open ${count === 1 ? "spot" : "spots"} of kinds switched off in the filter (${kinds}), counted in the sidebar`,
    openThePair: "Decide this pair as a whole",
    showOnMap: "Show on the map",
    compareFiles: "Compare their files",
    aroundWaiting: "Come close to the spot in 3D to see what the magic wand takes along here.",
    aroundPreview: (plugin) =>
      `Look at it without ${plugin}'s objects around here, without deciding`,
    hiddenWhenOn:
      "A decision about a mod that is switched off would hide it. It waits until that mod is on again.",
    hideHint: "Only this object goes; the patch hides it while the game runs and changes no file.",
    common: "Both",
    pairSpots: (first, second, spots) => `${first} and ${second} collide at ${spots} spots.`,
    passageHide: (spots) => `Hide it in this passage (${spots} spots)`,
    aroundHideHere: (count, level) => {
      const what =
        [
          "it alone",
          "with what lies on it",
          "with the same ones beside it",
          "with its kind in a row",
          "with this structure",
          "with the whole building",
          "with everything joined to it",
        ][level] ?? "";
      return count === 1 ? `Hide it ${what}: 1 object` : `Hide it ${what}: ${count} objects`;
    },
    aroundHideHint:
      "What the magic wand above the view takes along from this mod's part here, at the level it is set to. Set another level to take more or less.",
    aroundRaise: "To hide more of this mod here at once, raise the magic wand above the view.",
    partsShow: (count) => `Show these ${count} again`,
    partsHide: (count) => `Hide these ${count}`,
    partsSomeTied: (count) => `${count} of them the game relies on and stay. `,
    aroundCareful: (count) => `${count} of them with care`,
    aroundCarefulHint:
      "The game may miss these: they are drawn from afar, or something refers to them. Pick one in 3D to see why.",
    orders: {
      "open-down": "most open spots first",
      "open-up": "fewest open spots first",
      "spots-down": "most spots first",
      "spots-up": "fewest spots first",
    },
  },
  de: {
    also: "Außerdem",
    alsoNote: "Kollisionen dieser Mods, die keine Stelle zum Ansehen nennen.",
    notShown: (count, kinds) =>
      `${count} weitere offene ${count === 1 ? "Stelle" : "Stellen"} im Filter ausgeschalteter Arten (${kinds}), in der Seitenleiste mitgezählt`,
    openThePair: "Dieses Paar als Ganzes entscheiden",
    showOnMap: "Auf der Karte zeigen",
    compareFiles: "Ihre Dateien vergleichen",
    aroundWaiting: "Komm in 3D nah an die Stelle, um zu sehen, was der Zauberstab hier mitnimmt.",
    aroundPreview: (plugin) => `Ohne die Objekte von ${plugin} hier ansehen, ohne zu entscheiden`,
    hiddenWhenOn:
      "Eine Entscheidung zu einer ausgeschalteten Mod würde es ausblenden. Sie wartet, bis die Mod wieder an ist.",
    hideHint:
      "Nur dieses Objekt verschwindet; der Patch blendet es aus, während das Spiel läuft, und ändert keine Datei.",
    common: "Beide",
    pairSpots: (first, second, spots) => `${first} und ${second} kollidieren an ${spots} Stellen.`,
    passageHide: (spots) => `In dieser Passage ausblenden (${spots} Stellen)`,
    aroundHideHere: (count, level) => {
      const what =
        [
          "nur es",
          "mit dem, was darauf liegt",
          "mit den gleichen daneben",
          "mit seiner Art in Reihe",
          "mit diesem Bauwerk",
          "mit dem ganzen Gebäude",
          "mit allem, was daran hängt",
        ][level] ?? "";
      return count === 1 ? `Ausblenden ${what}: 1 Objekt` : `Ausblenden ${what}: ${count} Objekte`;
    },
    aroundHideHint:
      "Was der Zauberstab über der Ansicht von dem Teil dieser Mod hier mitnimmt, auf der Stufe, auf der er steht. Stell eine andere Stufe ein, um mehr oder weniger zu nehmen.",
    aroundRaise:
      "Um mehr von dieser Mod hier auf einmal auszublenden, stell den Zauberstab über der Ansicht höher.",
    partsShow: (count) => `Diese ${count} wieder zeigen`,
    partsHide: (count) => `Diese ${count} ausblenden`,
    partsSomeTied: (count) => `${count} davon braucht das Spiel; die bleiben. `,
    aroundCareful: (count) => `davon ${count} mit Vorsicht`,
    aroundCarefulHint:
      "Das Spiel könnte sie vermissen: Sie werden aus der Ferne gezeigt, oder etwas verweist auf sie. Klick eines in 3D an, um zu sehen, warum.",
    orders: {
      "open-down": "die meisten offenen Stellen zuerst",
      "open-up": "die wenigsten offenen Stellen zuerst",
      "spots-down": "die meisten Stellen zuerst",
      "spots-up": "die wenigsten Stellen zuerst",
    },
  },
};
