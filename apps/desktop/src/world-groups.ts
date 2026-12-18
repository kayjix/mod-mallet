// How the module "Mallet your world" lines up what a run found (concept 2
// and 7): the four groups, which places the "accept all good ones" button
// takes, how far a run is and what it is expected to take. Pure, so that a
// test can run it.

import type { WorldEstimate, WorldPlace, WorldProgress } from "./generated/world-module";
import { isSilent, type MalMemory } from "./mal-paths.ts";
import { keptWorldChoice } from "./world-choice.ts";

/** What became of a place. */
export type WorldGroup = WorldPlace["group"];

/** The groups in the order the module shows them. */
export const WORLD_GROUPS: readonly WorldGroup[] = [
  "repairable",
  "intentional",
  "not-judged",
  "unrepairable",
];

/** The places by group, each group in the order the run gave them. */
export function groupPlaces(places: readonly WorldPlace[]): Record<WorldGroup, WorldPlace[]> {
  const groups: Record<WorldGroup, WorldPlace[]> = {
    repairable: [],
    intentional: [],
    "not-judged": [],
    unrepairable: [],
  };
  for (const place of places) {
    groups[place.group].push(place);
  }
  return groups;
}

/** The group the module opens at: the first with places, repairable first. */
export function firstGroup(groups: Record<WorldGroup, WorldPlace[]>): WorldGroup {
  return WORLD_GROUPS.find((group) => groups[group].length > 0) ?? "repairable";
}

type PatchChoices = Record<string, string | null>;

/**
 * The places "Accept all good ones" takes: repairable, not yet kept by the
 * patch, not a place the user told Mal to stay away from, and whose
 * fingerprint the run saw (a place that reads otherwise now is looked at
 * first).
 */
export function goodOnes(
  places: readonly WorldPlace[],
  choices: PatchChoices,
  memory: MalMemory,
): WorldPlace[] {
  return places.filter(
    (place) =>
      place.group === "repairable" &&
      place.fingerprint !== "" &&
      keptWorldChoice(choices, place.location) === null &&
      !isSilent(memory, place.key),
  );
}

/** Whether a run is going on, paused included. */
export function isRunning(progress: WorldProgress): boolean {
  return (
    progress.phase === "reading" || progress.phase === "looking" || progress.phase === "checking"
  );
}

/** How far a run is, from 0 to 1; 0 while its size is not known. */
export function fractionOf(progress: WorldProgress): number {
  if (progress.total <= 0) {
    return 0;
  }
  return Math.min(1, Math.max(0, progress.done / progress.total));
}

/** The expected time in words that need no unit table: seconds, or minutes rounded up. */
export function secondsAsWords(
  seconds: number,
  words: { seconds: (n: number) => string; minutes: (n: number) => string },
): string {
  if (seconds < 90) {
    return words.seconds(Math.max(5, Math.round(seconds / 5) * 5));
  }
  return words.minutes(Math.ceil(seconds / 60));
}

/** Whether a run is worth a question before it starts: the whole world takes long. */
export function needsQuestion(estimate: WorldEstimate | null, whole: boolean): boolean {
  return whole || (estimate !== null && estimate.seconds > 15 * 60);
}
