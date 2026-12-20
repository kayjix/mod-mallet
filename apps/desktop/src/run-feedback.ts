// What a run says about what it does now: the phase of the step that works,
// with a count where there is one, and how long it has been going. Pure, so
// that the words and the thresholds can be tested (overview-and-tasks R1).

import type { PatchProgress } from "./generated/patch-progress";

/** What a run can be busy with, finer than its steps. */
export type PhaseKey =
  | "ready"
  | "answers"
  | "cleanup"
  | "settling"
  | "files"
  | "places"
  | "rules"
  | "paths"
  | "patch-moves"
  | "patch-paths"
  | "patch-read-back"
  | "patch-archive"
  | "patch-asking"
  | "patch-installing"
  | "patch-scan"
  | "patch-switch-on"
  | "patch-load-last"
  | "check";

/** The phase a run is in, and how far where that is counted. */
export interface RunPhaseInfo {
  key: PhaseKey;
  done: number;
  /** 0 where the phase is not counted. */
  of: number;
  /** When the phase began, in ms. */
  since: number;
}

/** The elapsed time shows only after this long, so that quick steps stay quiet. */
export const ELAPSED_AFTER_MS = 10_000;

/** A phase as the run keeps it. */
export function phaseOf(key: PhaseKey, now: number, done = 0, of = 0): RunPhaseInfo {
  return { key, done, of, since: now };
}

/** The phase the engine reports while it writes and installs the patch. */
export function phaseOfPatch(progress: PatchProgress): PhaseKey {
  switch (progress.phase) {
    case "moves":
      return "patch-moves";
    case "paths":
      return "patch-paths";
    case "read-back":
      return "patch-read-back";
    case "archive":
      return "patch-archive";
    case "asking":
      return "patch-asking";
    case "installing":
      return "patch-installing";
  }
}

/** The same phase one count further, keeping when it began; another phase begins anew. */
export function advance(
  current: RunPhaseInfo | null,
  key: PhaseKey,
  now: number,
  done = 0,
  of = 0,
): RunPhaseInfo {
  return current?.key === key ? { ...current, done, of } : phaseOf(key, now, done, of);
}

/** How far the phase is, 0 to 1, or null where it is not counted. */
export function fractionOf(phase: Pick<RunPhaseInfo, "done" | "of">): number | null {
  return phase.of > 0 ? Math.min(1, Math.max(0, phase.done / phase.of)) : null;
}

/** The words of a phase: its label, and "n of m" where it is counted. */
export interface PhaseWords {
  label: Record<PhaseKey, string>;
  count: (done: number, of: number) => string;
  /** "12 s" or "1 min 05 s". */
  seconds: (seconds: number) => string;
  minutes: (minutes: number, seconds: number) => string;
}

/** "Checking paths: 23 of 74", or just the label where nothing is counted. */
export function phaseLine(phase: RunPhaseInfo, words: PhaseWords): string {
  const label = words.label[phase.key];
  return phase.of > 0
    ? `${label}: ${words.count(Math.min(phase.done, phase.of), phase.of)}`
    : label;
}

/** How long a phase has gone, or null before it has gone long enough to say. */
export function elapsedLabel(sinceMs: number, nowMs: number, words: PhaseWords): string | null {
  const elapsed = nowMs - sinceMs;
  if (elapsed < ELAPSED_AFTER_MS) {
    return null;
  }
  const total = Math.floor(elapsed / 1000);
  return total < 60 ? words.seconds(total) : words.minutes(Math.floor(total / 60), total % 60);
}
