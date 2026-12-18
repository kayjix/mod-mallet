// How the Map page draws the world: as the 3D relief, which is where it is
// at its best, or as the flat map. The relief is the start; a choice of the
// user is kept for the next time, in the browser's storage of the window.

/** The two ways to draw the map. */
export type MapMode = "flat" | "relief";

const KEY = "mod-mallet.mapMode";

/** Reads a stored word; anything unknown, or nothing, is the relief. */
export function mapModeOf(stored: string | null): MapMode {
  return stored === "flat" ? "flat" : "relief";
}

/** The mode the map starts in: what the user chose last, else the relief. */
export function startingMapMode(): MapMode {
  try {
    return mapModeOf(localStorage.getItem(KEY));
  } catch {
    return "relief";
  }
}

/** Keeps the user's own choice for the next time. */
export function rememberMapMode(mode: MapMode): void {
  try {
    localStorage.setItem(KEY, mode);
  } catch {
    // Not being able to remember the choice is not worth an error.
  }
}
