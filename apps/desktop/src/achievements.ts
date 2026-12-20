// The achievements of the app (package 19): what earns each of them, kept
// locally between runs. Pure apart from the browser's storage of the
// window, so that a script can test the rules.
//
// Most are computed from what the window knows (a {@link Snapshot}); the
// ones that happen outside of it (the hidden game) arrive as the window
// event {@link ACHIEVEMENT_EVENT} with the id in `detail.id`.

import { useSyncExternalStore } from "react";

/** The window event something else dispatches for an achievement it earns itself. */
export const ACHIEVEMENT_EVENT = "mallet:achievement";

/** What the window knows at one moment that achievements are earned from. */
export interface Snapshot {
  /** Whether a report is on show at all. */
  scanned: boolean;
  /** The patches of the user's with at least one decision. */
  patches: number;
  /** Whether a patch that counts is in the game. */
  patchInGame: boolean;
  /** How many collision spots are decided, and how many there are. */
  spotsDecided: number;
  spotsTotal: number;
  /** The file duels decided. */
  duels: number;
  /** Whether a pair of mods was decided as a whole. */
  pairWhole: boolean;
  /** Objects moved by hand, and whether stacked doors were merged. */
  moves: number;
  doorMerged: boolean;
  /** The places looked at in the game and found fine. */
  checked: number;
  /** The games that were scanned at least once. */
  games: number;
  /** The score of the game in use, null before a scan. */
  health: number | null;
  /** The automatic runs of "Fix my Skyrim" the book remembers. */
  runs: number;
  /** Broken paths between mods, and how many of them are decided. */
  pathsBroken: number;
  pathsDecided: number;
  /** Whether the user changed a decision since the last look. */
  changed: boolean;
  /** The game the score belongs to; empty when unknown. */
  game: string;
  /** The local hour of the day, 0 to 23. */
  hour: number;
  /** The local day, as `YYYY-MM-DD`. */
  day: string;
}

/** What is kept between runs. */
export interface Progress {
  /** The time each achievement was earned, in milliseconds since 1970. */
  earned: Record<string, number>;
  /** The most spots, places and duels ever seen decided. */
  peakSpots: number;
  peakChecked: number;
  peakDuels: number;
  /** The lowest score seen, for each game. */
  lowestHealth: Record<string, number>;
  /** Whether the window has looked at a setup before; the first look is taken in quietly. */
  seeded: boolean;
  /** The days the app was used, most recent last; the last 60 are kept. */
  days: string[];
}

/** A fresh, empty progress. */
export function emptyProgress(): Progress {
  return {
    earned: {},
    peakSpots: 0,
    peakChecked: 0,
    peakDuels: 0,
    lowestHealth: {},
    seeded: false,
    days: [],
  };
}

/** One achievement and what earns it; `test` is absent for those that arrive as an event. */
export interface Achievement {
  id: string;
  test?: (snapshot: Snapshot, progress: Progress) => boolean;
}

const DAYS_KEPT = 60;

/** Every achievement, in the order they are listed. */
export const ACHIEVEMENTS: readonly Achievement[] = [
  { id: "first-scan", test: (s) => s.scanned },
  { id: "first-patch", test: (s) => s.patches >= 1 },
  { id: "patch-in-game", test: (s) => s.patchInGame },
  { id: "three-patches", test: (s) => s.patches >= 3 },
  { id: "spots-100", test: (_, p) => p.peakSpots >= 100 },
  { id: "spots-1000", test: (_, p) => p.peakSpots >= 1000 },
  {
    id: "all-tidy",
    test: (s) => s.spotsTotal >= 5 && s.spotsDecided >= s.spotsTotal,
  },
  {
    id: "pathfinder",
    test: (s) => s.pathsBroken >= 1 && s.pathsDecided >= s.pathsBroken,
  },
  { id: "night-owl", test: (s) => s.changed && s.hour >= 3 && s.hour < 5 },
  { id: "three-games", test: (s) => s.games >= 3 },
  { id: "health-90", test: (s) => s.health !== null && s.health > 90 },
  { id: "health-100", test: (s) => s.health !== null && s.health >= 100 },
  {
    id: "comeback",
    test: (s, p) => s.health !== null && s.health > 80 && (p.lowestHealth[s.game] ?? 100) < 50,
  },
  { id: "fix-run", test: (s) => s.runs >= 1 },
  { id: "pair-whole", test: (s) => s.pairWhole },
  { id: "first-move", test: (s) => s.moves >= 1 },
  { id: "door-merge", test: (s) => s.doorMerged },
  { id: "place-checked", test: (_, p) => p.peakChecked >= 1 },
  { id: "ten-places-checked", test: (_, p) => p.peakChecked >= 10 },
  { id: "first-duel", test: (_, p) => p.peakDuels >= 1 },
  { id: "ten-duels", test: (_, p) => p.peakDuels >= 10 },
  { id: "regular", test: (_, p) => p.days.length >= 7 },
  { id: "secret-game" },
  { id: "game-distance-100" },
];

