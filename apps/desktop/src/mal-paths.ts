// What Mal remembers about the places of the Paths page, per game: whether
// Mal makes proposals at all, which places the user told Mal to stay away
// from ("Not here any more"), which proposals were turned down ("Nonsense,
// again") and which were accepted. A habit of this window, kept in the
// browser's storage like the other things the window remembers per game.
// Pure functions on a plain value, so that a test can run them; the store
// at the end only keeps the value.

import { useSyncExternalStore } from "react";

/** What Mal knows of one place. */
export interface MalPlace {
  /** Silent: Mal stays away for good. Accepted: the user said "Perfect". */
  state: "silent" | "accepted" | null;
  /** The fingerprint of the place when the state was set or a proposal turned down. */
  fingerprint: string;
  /** The rungs of the ladder the user turned down, for this fingerprint. */
  rejected: string[];
}

/** Everything Mal remembers for a game. */
export interface MalMemory {
  /** Whether Mal makes proposals about paths at all. */
  enabled: boolean;
  /** By the key of the place. */
  places: Record<string, MalPlace>;
}

/** Mal before anything was said: on, remembering nothing. */
export function freshMemory(): MalMemory {
  return { enabled: true, places: {} };
}

/** Reads kept text; anything damaged is Mal before anything was said. */
export function parseMemory(text: string | null): MalMemory {
  if (text === null) {
    return freshMemory();
  }
  try {
    const value = JSON.parse(text) as Partial<MalMemory>;
    const places: Record<string, MalPlace> = {};
    for (const [key, place] of Object.entries(value.places ?? {})) {
      if (typeof place === "object" && place !== null) {
        places[key] = {
          state: place.state === "silent" || place.state === "accepted" ? place.state : null,
          fingerprint: typeof place.fingerprint === "string" ? place.fingerprint : "",
          rejected: Array.isArray(place.rejected)
            ? place.rejected.filter((rung): rung is string => typeof rung === "string")
            : [],
        };
      }
    }
    return { enabled: value.enabled !== false, places };
  } catch {
    return freshMemory();
  }
}

const known = (memory: MalMemory, key: string): MalPlace =>
  memory.places[key] ?? { state: null, fingerprint: "", rejected: [] };

/** The memory with one place changed. */
function put(memory: MalMemory, key: string, place: MalPlace): MalMemory {
  return { ...memory, places: { ...memory.places, [key]: place } };
}

/** The memory with Mal switched on or off. */
export function withEnabled(memory: MalMemory, enabled: boolean): MalMemory {
  return { ...memory, enabled };
}

/** Whether Mal stays away from the place for good. */
export function isSilent(memory: MalMemory, key: string): boolean {
  return known(memory, key).state === "silent";
}

/** Whether the user accepted a proposal for the place. */
export function isAccepted(memory: MalMemory, key: string): boolean {
  return known(memory, key).state === "accepted";
}

/** Whether Mal may read the place for a proposal: on, and not told to stay away. */
export function mayLook(memory: MalMemory, key: string): boolean {
  return memory.enabled && !isSilent(memory, key);
}

/**
 * Whether what Mal remembers as accepted no longer holds: the choice is
 * gone from the patch (taken back there), or the place reads otherwise than
 * when it was accepted. `keptFingerprint` is that of the choice in the
 * patch, `fingerprint` that of the place now (null while not read).
 */
export function acceptanceStale(
  memory: MalMemory,
  key: string,
  keptFingerprint: string | null,
  fingerprint: string | null,
): boolean {
  return (
    isAccepted(memory, key) &&
    (keptFingerprint === null || (fingerprint !== null && keptFingerprint !== fingerprint))
  );
}

/** Whether Mal may make a proposal for the place: on, not told to stay away, nothing accepted. */
export function mayPropose(memory: MalMemory, key: string): boolean {
  return memory.enabled && known(memory, key).state === null;
}

/** "Not here any more": Mal stays away from the place, for the place as it reads now. */
export function withSilence(memory: MalMemory, key: string, fingerprint: string): MalMemory {
  return put(memory, key, { ...known(memory, key), state: "silent", fingerprint });
}

/** Takes the silence back; Mal may speak up again, with a clean slate. */
export function withoutSilence(memory: MalMemory, key: string): MalMemory {
  return put(memory, key, { state: null, fingerprint: "", rejected: [] });
}

/** "Perfect": the place is accepted as it reads now. */
export function withAcceptance(memory: MalMemory, key: string, fingerprint: string): MalMemory {
  return put(memory, key, { state: "accepted", fingerprint, rejected: [] });
}

/**
 * Whether the place reads otherwise than when Mal was told to stay away
 * (or when it was accepted): the module says so in a quiet line, and Mal
 * stays silent all the same.
 */
export function changedSince(memory: MalMemory, key: string, fingerprint: string): boolean {
  const place = known(memory, key);
  return place.state !== null && place.fingerprint !== "" && place.fingerprint !== fingerprint;
}

/**
 * The rungs turned down for the place as it reads now. A change of the
 * place (another fingerprint) makes the ladder start anew: nothing turned
 * down before counts.
 */
export function rejectedOf(memory: MalMemory, key: string, fingerprint: string): string[] {
  const place = known(memory, key);
  return place.fingerprint === fingerprint ? place.rejected : [];
}

/** "Nonsense, again": the rung is turned down for this place and never offered again. */
export function withRejected(
  memory: MalMemory,
  key: string,
  fingerprint: string,
  rung: string,
): MalMemory {
  const before = rejectedOf(memory, key, fingerprint);
  const place = known(memory, key);
  return put(memory, key, {
    state: place.state,
    fingerprint,
    rejected: before.includes(rung) ? before : [...before, rung],
  });
}

/** How many places Mal was told to stay away from, and how many rungs were turned down. */
export function counts(memory: MalMemory): { silent: number; rejected: number } {
  const places = Object.values(memory.places);
  return {
    silent: places.filter((place) => place.state === "silent").length,
    rejected: places.reduce((sum, place) => sum + place.rejected.length, 0),
  };
}

/** "Forget what I turned down": the rejections go, the silences stay. */
export function withoutRejections(memory: MalMemory): MalMemory {
  const places: Record<string, MalPlace> = {};
  for (const [key, place] of Object.entries(memory.places)) {
    if (place.state !== null) {
      places[key] = { ...place, rejected: [] };
    }
  }
  return { ...memory, places };
}

// --- The store: one memory per game, shared by everything that shows it. ---

const keyOf = (game: string) => `mallet.mal-paths.${game}`;
const cache = new Map<string, MalMemory>();
const listeners = new Set<() => void>();

function readStored(game: string): MalMemory {
  try {
    return parseMemory(localStorage.getItem(keyOf(game)));
  } catch {
    return freshMemory();
  }
}

/** What Mal remembers for `game`. The same value until it changes. */
export function malMemory(game: string): MalMemory {
  let memory = cache.get(game);
  if (memory === undefined) {
    memory = readStored(game);
    cache.set(game, memory);
  }
  return memory;
}

/** Keeps what Mal remembers for `game`, and tells everything that shows it. */
export function setMalMemory(game: string, memory: MalMemory): void {
  cache.set(game, memory);
  try {
    localStorage.setItem(keyOf(game), JSON.stringify(memory));
  } catch {
    // Not being able to remember is not worth an error.
  }
  for (const listener of listeners) {
    listener();
  }
}

/** What Mal remembers for `game`, and how to change it. */
export function useMalMemory(game: string): [MalMemory, (next: MalMemory) => void] {
  const memory = useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    () => malMemory(game),
  );
  return [memory, (next) => setMalMemory(game, next)];
}
