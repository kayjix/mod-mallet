// The mallet skins (package 19): colours for the hammer, some free, some
// unlocked by an achievement. A skin is applied as CSS custom properties on
// the document's root plus the attribute `data-mallet-skin`; every drawing of
// the mallet reads `var(--mallet-*, <today's colour>)`, so that it looks as
// it always did where no skin is set. The choice is a habit of this window
// like the theme, kept in the browser's storage.

import { useSyncExternalStore } from "react";

/** The colours of a skin. */
export interface SkinColours {
  head: string;
  headShade: string;
  handle: string;
  handleShade: string;
  band: string;
}

/** One skin: free when `unlockedBy` is null, else earned with that achievement. */
export interface Skin {
  id: string;
  colours: SkinColours;
  unlockedBy: string | null;
}

/** The classic skin is today's mallet; applying it removes every override. */
export const CLASSIC = "classic";

/** Every skin, in the order they are offered. */
export const SKINS: readonly Skin[] = [
  {
    id: CLASSIC,
    colours: {
      head: "#FF7A18",
      headShade: "#FFA62B",
      handle: "#2EC4B6",
      handleShade: "#1B9C90",
      band: "#0B7285",
    },
    unlockedBy: null,
  },
  {
    id: "oak",
    colours: {
      head: "#1D1F24",
      headShade: "#3A3F48",
      handle: "#B5835A",
      handleShade: "#8A5F3C",
      band: "#5C3D24",
    },
    unlockedBy: null,
  },
  {
    id: "sunset",
    colours: {
      head: "#F8F9FA",
      headShade: "#FFFFFF",
      handle: "#FF7A18",
      handleShade: "#D95F0A",
      band: "#FFA62B",
    },
    unlockedBy: null,
  },
  {
    id: "glass",
    colours: {
      head: "#3FBF7F",
      headShade: "#8FE8B8",
      handle: "#2F9E6A",
      handleShade: "#1F7A50",
      band: "#CFF5E0",
    },
    unlockedBy: "patch-in-game",
  },
  {
    id: "dwarven",
    colours: {
      head: "#B08D57",
      headShade: "#D6B97E",
      handle: "#6B5B45",
      handleShade: "#4A3E2F",
      band: "#8A6A2F",
    },
    unlockedBy: "spots-100",
  },
  {
    id: "ebony",
    colours: {
      head: "#25232B",
      headShade: "#4A4658",
      handle: "#3B3744",
      handleShade: "#1E1C23",
      band: "#6E6A80",
    },
    unlockedBy: "night-owl",
  },
  {
    id: "gold",
    colours: {
      head: "#E6B422",
      headShade: "#FFE07A",
      handle: "#C58A12",
      handleShade: "#8F6209",
      band: "#FFF1B0",
    },
    unlockedBy: "spots-1000",
  },
  {
    id: "frost",
    colours: {
      head: "#9FD8F2",
      headShade: "#DDF3FC",
      handle: "#5E8FA8",
      handleShade: "#42697D",
      band: "#FFFFFF",
    },
    unlockedBy: "game-distance-100",
  },
];

/** The skin with this id, or the classic one. */
export function skinOf(id: string | null): Skin {
  return SKINS.find((skin) => skin.id === id) ?? (SKINS[0] as Skin);
}

/** Whether the skin may be worn: it is free, or its achievement is earned. */
export function isUnlocked(skin: Skin, earned: Readonly<Record<string, number>>): boolean {
  return skin.unlockedBy === null || skin.unlockedBy in earned;
}

/** The skin to wear: the chosen one if it exists and is unlocked, else the classic one. */
export function wornSkin(chosen: string | null, earned: Readonly<Record<string, number>>): Skin {
  const skin = skinOf(chosen);
  return isUnlocked(skin, earned) ? skin : skinOf(CLASSIC);
}

/** The custom properties of a skin; none for the classic one, which is what the drawings default to. */
export function skinProperties(skin: Skin): Record<string, string> {
  if (skin.id === CLASSIC) {
    return {};
  }
  const { head, headShade, handle, handleShade, band } = skin.colours;
  return {
    "--mallet-head": head,
    "--mallet-head-shade": headShade,
    "--mallet-handle": handle,
    "--mallet-handle-shade": handleShade,
    "--mallet-band": band,
  };
}

/** Every custom property a skin may set. */
const PROPERTIES = [
  "--mallet-head",
  "--mallet-head-shade",
  "--mallet-handle",
  "--mallet-handle-shade",
  "--mallet-band",
];

/** Puts a skin on the document's root; the classic skin clears the colours. */
export function applySkin(skin: Skin, root: HTMLElement = document.documentElement): void {
  const properties = skinProperties(skin);
  for (const name of PROPERTIES) {
    const value = properties[name];
    if (value === undefined) {
      root.style.removeProperty(name);
    } else {
      root.style.setProperty(name, value);
    }
  }
  root.setAttribute("data-mallet-skin", skin.id);
}

const KEY = "mod-mallet.mallet-skin";

function readStored(): string | null {
  try {
    return localStorage.getItem(KEY);
  } catch {
    return null;
  }
}

let current: string | null = readStored();
const listeners = new Set<() => void>();

/** The skin the user chose, null until they did. */
export function chosenSkin(): string | null {
  return current;
}

/** Keeps the chosen skin for the next start. */
export function chooseSkin(id: string): void {
  current = id;
  try {
    localStorage.setItem(KEY, id);
  } catch {
    // Not being able to remember the choice is not worth an error.
  }
  for (const listener of listeners) {
    listener();
  }
}

/** The id of the skin chosen, redrawn when it changes. */
export function useChosenSkin(): string | null {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    chosenSkin,
    chosenSkin,
  );
}
