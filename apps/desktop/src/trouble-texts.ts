// The texts of the trouble report of mods: the grade, the one
// reason in a sentence, the numbers and the ways out, in every language.
// The scan carries no prose: it says a grade and the key of a reason.

import { useSession } from "./Actions";
import type { ModTrouble } from "./generated/rendered-report";
import type { Lang } from "./i18n";

export interface TroubleTexts {
  /** The column of the Mods page, its filter and its sort. */
  column: string;
  filterLabel: string;
  filter: { all: string; trouble: string };
  sortBy: string;
  grade: Record<ModTrouble["grade"], string>;
  /** Why the mod has its grade, one sentence from the numbers of its report. */
  reason: (trouble: ModTrouble) => string;
  /** The report in the expanded mod. */
  title: string;
  numbers: {
    spots: string;
    otherMods: string;
    regions: string;
    cells: string;
    interiors: string;
    brokenPaths: string;
    overridden: string;
    lostFiles: string;
    share: string;
  };
  shareOf: (inConflict: number, placed: number) => string;
  partnersTitle: string;
  partner: (name: string, spots: number) => string;
  hotspotsTitle: string;
  hotspot: (where: string, spots: number) => string;
  /** A cell of the world as text. */
  cell: (world: string, x: number, y: number) => string;
  moreHotspots: (count: number) => string;
  /** The pairs the mod meets at many places. */
  pairsTitle: string;
  pair: (other: string, spots: number, regions: number, passages: number) => string;
  askPair: string;
  /** The three ways. */
  waysTitle: string;
  waysIntro: string;
  remove: { title: string; text: string; button: string };
  trim: { title: string; text: string; button: string };
  win: { title: string; text: string; button: string };
  noPlaces: string;
  /** What a way would do, before it is taken. */
  preview: (
    way: "trim" | "win",
    mod: string,
    p: {
      places: number;
      passages: number;
      spots: number;
      hidden: number;
      staying: number;
    },
  ) => string;
  previewLosing: (list: string) => string;
  previewDoors: (count: number) => string;
  previewPaths: (count: number) => string;
  keepsRest: string;
  intoPatch: (patch: string) => string;
  take: Record<"trim" | "win", string>;
  taking: string;
  done: (way: "trim" | "win", places: number, objects: number, paths: number) => string;
  left: (count: number) => string;
  pathsLeft: (count: number) => string;
  cancel: string;
  nothingToDo: string;
  removeAsk: (mod: string) => string;
  removeConfirm: string;
}

const NUMBERS_EN: TroubleTexts["numbers"] = {
  spots: "Collisions",
  otherMods: "With other mods",
  regions: "Regions",
  cells: "Places",
  interiors: "Closed spaces",
  brokenPaths: "Paths undone",
  overridden: "Records overridden",
  lostFiles: "Files lost",
  share: "Own objects in conflict",
};

