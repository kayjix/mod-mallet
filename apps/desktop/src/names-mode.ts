// The three states of the names switch (the T of the 3D views' toolbar):
// no text at all, only the names of places, or the names of everything.

/** What the 3D views write: nothing, the places' names, or places and objects. */
export type NamesMode = "off" | "places" | "all";

/** What a view starts with when nothing was chosen: the places, which keep the map readable. */
export const DEFAULT_NAMES: NamesMode = "places";

/**
 * What was stored for the switch. The switch used to be on or off, so
 * "on" still reads as everything.
 */
export function parseNamesMode(stored: string | null): NamesMode {
  switch (stored) {
    case "off":
    case "places":
    case "all":
      return stored;
    case "on":
      return "all";
    default:
      return DEFAULT_NAMES;
  }
}

/**
 * The state after a click or the key: off, places, everything, off again.
 * A view without places has two states, and so goes from off to everything.
 */
export function nextNamesMode(mode: NamesMode, withPlaces: boolean): NamesMode {
  if (mode === "off") {
    return withPlaces ? "places" : "all";
  }
  if (mode === "places") {
    return "all";
  }
  return "off";
}

/** Whether the names of places are written. */
export function writesPlaces(mode: NamesMode): boolean {
  return mode !== "off";
}

/** Whether the names of all marked objects are written. */
export function writesObjects(mode: NamesMode): boolean {
  return mode === "all";
}
