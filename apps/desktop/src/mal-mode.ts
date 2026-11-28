// How present Mal the Rubber Mallet is in the window (ADR 0107): always
// in the corner, only where there is something to say, or not at all. A
// habit of this window like the theme, kept in the browser's storage of
// the window and shared at once by everything that shows or sets it.

import { useSyncExternalStore } from "react";

export type MalMode = "always" | "needed" | "hidden";

export const MAL_MODES: readonly MalMode[] = ["always", "needed", "hidden"];

const KEY = "mod-mallet.mal";

/** Reads a stored word; anything unknown is Mal always there. */
export function malModeOf(stored: string | null): MalMode {
  return MAL_MODES.find((mode) => mode === stored) ?? "always";
}

function readStored(): MalMode {
  try {
    return malModeOf(localStorage.getItem(KEY));
  } catch {
    return "always";
  }
}

let current: MalMode = readStored();
const listeners = new Set<() => void>();

/** Sets how present Mal is, and keeps it for the next start. */
export function setMalMode(next: MalMode): void {
  current = next;
  try {
    localStorage.setItem(KEY, next);
  } catch {
    // Not being able to remember the choice is not worth an error.
  }
  for (const listener of listeners) {
    listener();
  }
}

/** How present Mal is. */
export function useMalMode(): MalMode {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    () => current,
  );
}

/**
 * Whether Mal is in the corner: always where the user wants it so, only
 * with something to say where they asked for that, never where they hid
 * it. Mal stays while the panel is open or something Mal did is shown, so
 * that nothing the user is looking at disappears.
 */
export function malShown(mode: MalMode, saying: number, keep: boolean): boolean {
  return keep || mode === "always" || (mode === "needed" && saying > 0);
}
