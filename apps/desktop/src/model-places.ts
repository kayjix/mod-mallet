// Where models are used, from the index of every placed object (package 6):
// what the asset pages and the object card list. The index covers the whole
// setup, so the list no longer depends on which places the window has read;
// what the window has read is only the fallback where the index cannot be
// read.

import type { ModelPlaces } from "./generated/model-places";
import type { ModelPlace } from "./model-uses.ts";
import type { PlaceRef } from "./place-file.ts";

/** The places to list and how many there are in all. */
export interface PlacesToList {
  places: ModelPlace[];
  total: number;
  /** Whether the list comes from the whole setup, not only from places read so far. */
  complete: boolean;
}

/**
 * The places of a model: those of the index where it could be read
 * (`remote` is not null), else what the window has read so far.
 */
export function placesToList(remote: ModelPlaces | null, seen: ModelPlace[]): PlacesToList {
  if (remote === null) {
    return { places: seen, total: seen.length, complete: false };
  }
  return {
    places: remote.places.map((each) => ({ place: each.place as PlaceRef, count: each.count })),
    total: remote.placeCount,
    complete: true,
  };
}
