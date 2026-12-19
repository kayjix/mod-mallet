// What the page of paths draws of the many nets that lie over each other:
// all of them, only what a repair lays, or only the game's; and whether the
// triangles a repair takes out are drawn at all, so that only the new net
// shows. One value for every card, switched by the bar of the view. Pure, so
// that a test can run it.

import type { PathGroup, PathKind } from "./paths-layer.ts";
import { SharedValue } from "./shared-value.ts";

/** Which nets are drawn: all, only the repair's, only the game's. */
export type NetsMode = "all" | "repair" | "game";

/** The modes in the order the bar goes through them. */
export const NETS_MODES: readonly NetsMode[] = ["all", "repair", "game"];

/** What the view draws of the paths. */
export interface PathsDisplay {
  nets: NetsMode;
  /** Whether what a repair takes out is left out of the picture. */
  hideTakenOut: boolean;
}

/** The start: everything, as before. */
export const ALL_PATHS: PathsDisplay = { nets: "all", hideTakenOut: false };

/** What the view draws, for every card at once while the window is open. */
export const pathsDisplay = new SharedValue<PathsDisplay>(ALL_PATHS);

/** The mode after `mode` when the bar's button is clicked. */
export function nextNets(mode: NetsMode): NetsMode {
  const at = NETS_MODES.indexOf(mode);
  return NETS_MODES[(at + 1) % NETS_MODES.length] ?? "all";
}

/** The kinds of what a repair takes out. */
const TAKEN_OUT: readonly PathKind[] = ["takenOut", "repairRemoved"];

/** The kinds that belong to the repair's net. */
const REPAIR_NET: readonly PathKind[] = ["repaired", "repairAdded"];

/** The kinds that belong to the game's net, and the other mods' (which only "all" shows). */
const GAME_NET: readonly PathKind[] = ["game"];
const MOD_NET: readonly PathKind[] = ["mod"];

/**
 * Whether a group of a kind is drawn. Without a kind (a group made by
 * something else) it always is, as what a lit mod's paths, and the paths
 * over nothing, which the legend points at.
 */
export function kindShown(kind: PathKind | undefined, display: PathsDisplay): boolean {
  if (kind === undefined) {
    return true;
  }
  if (display.hideTakenOut && TAKEN_OUT.includes(kind)) {
    return false;
  }
  switch (display.nets) {
    case "repair":
      return !GAME_NET.includes(kind) && !MOD_NET.includes(kind);
    case "game":
      return !REPAIR_NET.includes(kind) && !MOD_NET.includes(kind);
    default:
      return true;
  }
}

/** The groups to draw, left out where the display says so. */
export function filterGroups(groups: readonly PathGroup[], display: PathsDisplay): PathGroup[] {
  if (display === ALL_PATHS || (display.nets === "all" && !display.hideTakenOut)) {
    return [...groups];
  }
  return groups.filter((group) => kindShown(group.kind, display));
}

/** Whether the display leaves out anything, for the bar's switch to say so. */
export function narrowed(display: PathsDisplay): boolean {
  return display.nets !== "all" || display.hideTakenOut;
}
