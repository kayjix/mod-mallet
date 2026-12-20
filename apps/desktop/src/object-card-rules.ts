// What the card of an object picked in a 3D view may offer for hiding it
// (ADR 0105, 3d-interaction book). Pure, so that a script can test it.

import type { SpotPart } from "./generated/rendered-report";
import { goesWithSide } from "./patch.ts";

/**
 * How a part of a spot is hidden from its card: "with-side" where hiding the
 * side's mod takes it along (the card's button chooses the side), else
 * "on-its-own": an object of the game a mod changed stays when the other mod
 * is chosen, and a part the scan marks as not hideable is hidden alone, after
 * what ties it (a quest, a script), with the warnings of any object. Nothing
 * withholds the button; the ties may only turn it into a note that says why.
 */
export function hideKindOf(part: SpotPart): "with-side" | "on-its-own" {
  return goesWithSide(part) ? "with-side" : "on-its-own";
}

/** What the card offers for hiding an object once its ties are asked. */
export type HideOffer = "asking" | "locked" | "careful" | "free";

/**
 * The offer of the hide button: `anchors` is `undefined` while asking, `null`
 * where the ties cannot be told. Where they cannot be told the scan's own
 * flags decide, and an object the scan marked as not hideable or anchored is
 * withheld (fail closed): an unreadable answer never turns into "free".
 */
export function hideOfferOf(
  anchors: { verdict: "free" | "careful" | "locked" } | null | undefined,
  scan: { anchored?: boolean | null; hideable?: boolean | null },
): HideOffer {
  if (anchors === undefined) {
    return "asking";
  }
  if (anchors === null) {
    return scan.anchored === true || scan.hideable === false ? "locked" : "free";
  }
  return anchors.verdict;
}
