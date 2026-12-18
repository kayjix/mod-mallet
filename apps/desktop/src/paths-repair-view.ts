// What the view of the page of paths shows: the place as the game has it
// today, or with the repair drawn over it. One value for every card type
// (paths between mods, laid over each other, laid anew, places of "Mallet
// your world"), switched by the eye at the right of the view's bar and by
// the switch of the legend; the choice stays while the window is open and
// the user goes from card to card. Pure, so that a test can run it.

import type { PathGroup, PathsOverlay } from "./paths-layer.ts";
import { fadedGroups, type RepairLook, repairGroups } from "./paths-repair-draw.ts";
import { SharedValue } from "./shared-value.ts";

/** What the view shows: the game as it is now, or with the repair. */
export type RepairView = "game" | "repair";

/** What the view shows, for every card at once; it starts with the repair. */
export const repairView = new SharedValue<RepairView>("repair");

/** The other side of the switch. */
export function otherView(view: RepairView): RepairView {
  return view === "repair" ? "game" : "repair";
}

/** Whether the eye is open: the repair is drawn. */
export function repairVisible(view: RepairView): boolean {
  return view === "repair";
}

/** Whether the place is drawn as the game has it today. */
export function showsGame(view: RepairView): boolean {
  return view === "game";
}

/**
 * The groups of triangles a view draws: those around the repair (stepped
 * back while a part of the legend is lit, `stepBack`, which follows
 * the lit part of the repair unless given) and, only with the repair shown,
 * the repair itself. As in the game, the repair is never drawn.
 */
export function drawnGroups(
  around: readonly PathGroup[],
  repair: PathsOverlay | null,
  view: RepairView,
  look: RepairLook,
  stepBack: boolean = (look.lit ?? null) !== null,
): PathGroup[] {
  return [
    ...(stepBack && repairVisible(view) ? fadedGroups(around) : around),
    ...(repair !== null && repairVisible(view) ? repairGroups(repair, look) : []),
  ];
}

/** How a piece of path is drawn: by who made it, or as taken out. */
export type PieceStyle = "game" | "mod" | "repaired" | "takenOut";

/**
 * How a triangle of the paths the game uses is drawn, or null where it is
 * not drawn. As the game has it today (`asInGame`), what a repair of Mod
 * Mallet laid is left out and what it took out is drawn as the others are:
 * the green repair is gone from the picture.
 */
export function pieceStyle(
  maker: "game" | "mod" | "repair",
  takenOut: boolean,
  asInGame: boolean,
): PieceStyle | null {
  if (takenOut && !asInGame) {
    return "takenOut";
  }
  if (maker === "repair") {
    return asInGame ? null : "repaired";
  }
  return maker;
}
