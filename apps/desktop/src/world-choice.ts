// What the user chose for whole places in "Mallet your world": one choice
// per place, `pathworld:<place key>`, whose value is the JSON of the
// engine's `WorldChoice` (with the fingerprint of the place and the steps),
// carried into the patch's plugin of paths. Pure, so that a test can run it.

import type { WorldCheck, WorldChoice } from "./generated/world-check";
import type { PathLocation, WorldPlace } from "./generated/world-module";
import { type MalMemory, withAcceptance } from "./mal-paths.ts";

/** Choices by key; `null` is a choice made and taken back. */
type PatchChoices = Record<string, string | null>;

/** The start of the key of a place's choice, as the engine's `PATHWORLD_PREFIX`. */
export const PATHWORLD = "pathworld:";

/** The key of a place, as the engine's `place_key`: lower case, never a form id. */
export function placeKeyOf(location: PathLocation): string {
  return location.type === "exterior"
    ? `${location.world.toLowerCase()}|${location.x},${location.y}`
    : `cell:${location.cell.toLowerCase()}`;
}

/** The key of a place's choice in the patch. */
export function pathWorldKey(location: PathLocation): string {
  return `${PATHWORLD}${placeKeyOf(location)}`;
}

/** The choice a value holds; null where it holds none. */
export function readWorldChoice(value: string | null | undefined): WorldChoice | null {
  if (typeof value !== "string") {
    return null;
  }
  try {
    const parsed = JSON.parse(value) as WorldChoice;
    return typeof parsed.fingerprint === "string" && Array.isArray(parsed.steps) ? parsed : null;
  } catch {
    return null;
  }
}

/** The choices the patch keeps, in a fixed order, for its plugin of paths. */
export function pathWorldsOf(choices: PatchChoices): WorldChoice[] {
  const found: [string, WorldChoice][] = [];
  for (const [key, value] of Object.entries(choices)) {
    if (!key.startsWith(PATHWORLD)) {
      continue;
    }
    const choice = readWorldChoice(value);
    if (choice !== null) {
      found.push([key, choice]);
    }
  }
  return found.sort(([a], [b]) => a.localeCompare(b)).map(([, choice]) => choice);
}

/** The choice kept for a place, if any. */
export function keptWorldChoice(choices: PatchChoices, location: PathLocation): WorldChoice | null {
  return readWorldChoice(choices[pathWorldKey(location)]);
}

/** The choices with the choice of a place kept (`keep` a choice) or taken back (null). */
export function withWorldChoice(
  choices: PatchChoices,
  location: PathLocation,
  keep: WorldChoice | null,
): PatchChoices {
  const next = { ...choices };
  const key = pathWorldKey(location);
  if (keep === null) {
    delete next[key];
  } else {
    next[key] = JSON.stringify(keep);
  }
  return next;
}

/** The place a choice is kept for, in words for the patch's list: `Tamriel 42,-23` or the cell. */
export function placeNameOf(location: PathLocation): string {
  return location.type === "exterior"
    ? `${location.world} ${location.x},${location.y}`
    : location.cell;
}

/**
 * The choice that makes only `steps` of what a check offers, with the
 * fingerprint of the check; null where none of them is offered.
 */
export function choiceWith(check: WorldCheck, steps: WorldChoice["steps"]): WorldChoice | null {
  return steps.length === 0
    ? null
    : { location: check.location, fingerprint: check.fingerprint, steps };
}

/** A place of the results with what the run kept of it (null where nothing could be read). */
export interface AcceptedCheck {
  place: WorldPlace;
  check: WorldCheck | null;
}

/** Whether a choice lays paths anew over the ground its cut leaves bare. */
export function laysAnew(choice: WorldChoice | null): boolean {
  return choice?.steps.some((step) => step.type === "relay") ?? false;
}

/**
 * What "Accept all the good ones" takes of a check: its choice, with paths
 * laid anew only where that is rated good. A region rated okay is for the
 * user to look at, place by place, so only the rest of the choice is taken;
 * null where nothing is left.
 */
export function goodChoiceOf(check: WorldCheck | null): WorldChoice | null {
  const choice = check?.choice ?? null;
  if (choice === null || check?.relay?.tier === "good") {
    return choice;
  }
  const steps = choice.steps.filter((step) => step.type !== "relay");
  return steps.length === 0 ? null : { ...choice, steps };
}

/**
 * "Accept all the good ones": the choice of every place that has one goes
 * into the patch ([`goodChoiceOf`]), and Mal remembers each as accepted. A
 * place whose check could not be read, or that offers no choice, is left as
 * it is.
 */
export function acceptAll(
  choices: PatchChoices,
  memory: MalMemory,
  checks: AcceptedCheck[],
): { choices: PatchChoices; memory: MalMemory } {
  let nextChoices = choices;
  let nextMemory = memory;
  for (const { place, check } of checks) {
    const choice = goodChoiceOf(check);
    if (check !== null && choice !== null) {
      nextChoices = withWorldChoice(nextChoices, place.location, choice);
      nextMemory = withAcceptance(nextMemory, place.key, check.fingerprint);
    }
  }
  return { choices: nextChoices, memory: nextMemory };
}
