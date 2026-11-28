// Texts of the controls of the 3D views (ADR 0095): the badges that stand
// in for lines of words, kept apart from `i18n.ts` like the texts of every
// newer part of the window.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";
import type { ObjectKind } from "./object-kinds";

export interface ViewControlTexts {
  /** How many of a kind, in words: "3 objects", "1 door". */
  kinds: Record<ObjectKind, (count: number) => string>;
  /** Badges of what is picked: `what` as {@link kinds} says it. */
  pickedKind: (what: string) => string;
  /** Badges of what goes along without being picked. */
  alongKind: (what: string) => string;
  /** The badge of everything picked in the bar: how many, and of which kinds. */
  pickedAll: (count: number, kinds: string[]) => string;
  /** The words of the badges for a move under way. */
  heading: string;
  height: string;
  turned: string;
  collisionClear: string;
  /** Overlaps and the like said in the badge's corner. */
  details: string;
  hideDetails: string;
  /** The tools of the bar, as their tooltips say them. */
  fromAbove: string;
  showAll: string;
  around: (metres: string) => string;
  /** The ring of tools (ADR 0095). */
  toolMenu: string;
  /** In the ring: the wheel over a tool turns `dial` (ADR 0104). */
  ringWheel: (dial: string) => string;
  /** In the ring: the wheel over a tool with `modifier` held turns `dial`. */
  ringWheelHeld: (modifier: string, dial: string) => string;
  /** The first times a tool is chosen: how to change its `dial` over the view, in plain words. */
  gestureTip: (modifier: string, dial: string) => string;
  on: string;
  off: string;
  level: string;
  step: string;
  turnBy: string;
  opacity: string;
  radius: string;
  hideShow: string;
  hidden: (count: number) => string;
  shown: (count: number) => string;
  pickFirst: string;
  /** The edit target (ADR 0095): what clicks pick. */
  editTarget: string;
  editObjects: string;
  editPaths: string;
  editPathsHint: string;
  noPaths: string;
  triangles: (count: number) => string;
  edges: (count: number) => string;
  clearPieces: string;
  pickPiecesHint: string;
}

const en: ViewControlTexts = {
  kinds: {
    object: (count) => (count === 1 ? "1 object" : `${count} objects`),
    door: (count) => (count === 1 ? "1 door" : `${count} doors`),
    light: (count) => (count === 1 ? "1 light" : `${count} lights, braziers or candles`),
    sit: (count) => (count === 1 ? "1 place to sit" : `${count} places to sit`),
    lean: (count) => (count === 1 ? "1 place to lean" : `${count} places to lean`),
    sleep: (count) => (count === 1 ? "1 bed" : `${count} beds`),
    work: (count) => (count === 1 ? "1 place to work" : `${count} places to work`),
    plant: (count) => (count === 1 ? "1 plant" : `${count} plants`),
    effect: (count) =>
      count === 1 ? "1 effect such as fire or smoke" : `${count} effects such as fire or smoke`,
    marker: (count) => (count === 1 ? "1 marker" : `${count} markers`),
  },
  pickedKind: (what) => `${what} picked`,
  alongKind: (what) => `Going along: ${what}. Nothing to pick, but inside what is picked.`,
  pickedAll: (count, kinds) =>
    `${count === 1 ? "1 object picked" : `${count} objects picked`}: ${kinds.join(", ")}`,
  heading: "How far and which way",
  height: "Up or down",
  turned: "Turned",
  collisionClear: "Touches nothing of the other mod any more",
  details: "Show why",
  hideDetails: "Hide why",
  fromAbove: "Look from above",
  showAll: "Show all",
  around: (metres) => `How far around the spot objects are shown: ${metres}`,
  toolMenu: "Tools",
  ringWheel: (dial) => `Mouse wheel here: ${dial}`,
  ringWheelHeld: (modifier, dial) => `Hold ${modifier} + mouse wheel here: ${dial}`,
  gestureTip: (modifier, dial) =>
    `To change the ${dial.toLowerCase()}, hold ${modifier} and move the mouse up or down, or turn the mouse wheel`,
  on: "on",
  off: "off",
  level: "Level",
  step: "Step",
  turnBy: "Turn by",
  opacity: "Opacity",
  radius: "Around",
  hideShow: "Hide or show what is picked",
  hidden: (count) => (count === 1 ? "1 object hidden" : `${count} objects hidden`),
  shown: (count) => (count === 1 ? "1 object shown again" : `${count} objects shown again`),
  pickFirst: "pick objects first",
  editTarget: "What clicks pick",
  editObjects: "Objects: clicks pick objects",
  editPaths: "Paths: clicks pick pieces of path, never objects",
  editPathsHint:
    "Click a piece of path to pick it, near its edge to pick the edge. Hold Shift and click to add, hold Ctrl and click to take in or out, Esc picks nothing.",
  noPaths: "This view shows no paths to pick",
  triangles: (count) => (count === 1 ? "1 piece of path picked" : `${count} pieces of path picked`),
  edges: (count) => (count === 1 ? "1 edge picked" : `${count} edges picked`),
  clearPieces: "Pick no piece of path (Esc)",
  pickPiecesHint: "Pick pieces of path first",
};

