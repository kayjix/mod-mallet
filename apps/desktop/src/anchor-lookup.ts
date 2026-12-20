// What the game ties in among several objects, looked up by the object and
// never by its place in a list: two askings about the same objects in
// another order must not hand one object another's verdict.

import type { ObjectAnchors } from "./generated/object-anchors";
import { matchKey } from "./patch.ts";

/** The answers of the game about some objects, by {@link matchKey} of the object. */
export type AnchorsByKey = ReadonlyMap<string, ObjectAnchors>;

/** The answers `found` gives, by object. */
export function anchorsByKey(found: readonly ObjectAnchors[]): AnchorsByKey {
  return new Map(found.map((one) => [matchKey(one.object), one] as const));
}

/**
 * Whether the game relies on `object` staying where it is: its own answer,
 * or, where the game could not be asked or gave none for it, the flag the
 * scan put on the object.
 */
export function isLocked(
  anchors: AnchorsByKey | null | undefined,
  object: { id: { plugin: string; localId: number }; anchored?: boolean | null },
): boolean {
  const own = anchors?.get(matchKey(object.id));
  return own === undefined ? object.anchored === true : own.verdict === "locked";
}