const en: TroubleTexts = {
  column: "Trouble",
  filterLabel: "Trouble",
  filter: { all: "Any", trouble: "Makes trouble" },
  sortBy: "Trouble",
  grade: { fine: "Fine", minor: "Minor", notable: "Notable", severe: "Severe" },
  reason: (t) => {
    switch (t.reason) {
      case "breaks-paths":
        return `Its meshes undo the paths of other mods in ${t.brokenPaths} ${t.brokenPaths === 1 ? "place" : "places"}, so characters lose ground to walk on.`;
      case "mostly-in-conflict":
        return `${Math.round(t.conflictPermille / 10)} % of the objects it places collide with other mods' objects.`;
      case "spread-wide":
        return `It collides in ${t.regions + t.interiors} regions and closed spaces: it cannot be sorted out in one town.`;
      case "many-mods":
        return `It collides with ${t.otherMods} other mods.`;
      case "loses-files":
        return `${t.lostFiles} of its files lose against other mods' files, so much of it never shows.`;
      case "many-places":
        return `${t.spots} collisions, mostly in the same few places.`;
      case "few-places":
        return `${t.spots === 1 ? "One collision" : `${t.spots} collisions`}, in few places.`;
      default:
        return "Nothing that needs a decision.";
    }
  },
  title: "Trouble report",
  numbers: NUMBERS_EN,
  shareOf: (inConflict, placed) => `${inConflict} of ${placed}`,
  partnersTitle: "Collides most with",
  partner: (name, spots) => `${name} (${spots})`,
  hotspotsTitle: "Where it collides",
  hotspot: (where, spots) => `${where}: ${spots}`,
  cell: (world, x, y) => `${world} ${x}, ${y}`,
  moreHotspots: (count) => `and ${count} more places`,
  pairsTitle: "Pairs that meet at many places",
  pair: (other, spots, regions, passages) =>
    `${other}: ${spots} collisions in ${regions} ${regions === 1 ? "region" : "regions"}${passages > 0 ? `, ${passages} ${passages === 1 ? "passage" : "passages"} built twice` : ""}`,
  askPair: "Decide this pair",
  waysTitle: "What to do about it",
  waysIntro:
    "Three ways, each with a preview before anything is written. Trimming and letting win are decisions in your patch; one undo takes them back.",
  remove: {
    title: "Remove",
    text: "Switches the mod off in your mod manager. Plugins of other mods that need it are named first.",
    button: "Remove the mod…",
  },
  trim: {
    title: "Trim",
    text: "Hides every object of this mod that is in a collision and takes back its changes to paths at those places. Its scripts, characters and everything that collides with nothing stay.",
    button: "Trim…",
  },
  win: {
    title: "Let it win",
    text: "Hides the other mods' objects at every place they share with this mod. This mod stays whole.",
    button: "Let it win…",
  },
  noPlaces: "No open place with another mod is left for this mod: nothing to trim or win.",
  preview: (way, mod, p) =>
    way === "trim"
      ? `${p.hidden} objects of ${mod} would be hidden at ${p.places} ${p.places === 1 ? "place" : "places"} (${p.spots} open spots${p.passages > 0 ? `, ${p.passages} passages` : ""}); ${p.staying} stay because the game needs them or they are the game's own.`
      : `${p.hidden} objects of the other mods would be hidden at ${p.places} ${p.places === 1 ? "place" : "places"} (${p.spots} open spots${p.passages > 0 ? `, ${p.passages} passages` : ""}); ${p.staying} stay because the game needs them or they are the game's own.`,
  previewLosing: (list) => `Lost: ${list}.`,
  previewDoors: (count) =>
    `${count} ${count === 1 ? "place" : "places"} with stacked doors are left for the door panel.`,
  previewPaths: (count) =>
    `${count} ${count === 1 ? "mesh of paths" : "meshes of paths"} at those places the mod wins would be taken back to the version before it.`,
  keepsRest:
    "Everything else of the mod stays: scripts, characters and what collides with nothing.",
  intoPatch: (patch) => `The decisions go into the patch "${patch}".`,
  take: { trim: "Trim into the patch", win: "Let it win in the patch" },
  taking: "Asking the game what ties these objects in…",
  done: (way, places, objects, paths) =>
    `${way === "trim" ? "Trimmed" : "Won"}: ${places} ${places === 1 ? "place" : "places"} decided, ${objects} objects hidden${paths > 0 ? `, ${paths} meshes of paths taken back` : ""}.`,
  left: (count) =>
    `${count} ${count === 1 ? "place was" : "places were"} left open for you: characters walk on what would go there, or it is tied in.`,
  pathsLeft: (count) =>
    `${count} broken ${count === 1 ? "mesh of paths has" : "meshes of paths have"} no safe repair and stay${count === 1 ? "s" : ""} with the Paths page.`,
  cancel: "Cancel",
  nothingToDo: "Nothing could be decided here.",
  removeAsk: (mod) => `Switch off ${mod} in your mod manager?`,
  removeConfirm: "Switch it off",
};