/** The ids that only arrive as events. */
export function isEventAchievement(id: string): boolean {
  return ACHIEVEMENTS.some((known) => known.id === id && known.test === undefined);
}

/** Whether `id` is an achievement of this version. */
export function isAchievement(id: string): boolean {
  return ACHIEVEMENTS.some((known) => known.id === id);
}

function numberOr(value: unknown, fallback: number): number {
  return typeof value === "number" && Number.isFinite(value) && value >= 0 ? value : fallback;
}

/** Reads kept text; anything unreadable is an empty progress, what is readable is kept. */
export function parseProgress(text: string | null): Progress {
  const fresh = emptyProgress();
  if (text === null) {
    return fresh;
  }
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    return fresh;
  }
  if (typeof raw !== "object" || raw === null) {
    return fresh;
  }
  const record = raw as Record<string, unknown>;
  const earned: Record<string, number> = {};
  if (typeof record.earned === "object" && record.earned !== null) {
    for (const [id, at] of Object.entries(record.earned)) {
      if (typeof at === "number" && Number.isFinite(at)) {
        earned[id] = at;
      }
    }
  }
  const days = Array.isArray(record.days)
    ? record.days.filter((day): day is string => typeof day === "string").slice(-DAYS_KEPT)
    : [];
  const lowestHealth: Record<string, number> = {};
  if (typeof record.lowestHealth === "object" && record.lowestHealth !== null) {
    for (const [game, score] of Object.entries(record.lowestHealth)) {
      if (typeof score === "number" && Number.isFinite(score)) {
        lowestHealth[game] = score;
      }
    }
  }
  return {
    earned,
    peakSpots: numberOr(record.peakSpots, 0),
    peakChecked: numberOr(record.peakChecked, 0),
    peakDuels: numberOr(record.peakDuels, 0),
    lowestHealth,
    seeded: record.seeded === true,
    days,
  };
}

/** The progress with what the snapshot adds to what is remembered (peaks, lowest score, days). */
export function remember(progress: Progress, snapshot: Snapshot): Progress {
  const days = progress.days.includes(snapshot.day)
    ? progress.days
    : [...progress.days, snapshot.day].slice(-DAYS_KEPT);
  return {
    ...progress,
    peakSpots: Math.max(progress.peakSpots, snapshot.spotsDecided),
    peakChecked: Math.max(progress.peakChecked, snapshot.checked),
    peakDuels: Math.max(progress.peakDuels, snapshot.duels),
    lowestHealth:
      snapshot.health === null
        ? progress.lowestHealth
        : {
            ...progress.lowestHealth,
            [snapshot.game]: Math.min(
              progress.lowestHealth[snapshot.game] ?? snapshot.health,
              snapshot.health,
            ),
          },
    seeded: true,
    days,
  };
}

/** The progress after the snapshot, and the achievements it earned just now. */
export function evaluate(
  progress: Progress,
  snapshot: Snapshot,
  now: number,
): { progress: Progress; fresh: string[] } {
  const seen = remember(progress, snapshot);
  const earned = { ...seen.earned };
  const fresh: string[] = [];
  for (const achievement of ACHIEVEMENTS) {
    if (achievement.id in earned || achievement.test === undefined) {
      continue;
    }
    if (achievement.test(snapshot, seen)) {
      earned[achievement.id] = now;
      fresh.push(achievement.id);
    }
  }
  return { progress: { ...seen, earned }, fresh };
}

