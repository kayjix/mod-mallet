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

/** How long a request for a mode, such as "Show in 3D", holds, in milliseconds. */
const ASKED_FOR_MS = 3_000;

let asked: { mode: MapMode; until: number } | null = null;

/**
 * Asks for the map to open in `mode` once, without changing what the user
 * chose: "Show in 3D" on a page that leads to the map. It holds for a few
 * seconds, so that opening the map is the one thing that reads it.
 */
export function askForMapMode(mode: MapMode, now: number = Date.now()): void {
  asked = { mode, until: now + ASKED_FOR_MS };
}

/** The mode the map starts in: what was just asked for, else what the user chose last, else the relief. */
export function startingMapMode(now: number = Date.now()): MapMode {
  if (asked !== null && now < asked.until) {
    return asked.mode;
  }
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
