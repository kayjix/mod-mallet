// When the decisions that take parts away are held back at a spot: while the
// game could not be asked what they would break, nothing is hidden on the
// word of "nobody walks here" or "nothing ties this in".

/** What of a spot's surroundings is not known (asked, or could not be read). */
export interface HideUnknowns {
  /** Where characters walk on the spot's parts. */
  walks: boolean;
  /** What the game ties in among the objects around the spot. */
  ties: boolean;
}

/**
 * What a hide control of a spot waits for, or null when it may act. The
 * keys, the menu entry and the decision bar ("side") need the walks; the
 * button that hides what the wand takes ("around") needs the ties too.
 */
export function hideHeldBack(
  scope: "side" | "around",
  unknown: HideUnknowns,
): "walks" | "ties" | null {
  if (unknown.walks) {
    return "walks";
  }
  return scope === "around" && unknown.ties ? "ties" : null;
}
