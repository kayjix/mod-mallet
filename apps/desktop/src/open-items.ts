// What is still open after the user's decisions (ADR 0107): the things
// Mal speaks up about next to the preferences it learned. Nothing here
// decides anything; it reads what the report and the decisions already say
// and counts what is left to look at.
//
// - paths: meshes between mods where characters lose places (ADR 0097)
//   that nobody decided or set aside;
// - patch: a patch of the user's own that does something but is not in the
//   game, or whose decisions the installed copy lacks (ADR 0070);
// - rescan: the setup changed since the report was made.
//
// Pure, so that a script can test it without a window.

import { isForeign, tickedOf } from "./book.ts";
import type { BookPatch, PatchBook } from "./generated/patch-book";
import type { ObjectRef, PathConflict, RenderedReport } from "./generated/rendered-report";
import { objectMovesOf } from "./moves.ts";
import { matchKey, objectsOf, type Pair, type PatchChoices } from "./patch.ts";
import { pathEditsOf } from "./path-edits.ts";
import { lostOf, openPathConflicts, pathFixesOf } from "./paths-between.ts";

/** How many things Mal names at once; the rest wait behind them. */
export const MOST_AT_ONCE = 3;

/** Where a patch stands in the game, as the patch page says it. */
export type PatchState = "in-game" | "switched-off" | "not-installed";

/** One thing that is open. */
export type OpenItem =
  | {
      kind: "paths";
      /** The meshes with something lost. */
      meshes: number;
      /** The places that lost their way, counting a door cut off as one. */
      places: number;
      /** The mesh the page of paths opens at; null for the first. */
      at: string | null;
    }
  | {
      kind: "patch";
      /** The patches concerned, the first one by name and identity. */
      patches: number;
      name: string;
      id: string;
      /** Not in the game at all, or in the game but lacking decisions. */
      state: "not-installed" | "behind";
      /** How many hidden objects the installed copy lacks; 0 where it is not installed. */
      missing: number;
    }
  | { kind: "rescan" };

/** What the selector reads. */
export interface OpenInput {
  report: RenderedReport;
  book: PatchBook | null;
  /** The choices that count, for what is decided about meshes. */
  choices: PatchChoices;
  /** The findings the user set aside. */
  ignored: ReadonlySet<string>;
  /** The collisions, for the objects a patch hides. */
  pairs: Pair[];
  /** Where a patch stands in the game. */
  stateOf: (patch: BookPatch) => PatchState;
  /** The objects the game's swap files hide for a patch. */
  installedObjects: (patch: BookPatch) => ObjectRef[];
  /** Whether the setup changed since the report was made. */
  setupChanged: boolean;
}

/** The places that lost their way in one mesh: those named, or the doors cut off where nothing is. */
function placesLostIn(conflict: PathConflict): number {
  const lost = lostOf(conflict).length;
  return lost > 0 ? lost : conflict.doorsCutOff;
}

/** The paths between mods that are open: how many meshes and places, and where to look first. */
function pathsItem(input: OpenInput): OpenItem | null {
  const open = openPathConflicts(input.report, input.choices, input.ignored);
  const places = open.reduce((sum, conflict) => sum + placesLostIn(conflict), 0);
  const first = open[0];
  if (first === undefined) {
    return null;
  }
  return { kind: "paths", meshes: open.length, places: Math.max(places, 1), at: first.navmesh };
}

/** What a patch does in the game, counted in decisions that make a change to files. */
function doesSomething(patch: BookPatch, pairs: Pair[]): { does: boolean; hidden: ObjectRef[] } {
  const ticked = tickedOf(patch);
  const hidden = objectsOf(pairs, ticked);
  const does =
    hidden.length > 0 ||
    objectMovesOf(ticked).length > 0 ||
    pathFixesOf(ticked).length > 0 ||
    pathEditsOf(ticked).length > 0;
  return { does, hidden };
}

/**
 * The patches of the user's own, switched on, that are not in the game or
 * lack decisions the book has. A switched-off patch is the user's word, and
 * a loaded one somebody else's.
 */
function patchItem(input: OpenInput): OpenItem | null {
  if (input.book === null) {
    return null;
  }
  const found: Extract<OpenItem, { kind: "patch" }>[] = [];
  for (const patch of input.book.patches) {
    if (isForeign(patch) || patch.off === true) {
      continue;
    }
    const { does, hidden } = doesSomething(patch, input.pairs);
    if (!does) {
      continue;
    }
    const state = input.stateOf(patch);
    if (state === "not-installed") {
      found.push({
        kind: "patch",
        patches: 1,
        name: patch.name,
        id: patch.id,
        state,
        missing: 0,
      });
    } else if (state === "in-game") {
      const installed = new Set(input.installedObjects(patch).map(matchKey));
      const missing = hidden.filter((object) => !installed.has(matchKey(object))).length;
      if (missing > 0) {
        found.push({
          kind: "patch",
          patches: 1,
          name: patch.name,
          id: patch.id,
          state: "behind",
          missing,
        });
      }
    }
  }
  const first = found[0];
  if (first === undefined) {
    return null;
  }
  // The first names the item; every patch counts in its size, so that a put-aside
  // item comes back when another patch falls behind.
  const missing = found.reduce((sum, each) => sum + each.missing, 0);
  return { ...first, patches: found.length, missing };
}

/** Everything open, the most pressing first: lost paths, then patches, then a rescan. */
export function openItemsOf(input: OpenInput): OpenItem[] {
  const items: (OpenItem | null)[] = [
    pathsItem(input),
    patchItem(input),
    input.setupChanged ? { kind: "rescan" } : null,
  ];
  return items.filter((item): item is OpenItem => item !== null);
}

/** What identifies an item for being put aside: its kind, and which patch it is about. */
export function itemKey(item: OpenItem): string {
  switch (item.kind) {
    case "paths":
      return "paths";
    case "patch":
      return `patch:${item.state}:${item.id}`;
    case "rescan":
      return "rescan";
  }
}

/** How much is open in an item, so that a bigger one than the one put aside asks again. */
export function sizeOf(item: OpenItem): number {
  switch (item.kind) {
    case "paths":
      return item.meshes + item.places;
    case "patch":
      return item.patches + item.missing;
    case "rescan":
      return 0;
  }
}

/**
 * The items that are not put aside, the first few. An item put aside
 * (`putAside`: its key and its size then) comes back only when it is bigger
 * than it was; it does not come back when it gets smaller.
 */
export function shownOf(items: OpenItem[], putAside: ReadonlyMap<string, number>): OpenItem[] {
  return items
    .filter((item) => {
      const was = putAside.get(itemKey(item));
      return was === undefined || sizeOf(item) > was;
    })
    .slice(0, MOST_AT_ONCE);
}
