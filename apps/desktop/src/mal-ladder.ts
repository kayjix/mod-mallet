// Mal's ladder for a place (concept 6 and 7): the repairs a place offers,
// from the gentlest to the harder, and the way Mal goes up it when the user
// says "Another way". Pure, so that a test can run it.

import type { WorldCheck, WorldChoice } from "./generated/world-check";

/** One rung: a single step of the choice a check offers. */
export interface Rung {
  /** What the rejected combinations are remembered by. */
  id: string;
  /** What is wrong, which Mal's sentence says. */
  finding: "buried" | "slits" | "displaced" | "relay";
  /** The step made on this rung. */
  step: WorldChoice["steps"][number];
  /** Steps made together with it: the cut that the paths laid anew go with. */
  extra?: WorldChoice["steps"];
  /**
   * On the rung of what lies buried: the cells beside the place whose
   * buried paths are cut out with it, each by its own choice. The view of a
   * place shows them too.
   */
  around?: readonly WorldCheck[];
  /** Whether the place itself has nothing for this rung: only the cells beside it do. */
  elsewhere?: boolean;
}

// The order of the rungs: paths laid anew (relay) first, as that is what the thorough style asks for, then buried, slits and grafts (displaced).
const ORDER: Record<Rung["finding"], number> = { relay: -1, buried: 0, slits: 1, displaced: 2 };

function findingOf(step: WorldChoice["steps"][number]): Rung["finding"] {
  switch (step.type) {
    case "dissolve":
      return "buried";
    case "slits":
      return "slits";
    case "relay":
      return "relay";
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
    case "relay":
      return "relay";
    default:
      return `graft:${step.navmesh.toLowerCase()}:${step.loser.toLowerCase()}`;
  }
}

/**
 * The rungs of a place in the order of `ORDER`: paths laid anew (relay)
 * first, then dissolving what lies buried, closing the slits over roads,
 * and each graft of an earlier mod's paths (one rung per mod's version, so
 * that "again" can try another mod's version).
 */
export function rungsOf(check: WorldCheck | null): Rung[] {
  const steps = check?.choice?.steps ?? [];
  const cut = steps.filter((step) => step.type === "dissolve");
  const rungs: Rung[] = steps.map((step) => ({
    id: rungId(step),
    finding: findingOf(step),
    step,
    ...(step.type === "relay" && cut.length > 0 ? { extra: cut } : {}),
  }));
  return rungs.sort((a, b) => ORDER[a.finding] - ORDER[b.finding]);
}

/**
 * The rungs with what lies buried in the cells beside the place taken in:
 * the rung of buried paths cuts there too, and where the place itself has
 * nothing buried, a rung of its own stands where `ORDER` puts it: after the
 * paths laid anew, before the slits and grafts.
 */
export function rungsWithAround(rungs: readonly Rung[], around: readonly WorldCheck[]): Rung[] {
  const beside = around.filter((check) =>
    (check.choice?.steps ?? []).some((step) => step.type === "dissolve"),
  );
  if (beside.length === 0) {
    return [...rungs];
  }
  if (rungs.some((rung) => rung.finding === "buried")) {
    return rungs.map((rung) => (rung.finding === "buried" ? { ...rung, around: beside } : rung));
  }
  const own: Rung = {
    id: rungId({ type: "dissolve" }),
    finding: "buried",
    step: { type: "dissolve" },
    around: beside,
    elsewhere: true,
  };
  const at = rungs.findIndex((rung) => ORDER[rung.finding] > ORDER.buried);
  return at < 0 ? [...rungs, own] : [...rungs.slice(0, at), own, ...rungs.slice(at)];
}

/** How many paths the rung of what lies buried cuts out: at the place and in the cells beside it. */
export function buriedCut(check: WorldCheck, rung: Rung | null): number {
  const count = (each: WorldCheck) => each.buried.reduce((sum, mesh) => sum + mesh.dissolved, 0);
  return (
    (rung?.elsewhere === true ? 0 : count(check)) +
    (rung?.around ?? []).reduce((sum, beside) => sum + count(beside), 0)
  );
}

/**
 * The rung to propose now: the first one that was not turned down; null
 * where none is left ("Mal has no more ideas").
 */
export function nextRung(rungs: readonly Rung[], rejected: readonly string[]): Rung | null {
  return rungs.find((rung) => !rejected.includes(rung.id)) ?? null;
}

/** The steps a rung makes: its own, with the cut the paths laid anew go with. */
export function stepsOfRung(rung: Rung): WorldChoice["steps"] {
  return [...(rung.extra ?? []), rung.step];
}

/** The choice that makes only the step of `rung`, for the place of `check`. */
export function choiceOfRung(check: WorldCheck, rung: Rung): WorldChoice {
  return { location: check.location, fingerprint: check.fingerprint, steps: stepsOfRung(rung) };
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
