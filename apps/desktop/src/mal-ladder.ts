// Mal's ladder for a place (concept 6 and 7): the repairs a place offers,
// from the gentlest to the harder, and the way Mal goes up it when the user
// says "Another way". Pure, so that a test can run it.

import type { WorldCheck, WorldChoice } from "./generated/world-check";

/** One rung: a single step of the choice a check offers. */
export interface Rung {
  /** What the rejected combinations are remembered by. */
  id: string;
  /** What is wrong, which Mal's sentence says. */
  finding: "buried" | "displaced";
  /** The step made on this rung. */
  step: WorldChoice["steps"][number];
}

/** The id of a rung of a step, lower case, the same on every machine. */
export function rungId(step: WorldChoice["steps"][number]): string {
  return step.type === "dissolve"
    ? "dissolve"
    : `graft:${step.navmesh.toLowerCase()}:${step.loser.toLowerCase()}`;
}

/**
 * The rungs of a place, gentlest first: dissolving what lies buried, then
 * each graft of an earlier mod's paths (one rung per mod's version, so that
 * "again" can try another mod's version).
 */
export function rungsOf(check: WorldCheck | null): Rung[] {
  const steps = check?.choice?.steps ?? [];
  const rungs: Rung[] = steps.map((step) => ({
    id: rungId(step),
    finding: step.type === "dissolve" ? "buried" : "displaced",
    step,
  }));
  return rungs.sort((a, b) => (a.finding === b.finding ? 0 : a.finding === "buried" ? -1 : 1));
}

/**
 * The rung to propose now: the first one that was not turned down; null
 * where none is left ("Mal has no more ideas").
 */
export function nextRung(rungs: readonly Rung[], rejected: readonly string[]): Rung | null {
  return rungs.find((rung) => !rejected.includes(rung.id)) ?? null;
}

/** The choice that makes only the step of `rung`, for the place of `check`. */
export function choiceOfRung(check: WorldCheck, rung: Rung): WorldChoice {
  return { location: check.location, fingerprint: check.fingerprint, steps: [rung.step] };
}

/**
 * Whether Mal has another way to offer once `current` is set aside: only
 * then is "Another way" shown at all.
 */
export function hasAnotherRung(
  rungs: readonly Rung[],
  rejected: readonly string[],
  current: Rung | null,
): boolean {
  return current !== null && nextRung(rungs, [...rejected, current.id]) !== null;
}
