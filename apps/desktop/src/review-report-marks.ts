// Which places of the report in "Step by step" were not fine in the game. A
// decision at a place is kept under the key of its spot, of its collision as
// a whole, or of the object it hides, so the report goes by the place instead
// of by those keys. Pure, so that a test can run it.

import { type CheckPlace, placeKey } from "./game-check.ts";
import { type NotFineMark, type NotFinePlace, testOfKey } from "./game-check-tests.ts";
import type { MapSpot } from "./generated/rendered-report";

/** The key of the place a spot lies at, as the check list names its rows. */
export function spotPlaceKey(location: MapSpot["location"]): string {
  const place: CheckPlace =
    location.type === "interior"
      ? { type: "interior", cell: location.cell }
      : { type: "exterior", world: location.world, x: location.x, y: location.y };
  return placeKey(place);
}

/** The key of the place a not-fine entry stands at; a test place's is the place it names. */
function placeKeyOf(entry: NotFinePlace): string {
  const test = entry.test === undefined ? undefined : testOfKey(entry.key);
  return test === undefined ? entry.key : placeKey(test.place);
}

/**
 * The latest time a place of the report was not fine in the game, if it was.
 * `placeKeys` are the places the report's place lies at (one per spot) and
 * `decided` whether the patch changes something there: a place the patch
 * leaves alone shows no mark.
 */
export function reportMark(
  entries: readonly NotFinePlace[],
  placeKeys: readonly string[],
  decided: boolean,
): NotFineMark | null {
  if (!decided) {
    return null;
  }
  let latest: NotFineMark | null = null;
  for (const entry of entries) {
    if (!placeKeys.includes(placeKeyOf(entry)) || (latest !== null && entry.at <= latest.at)) {
      continue;
    }
    latest = { at: entry.at, ...(entry.note === undefined ? {} : { note: entry.note }) };
  }
  return latest;
}
