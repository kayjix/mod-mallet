// The pinned list (package 6): the spots the user marked "pin to solve
// later" (ADR 0050), found again from their keys so that the sidebar, the top
// bar and the overview can list them and open each. Pins live in the patch
// book; nothing here changes them.

import type { MapSpot } from "./generated/rendered-report";
import { spotKey } from "./patch.ts";
import { placeName } from "./place-file.ts";

/** One pinned spot, with what the list says about it. */
export interface PinnedSpot {
  key: string;
  spot: MapSpot;
  /** The place in words. */
  place: string;
  /** The objects of the spot, as the scan names them. */
  objects: string;
}

/** The pinned spots of a report, sorted by place; pins whose spot is gone are not listed. */
export function pinnedSpots(pins: ReadonlySet<string>, spots: Iterable<MapSpot>): PinnedSpot[] {
  if (pins.size === 0) {
    return [];
  }
  const found: PinnedSpot[] = [];
  const seen = new Set<string>();
  for (const spot of spots) {
    const key = spotKey(spot);
    if (key !== null && pins.has(key) && !seen.has(key)) {
      seen.add(key);
      found.push({ key, spot, place: placeName(spot.location), objects: spot.objects });
    }
  }
  return found.sort((a, b) => a.place.localeCompare(b.place) || a.objects.localeCompare(b.objects));
}

/** How many spots of `spots` are pinned. */
export const pinnedCount = (pins: ReadonlySet<string>, spots: Iterable<MapSpot>): number =>
  pinnedSpots(pins, spots).length;
