// The texts of the patch page built anew (package 14): the tiles, the four
// numbers of the status card, the chips and the notice sentences, which say
// one thing in player words; names and numbers sit in the tooltips.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";
import type { TileId } from "./patch-tiles";

export interface PatchPageTexts {
  tiles: Record<TileId, string>;
  tilesLabel: string;
  /** The panel of a tile that holds nothing. */
  emptyPanel: string;
  /** The four big numbers of the status card. */
  statHidden: string;
  statMoved: string;
  statPaths: string;
  statFiles: string;
  /** Where the patch stands, in a chip. */
  chipInGame: string;
  chipNotYet: string;
  chipOff: string;
  /** The patch selector. */
  pickPatch: string;
  /** The line of the mods the patch is about. */
  modsLine: (count: number) => string;
  modState: Record<"loaded" | "missing" | "switched-off", string>;
  /** The notices, one sentence each. */
  swapperShort: string;
  unknownShort: string;
  oldModShort: string;
  pausedShort: string;
  /** The proofs of the file written. */
  proofsLine: string;
}

const en: PatchPageTexts = {
  tiles: {
    collisions: "Places where mods collide",
    objects: "Objects hidden on their own",
    moves: "Moved objects and merged doors",
    paths: "Repaired paths",
    repairs: "Paths repaired by the patch itself",
    files: "File choices",
    other: "Other decisions",
    conflicts: "Where patches disagree",
    check: "Check in the game",
    report: "Report",
    written: "What was written",
  },
  tilesLabel: "What is in the patch",
  emptyPanel: "Nothing is decided here yet.",
  statHidden: "Objects hidden",
  statMoved: "Objects moved",
  statPaths: "Paths repaired",
  statFiles: "File choices",
  chipInGame: "In the game",
  chipNotYet: "Not in the game yet",
  chipOff: "Switched off",
  pickPatch: "Patch",
  modsLine: (count) =>
    count === 1 ? "Mods this patch is about: 1" : `Mods this patch is about: ${count}`,
  modState: { loaded: "in the game", missing: "not installed", "switched-off": "switched off" },
  swapperShort: "Hiding objects needs one more mod that is not installed yet.",
  unknownShort: "The game has a patch that Mod Mallet does not list yet.",
  oldModShort: "An old Mod Mallet mod is still switched on.",
  pausedShort: "Some decisions wait for mods that are switched off.",
  proofsLine: "Read back after writing",
};

const de: PatchPageTexts = {
  tiles: {
    collisions: "Stellen, an denen Mods kollidieren",
    objects: "Für sich versteckte Objekte",
    moves: "Verschobene Objekte und zusammengelegte Türen",
    paths: "Reparierte Wege",
    repairs: "Wege, die der Patch selbst repariert",
    files: "Dateiwahlen",
    other: "Weitere Entscheidungen",
    conflicts: "Wo Patches uneins sind",
    check: "Im Spiel prüfen",
    report: "Bericht",
    written: "Was geschrieben wurde",
  },
  tilesLabel: "Was im Patch steckt",
  emptyPanel: "Hier ist noch nichts entschieden.",
  statHidden: "Objekte versteckt",
  statMoved: "Objekte verschoben",
  statPaths: "Wege repariert",
  statFiles: "Dateiwahlen",
  chipInGame: "Im Spiel",
  chipNotYet: "Noch nicht im Spiel",
  chipOff: "Ausgeschaltet",
  pickPatch: "Patch",
  modsLine: (count) => (count === 1 ? "Mods, um die es geht: 1" : `Mods, um die es geht: ${count}`),
  modState: { loaded: "im Spiel", missing: "nicht installiert", "switched-off": "ausgeschaltet" },
  swapperShort: "Zum Ausblenden braucht es noch eine Mod, die nicht installiert ist.",
  unknownShort: "Im Spiel liegt ein Patch, den Mod Mallet noch nicht aufführt.",
  oldModShort: "Eine alte Mod von Mod Mallet ist noch eingeschaltet.",
  pausedShort: "Manche Entscheidungen warten auf Mods, die ausgeschaltet sind.",
  proofsLine: "Nach dem Schreiben zurückgelesen",
};

export const patchPageTexts: Record<Lang, PatchPageTexts> = { en, de };

/** The texts in the window's language. */
export function usePatchPageTexts(): PatchPageTexts {
  return patchPageTexts[useSession().lang];
}
