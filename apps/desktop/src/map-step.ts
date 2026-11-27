// What the world map of "Step by step" needs besides the map itself: the
// names of interiors to read, and the order of its list. Pure, so that a
// script can test it without a window.

import type { WorkKind } from "./map-places";

/** The kinds of collisions, the worst first. */
export const KINDS_WORST_FIRST: WorkKind[] = ["duplicate", "door", "overlap", "deep", "touch"];

/**
 * An interior's editor name to read: words apart and numbers set off
 * ("SightlessPit03" becomes "Sightless Pit 03"). Names that cannot be
 * told apart in words stay as they are.
 */
export function readableCell(name: string): string {
  const spaced = name
    .replace(/[_]+/g, " ")
    .replace(/([a-z])([A-Z])/g, "$1 $2")
    .replace(/([A-Z]+)([A-Z][a-z])/g, "$1 $2")
    .replace(/([A-Za-z])(\d)/g, "$1 $2")
    .replace(/(\d)([A-Z])/g, "$1 $2")
    .replace(/\s+/g, " ")
    .trim();
  return spaced === "" ? name : spaced;
}

/** A plugin's name without its extension. */
export const pluginName = (plugin: string) => plugin.replace(/\.(esp|esm|esl)$/i, "");

/** What the list of interiors orders by. */
export interface InsideRow {
  key: string;
  kind: WorkKind;
  decided: boolean;
  /** The name to read. */
  place: string;
}

/** Open before decided, worse kinds first, then by name. */
export function compareInside(a: InsideRow, b: InsideRow): number {
  if (a.decided !== b.decided) {
    return a.decided ? 1 : -1;
  }
  const worse = KINDS_WORST_FIRST.indexOf(a.kind) - KINDS_WORST_FIRST.indexOf(b.kind);
  return worse !== 0 ? worse : a.place.localeCompare(b.place, undefined, { sensitivity: "base" });
}
