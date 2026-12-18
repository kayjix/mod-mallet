// The tiles of the patch page (package 14): what is in a patch, as a short
// list of kinds with their counts, of which one shows its list on the right.
// Pure, so that the page only draws what these say.

import type { Group } from "./patch-list";

/** What a tile can hold: a group of decisions, or one of the other parts of the page. */
export type TileId = Group | "repairs" | "conflicts" | "check" | "report" | "written";

/** The tiles in the order the page lists them. */
export const TILE_ORDER: readonly TileId[] = [
  "collisions",
  "objects",
  "moves",
  "paths",
  "files",
  "other",
  "repairs",
  "conflicts",
  "check",
  "report",
  "written",
];

/** One tile with how many things it holds. */
export interface TileSpec {
  id: TileId;
  count: number;
}

/**
 * The tiles to show: those that hold something, in the page's order. The
 * report stays, as it is also there when nothing is decided.
 */
export function tilesOf(counts: Readonly<Partial<Record<TileId, number>>>): TileSpec[] {
  return TILE_ORDER.flatMap((id) => {
    const count = counts[id] ?? 0;
    return count > 0 || id === "report" ? [{ id, count }] : [];
  });
}

/**
 * The tile to show: the one asked for if it is there, else the first that
 * holds something, else the last (the report).
 */
export function chosenTile(wanted: TileId | null, tiles: readonly TileSpec[]): TileId {
  if (wanted !== null && tiles.some((tile) => tile.id === wanted)) {
    return wanted;
  }
  return tiles.find((tile) => tile.count > 0)?.id ?? "report";
}

const STORE = "mod-mallet.patchTiles";

/** Reads what was stored: the tile chosen for each patch; anything unknown is left out. */
export function tilesFromStored(text: string | null): Map<string, TileId> {
  const found = new Map<string, TileId>();
  try {
    const value: unknown = JSON.parse(text ?? "{}");
    if (typeof value === "object" && value !== null && !Array.isArray(value)) {
      for (const [patch, tile] of Object.entries(value)) {
        const known = TILE_ORDER.find((each) => each === tile);
        if (known !== undefined) {
          found.set(patch, known);
        }
      }
    }
  } catch {
    // Unreadable: nothing is remembered.
  }
  return found;
}

/** The text kept in the storage for the tiles chosen. */
export function tilesToStored(tiles: ReadonlyMap<string, TileId>): string {
  return JSON.stringify(Object.fromEntries(tiles));
}

function readStored(): Map<string, TileId> {
  try {
    return tilesFromStored(localStorage.getItem(STORE));
  } catch {
    return new Map();
  }
}

/** The tile chosen for each patch, kept for the next start as well. */
const remembered = readStored();

/** The tile last chosen for `patch`, if any. */
export function rememberedTile(patch: string): TileId | null {
  return remembered.get(patch) ?? null;
}

/** Keeps `tile` as the choice for `patch`. */
export function rememberTile(patch: string, tile: TileId): void {
  remembered.set(patch, tile);
  try {
    localStorage.setItem(STORE, tilesToStored(remembered));
  } catch {
    // Not being able to remember the choice is not worth an error.
  }
}

/**
 * The tile to start from, and to go to when the page is asked to show an
 * entry: the group of that entry if it has one, else the tile chosen last
 * for the patch.
 */
export function wantedTile(entryGroup: TileId | null | undefined, patch: string): TileId | null {
  return entryGroup ?? rememberedTile(patch);
}