const de: ViewControlTexts = {
  kinds: {
    object: (count) => (count === 1 ? "1 Objekt" : `${count} Objekte`),
    door: (count) => (count === 1 ? "1 Tür" : `${count} Türen`),
    light: (count) => (count === 1 ? "1 Licht" : `${count} Lichter, Feuerschalen oder Kerzen`),
    sit: (count) => (count === 1 ? "1 Sitzplatz" : `${count} Sitzplätze`),
    lean: (count) => (count === 1 ? "1 Platz zum Anlehnen" : `${count} Plätze zum Anlehnen`),
    sleep: (count) => (count === 1 ? "1 Bett" : `${count} Betten`),
    work: (count) => (count === 1 ? "1 Arbeitsplatz" : `${count} Arbeitsplätze`),
    plant: (count) => (count === 1 ? "1 Pflanze" : `${count} Pflanzen`),
    effect: (count) =>
      count === 1 ? "1 Effekt wie Feuer oder Rauch" : `${count} Effekte wie Feuer oder Rauch`,
    marker: (count) => (count === 1 ? "1 Markierung" : `${count} Markierungen`),
  },
  pickedKind: (what) => `${what} gewählt`,
  alongKind: (what) => `Geht mit: ${what}. Nicht wählbar, aber im Gewählten.`,
  pickedAll: (count, kinds) =>
    `${count === 1 ? "1 Objekt gewählt" : `${count} Objekte gewählt`}: ${kinds.join(", ")}`,
  heading: "Wie weit und wohin",
  height: "Hoch oder runter",
  turned: "Gedreht",
  collisionClear: "Berührt nichts mehr von der anderen Mod",
  details: "Warum zeigen",
  hideDetails: "Warum ausblenden",
  fromAbove: "Von oben ansehen",
  showAll: "Alles zeigen",
  around: (metres) => `Wie weit um die Stelle Objekte gezeigt werden: ${metres}`,
  toolMenu: "Werkzeuge",
  ringWheel: (dial) => `Mausrad hier: ${dial}`,
  ringWheelHeld: (modifier, dial) => `${modifier} halten + Mausrad hier: ${dial}`,
  gestureTip: (modifier, dial) =>
    `${dial} ändern: ${modifier} halten und die Maus hoch oder runter bewegen oder das Mausrad drehen`,
  on: "an",
  off: "aus",
  level: "Stufe",
  step: "Schritt",
  turnBy: "Drehen um",
  opacity: "Deckkraft",
  radius: "Umkreis",
  hideShow: "Gewähltes aus- oder einblenden",
  hidden: (count) => (count === 1 ? "1 Objekt ausgeblendet" : `${count} Objekte ausgeblendet`),
  shown: (count) =>
    count === 1 ? "1 Objekt wieder eingeblendet" : `${count} Objekte wieder eingeblendet`,
  pickFirst: "erst Objekte wählen",
  editTarget: "Was Klicks wählen",
  editObjects: "Objekte: Klicks wählen Objekte",
  editPaths: "Wege: Klicks wählen Wegstücke, nie Objekte",
  editPathsHint:
    "Klick ein Wegstück an, um es zu wählen, nah an seinem Rand, um den Rand zu wählen. Umschalt halten und klicken fügt hinzu, Strg halten und klicken nimmt dazu oder heraus, Esc wählt nichts.",
  noPaths: "Diese Ansicht zeigt keine Wege zum Wählen",
  triangles: (count) => (count === 1 ? "1 Wegstück gewählt" : `${count} Wegstücke gewählt`),
  edges: (count) => (count === 1 ? "1 Rand gewählt" : `${count} Ränder gewählt`),
  clearPieces: "Kein Wegstück wählen (Esc)",
  pickPiecesHint: "Erst Wegstücke wählen",
};

export const viewControlTexts: Record<Lang, ViewControlTexts> = { en, de };

/** The texts of the views' controls in the window's language. */
export function useViewControlTexts(): ViewControlTexts {
  return viewControlTexts[useSession().lang];
}