const de: TroubleTexts = {
  column: "Ärger",
  filterLabel: "Ärger",
  filter: { all: "Alle", trouble: "Macht Ärger" },
  sortBy: "Ärger",
  grade: { fine: "In Ordnung", minor: "Gering", notable: "Spürbar", severe: "Schwer" },
  reason: (t) => {
    switch (t.reason) {
      case "breaks-paths":
        return `Ihre Meshes machen in ${t.brokenPaths} ${t.brokenPaths === 1 ? "Ort" : "Orten"} die Wege anderer Mods kaputt, Figuren verlieren Boden zum Laufen.`;
      case "mostly-in-conflict":
        return `${Math.round(t.conflictPermille / 10)} % der Objekte, die sie aufstellt, kollidieren mit Objekten anderer Mods.`;
      case "spread-wide":
        return `Sie kollidiert in ${t.regions + t.interiors} Gegenden und geschlossenen Räumen: Mit einer Stadt ist es nicht getan.`;
      case "many-mods":
        return `Sie kollidiert mit ${t.otherMods} anderen Mods.`;
      case "loses-files":
        return `${t.lostFiles} ihrer Dateien verlieren gegen Dateien anderer Mods, vieles von ihr kommt nie zum Zug.`;
      case "many-places":
        return `${t.spots} Kollisionen, meist an denselben wenigen Orten.`;
      case "few-places":
        return `${t.spots === 1 ? "Eine Kollision" : `${t.spots} Kollisionen`}, an wenigen Orten.`;
      default:
        return "Nichts, das eine Entscheidung braucht.";
    }
  },
  title: "Ärger-Zeugnis",
  numbers: {
    spots: "Kollisionen",
    otherMods: "Mit anderen Mods",
    regions: "Gegenden",
    cells: "Orte",
    interiors: "Geschlossene Räume",
    brokenPaths: "Zerstörte Wege",
    overridden: "Überschriebene Datensätze",
    lostFiles: "Verlorene Dateien",
    share: "Eigene Objekte im Konflikt",
  },
  shareOf: (inConflict, placed) => `${inConflict} von ${placed}`,
  partnersTitle: "Kollidiert am meisten mit",
  partner: (name, spots) => `${name} (${spots})`,
  hotspotsTitle: "Wo sie kollidiert",
  hotspot: (where, spots) => `${where}: ${spots}`,
  cell: (world, x, y) => `${world} ${x}, ${y}`,
  moreHotspots: (count) => `und ${count} weitere Orte`,
  pairsTitle: "Paare, die sich an vielen Orten treffen",
  pair: (other, spots, regions, passages) =>
    `${other}: ${spots} Kollisionen in ${regions} ${regions === 1 ? "Gegend" : "Gegenden"}${passages > 0 ? `, ${passages} ${passages === 1 ? "Passage" : "Passagen"} doppelt gebaut` : ""}`,
  askPair: "Dieses Paar entscheiden",
  waysTitle: "Was tun?",
  waysIntro:
    "Drei Wege, jeder mit Vorschau, bevor etwas geschrieben wird. Abspecken und Gewinnen lassen sind Entscheidungen in deinem Patch; ein Rückgängig nimmt sie zurück.",
  remove: {
    title: "Entfernen",
    text: "Schaltet die Mod in deinem Mod-Manager aus. Plugins anderer Mods, die sie brauchen, werden vorher genannt.",
    button: "Mod entfernen …",
  },
  trim: {
    title: "Abspecken",
    text: "Versteckt jedes Objekt dieser Mod, das in einer Kollision steht, und nimmt ihre Änderungen an Wegen an diesen Orten zurück. Ihre Skripte, Figuren und alles, was mit nichts kollidiert, bleiben.",
    button: "Abspecken …",
  },
  win: {
    title: "Gewinnen lassen",
    text: "Versteckt die Objekte der anderen Mods an jedem Ort, den sie mit dieser Mod teilen. Diese Mod bleibt ganz.",
    button: "Gewinnen lassen …",
  },
  noPlaces:
    "Für diese Mod ist kein offener Ort mit einer anderen Mod mehr da: Nichts zum Abspecken oder Gewinnen.",
  preview: (way, mod, p) =>
    way === "trim"
      ? `${p.hidden} Objekte von ${mod} würden an ${p.places} ${p.places === 1 ? "Ort" : "Orten"} versteckt (${p.spots} offene Stellen${p.passages > 0 ? `, ${p.passages} Passagen` : ""}); ${p.staying} bleiben, weil das Spiel sie braucht oder sie dem Spiel gehören.`
      : `${p.hidden} Objekte der anderen Mods würden an ${p.places} ${p.places === 1 ? "Ort" : "Orten"} versteckt (${p.spots} offene Stellen${p.passages > 0 ? `, ${p.passages} Passagen` : ""}); ${p.staying} bleiben, weil das Spiel sie braucht oder sie dem Spiel gehören.`,
  previewLosing: (list) => `Verloren geht: ${list}.`,
  previewDoors: (count) =>
    `${count} ${count === 1 ? "Ort" : "Orte"} mit gestapelten Türen bleiben für die Türen-Ansicht.`,
  previewPaths: (count) =>
    `${count} ${count === 1 ? "Weg-Mesh" : "Weg-Meshes"}, die die Mod gewinnt, würden auf die Version davor zurückgesetzt.`,
  keepsRest: "Alles andere der Mod bleibt: Skripte, Figuren und was mit nichts kollidiert.",
  intoPatch: (patch) => `Die Entscheidungen kommen in den Patch „${patch}“.`,
  take: { trim: "Im Patch abspecken", win: "Im Patch gewinnen lassen" },
  taking: "Frage das Spiel, was diese Objekte festhält …",
  done: (way, places, objects, paths) =>
    `${way === "trim" ? "Abgespeckt" : "Gewonnen"}: ${places} ${places === 1 ? "Ort" : "Orte"} entschieden, ${objects} Objekte versteckt${paths > 0 ? `, ${paths} Weg-Meshes zurückgenommen` : ""}.`,
  left: (count) =>
    `${count} ${count === 1 ? "Ort blieb" : "Orte blieben"} dir überlassen: Dort laufen Figuren auf dem, was wegginge, oder es hängt am Spiel.`,
  pathsLeft: (count) =>
    `${count} kaputte${count === 1 ? "s Weg-Mesh hat" : " Weg-Meshes haben"} keine sichere Reparatur und bleib${count === 1 ? "t" : "en"} bei den Wegen.`,
  cancel: "Abbrechen",
  nothingToDo: "Hier ließ sich nichts entscheiden.",
  removeAsk: (mod) => `${mod} in deinem Mod-Manager ausschalten?`,
  removeConfirm: "Ausschalten",
};

export const troubleTexts: Record<Lang, TroubleTexts> = { en, de };

/** The texts in the window's language. */
export function useTroubleTexts(): TroubleTexts {
  return troubleTexts[useSession().lang];
}
