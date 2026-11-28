// Which spots a group of Map collisions' worklist lists, and in which order
// (ADR 0040, 0072). A passage's group is a checklist: every spot of it
// stays listed whether it is decided or not, the decided ones below the
// open ones, each part in the group's own order. Deciding a spot moves its
// row down; it never makes a row vanish, so the rows the user picks from
// stay where they are while they work through the passage. In any other
// group "Hide decided spots" leaves the decided spots out.
//
// Pure, so that a script can test it without a window.

/** How the worklist narrows its groups. */
export interface Listing<T> {
  /** Whether "Hide decided spots" is on. */
  hideDecided: boolean;
  /** What the other filters (pinned only, the search) let through. */
  matches: (item: T) => boolean;
  /** Whether a spot is decided. */
  decided: (item: T) => boolean;
}

/**
 * Whether `item` is listed in its group; `checklist` is whether that group
 * is a passage's, whose decided spots are never left out.
 */
export function isListed<T>(item: T, checklist: boolean, listing: Listing<T>): boolean {
  return listing.matches(item) && (checklist || !listing.hideDecided || !listing.decided(item));
}

/**
 * The rows of a group whose spots are `items`, in the group's order: in a
 * passage's group (`checklist`) every spot the filters let through, the
 * open ones first and the decided ones after; elsewhere what is listed, in
 * the same order.
 */
export function rowsOf<T>(items: readonly T[], checklist: boolean, listing: Listing<T>): T[] {
  const listed = items.filter((item) => isListed(item, checklist, listing));
  if (!checklist) {
    return listed;
  }
  return [
    ...listed.filter((item) => !listing.decided(item)),
    ...listed.filter((item) => listing.decided(item)),
  ];
}