/** What the window looked like at the last look at the user's decisions. */
export interface DecisionLook {
  /** The patch in use. */
  patch: string;
  /** Its choices, as text. */
  signature: string;
  /** The report on show; a new scan is a new report. */
  report: unknown;
  /** When this report was first seen, in milliseconds since 1970. */
  reportAt: number;
}

/** How long after a report appears choices that fill an empty patch are taken for loading in. */
export const LOADING_GRACE_MS = 1500;

/**
 * Whether the choices of a patch changed because the user decided something.
 * Any change of a patch that already holds choices counts, and so does the
 * very first decision in an empty patch. A patch that was switched to does
 * not, and neither do choices that fill an empty patch with a new scan or
 * right after a report appeared: those are taken for loading in.
 */
export function decisionMade(
  before: DecisionLook | null,
  now: { patch: string; signature: string; report: unknown },
  at: number,
): boolean {
  if (before === null || before.patch !== now.patch || before.signature === now.signature) {
    return false;
  }
  if (before.signature !== "{}") {
    return true;
  }
  return before.report === now.report && at - before.reportAt >= LOADING_GRACE_MS;
}

/** How many achievements the first look may still announce one by one. */
const FIRST_LOOK_TOASTS = 2;

/**
 * Whether what a look earned is shown as toasts. The very first look of a
 * window takes in what the setup already satisfies, without a stack of
 * toasts when it is more than a few.
 */
export function showsToasts(wasSeeded: boolean, fresh: readonly string[]): boolean {
  return wasSeeded || fresh.length <= FIRST_LOOK_TOASTS;
}

/** The progress with `id` earned at `now`, if it is an achievement not earned yet. */
export function earnedBy(
  progress: Progress,
  id: string,
  now: number,
): { progress: Progress; fresh: boolean } {
  if (!isAchievement(id) || id in progress.earned) {
    return { progress, fresh: false };
  }
  return { progress: { ...progress, earned: { ...progress.earned, [id]: now } }, fresh: true };
}

const KEY = "mod-mallet.achievements";

function readStored(): Progress {
  try {
    return parseProgress(localStorage.getItem(KEY));
  } catch {
    return emptyProgress();
  }
}

let current: Progress = readStored();
let snapshot: Progress = current;
const listeners = new Set<() => void>();
const toasts = new Set<(id: string) => void>();

/** The progress as it is now. */
export function getProgress(): Progress {
  return snapshot;
}

/** Keeps a new progress and tells everything that shows it. */
function keep(next: Progress): void {
  current = next;
  snapshot = next;
  try {
    localStorage.setItem(KEY, JSON.stringify(next));
  } catch {
    // Not being able to remember is not worth an error.
  }
  for (const listener of listeners) {
    listener();
  }
}

/** Takes in a new look at the window; the ids of what was earned just now go to the toasts. */
export function observe(next: Snapshot, now = Date.now()): string[] {
  const wasSeeded = current.seeded;
  const { progress, fresh } = evaluate(current, next, now);
  if (progress !== current && JSON.stringify(progress) !== JSON.stringify(current)) {
    keep(progress);
  }
  if (showsToasts(wasSeeded, fresh)) {
    announce(fresh);
  }
  return fresh;
}

/** Earns an achievement that something else decided on. */
export function earn(id: string, now = Date.now()): boolean {
  const { progress, fresh } = earnedBy(current, id, now);
  if (fresh) {
    keep(progress);
    announce([id]);
  }
  return fresh;
}

function announce(ids: string[]): void {
  for (const id of ids) {
    for (const toast of toasts) {
      toast(id);
    }
  }
}

/** Calls `show` with the id of every achievement earned from now on; returns how to stop. */
export function onEarned(show: (id: string) => void): () => void {
  toasts.add(show);
  return () => {
    toasts.delete(show);
  };
}

/** The progress, redrawn whenever it changes. */
export function useProgress(): Progress {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    getProgress,
    getProgress,
  );
}

/** For tests: forgets everything remembered. */
export function resetProgress(): void {
  keep(emptyProgress());
}
