// The Steam achievements line (package 19, ADR 0123): a switch in the
// settings, off until the user turns it on, and the numbers read from
// Steam's local files while it is on. Kept in the browser's storage of the
// window like the theme.

import { useSyncExternalStore } from "react";

const KEY = "mod-mallet.steam-achievements";

function readStored(): boolean {
  try {
    return localStorage.getItem(KEY) === "on";
  } catch {
    return false;
  }
}

let current = readStored();
const listeners = new Set<() => void>();

/** Whether the user switched the Steam line on. */
export function steamLineOn(): boolean {
  return current;
}

/** Switches the Steam line on or off and keeps the choice. */
export function setSteamLine(on: boolean): void {
  current = on;
  try {
    localStorage.setItem(KEY, on ? "on" : "off");
  } catch {
    // Not being able to remember the choice is not worth an error.
  }
  for (const listener of listeners) {
    listener();
  }
}

/** Whether the Steam line is on, redrawn when it changes. */
export function useSteamLineOn(): boolean {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    steamLineOn,
    steamLineOn,
  );
}
