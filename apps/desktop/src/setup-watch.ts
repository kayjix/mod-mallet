// Watching the setup between two reports (ADR 0120): what the window does
// when the engine says the setup changed and settled, and the setting
// that chooses it. The engine decides what changed and how much to read
// again; this decides whether to do it, and how.

import { useSyncExternalStore } from "react";
import type { RecheckPart, WatchPoll } from "./generated/watch-poll";

/** What the window does when the setup changed. */
export type RecheckMode = "auto" | "ask" | "off";

export const RECHECK_MODES: RecheckMode[] = ["auto", "ask", "off"];

const RECHECK_KEY = "mod-mallet.recheck";
/** The key of the on/off switch this setting replaced. */
const LIVE_KEY = "mod-mallet.live";

/**
 * What was chosen last, or, for someone who had switched scanning by
 * itself off before this setting existed, asking.
 */
export function initialRecheck(): RecheckMode {
  try {
    const kept = localStorage.getItem(RECHECK_KEY);
    if (kept === "auto" || kept === "ask" || kept === "off") {
      return kept;
    }
    return localStorage.getItem(LIVE_KEY) === "off" ? "ask" : "auto";
  } catch {
    return "auto";
  }
}

export function rememberRecheck(mode: RecheckMode): void {
  try {
    localStorage.setItem(RECHECK_KEY, mode);
  } catch {
    // Not being able to remember the choice is not worth an error.
  }
}

/** What to do about one look of the watcher. */
export type WatchStep =
  | { kind: "nothing" }
  /** Tell the person that the setup changed. */
  | { kind: "nudge" }
  | { kind: "scan" }
  | { kind: "recheck"; parts: RecheckPart[] };

/**
 * What to do when the engine says `poll`, with the setting `mode`:
 * nothing while changes go on or when the setting is off; a nudge when it
 * asks; else the whole scan or the parts the engine named.
 */
export function stepFor(poll: WatchPoll, mode: RecheckMode): WatchStep {
  if (poll.type !== "due" || mode === "off") {
    return { kind: "nothing" };
  }
  if (poll.plan.type === "nothing") {
    return { kind: "nothing" };
  }
  if (mode === "ask") {
    return { kind: "nudge" };
  }
  if (poll.plan.type === "full") {
    return { kind: "scan" };
  }
  return { kind: "recheck", parts: poll.plan.parts };
}

// Whether the setup changed and the person has not yet been asked to
// check. Kept outside the components so that the app and Mal agree.
let pending = false;
const listeners = new Set<() => void>();

export function setChangePending(next: boolean): void {
  if (pending === next) {
    return;
  }
  pending = next;
  for (const listener of listeners) {
    listener();
  }
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Whether the setup changed since the report and the person decides when to check. */
export function useChangePending(): boolean {
  return useSyncExternalStore(
    subscribe,
    () => pending,
    () => pending,
  );
}

/** Which findings are new or gone between two reports, by identity. */
export interface FindingChanges {
  added: ReadonlySet<string>;
  gone: ReadonlySet<string>;
}

/** The identities in `after` that were not in `before`, and the other way round. */
export function findingChanges(
  before: readonly string[],
  after: readonly string[],
): FindingChanges {
  const was = new Set(before);
  const is = new Set(after);
  return {
    added: new Set(after.filter((id) => !was.has(id))),
    gone: new Set(before.filter((id) => !is.has(id))),
  };
}

// The findings the last re-check brought, to be marked for a moment.
let fresh: ReadonlySet<string> = new Set();
const freshListeners = new Set<() => void>();

/** Sets which findings are marked as new. */
export function setFreshFindings(ids: ReadonlySet<string>): void {
  fresh = ids;
  for (const listener of freshListeners) {
    listener();
  }
}

/** The identities of the findings a re-check brought, for the few seconds they are marked. */
export function useFreshFindings(): ReadonlySet<string> {
  const subscribeFresh = (listener: () => void) => {
    freshListeners.add(listener);
    return () => freshListeners.delete(listener);
  };
  return useSyncExternalStore(
    subscribeFresh,
    () => fresh,
    () => fresh,
  );
}
