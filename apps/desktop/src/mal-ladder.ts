// Mal's ladder for a place (concept 6 and 7): the repairs a place offers,
// from the gentlest to the harder, and the way Mal goes up it when the user
// says "Another way". Pure, so that a test can run it.

import type { WorldCheck, WorldChoice } from "./generated/world-check";

/** One rung: a single step of the choice a check offers. */
export interface Rung {
  /** What the rejected combinations are remembered by. */
  id: string;
  /** What is wrong, which Mal's sentence says. */
  finding: "buried" | "slits" | "displaced";
  /** The step made on this rung. */
  step: WorldChoice["steps"][number];
}

const ORDER: Record<Rung["finding"], number> = { buried: 0, slits: 1, displaced: 2 };

function findingOf(step: WorldChoice["steps"][number]): Rung["finding"] {
  switch (step.type) {
    case "dissolve":
      return "buried";
    case "slits":
      return "slits";
    default:
      return "displaced";
  }
}

/** The id of a rung of a step, lower case, the same on every machine. */
export function rungId(step: WorldChoice["steps"][number]): string {
  switch (step.type) {
    case "dissolve":
      return "dissolve";
    case "slits":
      return "slits";
    default:
      return `graft:${step.navmesh.toLowerCase()}:${step.loser.toLowerCase()}`;
  }
}

/**
 * The rungs of a place, gentlest first: dissolving what lies buried, closing
 * the slits over roads, then each graft of an earlier mod's paths (one rung per mod's version, so that
 * "again" can try another mod's version).
 */
export function rungsOf(check: WorldCheck | null): Rung[] {
  const steps = check?.choice?.steps ?? [];
  const rungs: Rung[] = steps.map((step) => ({
    id: rungId(step),
    finding: findingOf(step),
    step,
  }));
  return rungs.sort((a, b) => ORDER[a.finding] - ORDER[b.finding]);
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
