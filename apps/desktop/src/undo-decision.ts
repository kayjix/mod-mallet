// Taking one decision back exactly (rule R8 of the map collisions book):
// what it changed among the patch's choices is put as it was, and nothing
// else. Pure, so that a script can test it without a window.

import type { ObjectRef } from "./generated/rendered-report";
import { matchKey, type PatchChoices } from "./patch.ts";
import { isRestoreKey, objectOfRestoreKey, restoreOf, withRestores } from "./restores.ts";
import { sameChoices } from "./take-suggestions.ts";

/**
 * The choices `current` with the decision that turned `before` into
 * `after` taken back: every key it changed goes back to its value in
 * `before` (or is dropped where `before` had none), provided it still has
 * the value the decision gave it. A key changed by something else since
 * (another decision, a hand) stays as it is, so undoing never undoes
 * more than the decision.
 */
export function undoDecision(
  current: PatchChoices,
  before: PatchChoices,
  after: PatchChoices,
): PatchChoices {
  const next = { ...current };
  const keys = new Set([...Object.keys(before), ...Object.keys(after)]);
  for (const key of keys) {
    const was = key in before ? before[key] : undefined;
    const made = key in after ? after[key] : undefined;
    const has = key in current ? current[key] : undefined;
    if (was === made || has !== made) {
      continue;
    }
    if (key in before) {
      next[key] = before[key] ?? null;
    } else {
      delete next[key];
    }
  }
  return next;
}

/** Whether `undoDecision` would change anything: the decision is still there to take back. */
export function canUndoDecision(
  current: PatchChoices,
  before: PatchChoices,
  after: PatchChoices,
): boolean {
  return !sameChoices(current, undoDecision(current, before, after));
}

/** An object of the game brought back, and whose version it can go back to. */
export interface VersionAgain {
  /** The choices with the earlier version no longer taken back: the mod's own version is used again. */
  choices: PatchChoices;
  /** The plugin whose version is used again, by file name ("Use that mod's version again"). */
  by: string;
}

/**
 * Takes the bringing back of one object of the game back: the version the
 * game used before comes again (the mod's). Null where the object is not
 * brought back. The object card offers this as "Use <mod>'s version again".
 */
export function useModVersionAgain(choices: PatchChoices, object: ObjectRef): VersionAgain | null {
  const found = restoreOf(choices, object);
  if (found === null) {
    return null;
  }
  return { choices: withRestores(choices, [{ object, restore: null }]), by: found.by };
}

/** The objects of the game brought back among `choices`, by {@link matchKey}, with whose change they undo. */
export function broughtBackBy(choices: PatchChoices): Map<string, string> {
  const found = new Map<string, string>();
  for (const key of Object.keys(choices)) {
    if (!isRestoreKey(key)) {
      continue;
    }
    const object = objectOfRestoreKey(key);
    const by = object === null ? null : restoreOf(choices, object)?.by;
    if (object !== null && by !== undefined && by !== null) {
      found.set(matchKey(object), by);
    }
  }
  return found;
}
