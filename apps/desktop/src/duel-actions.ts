// Which actions of a duel a side winning sends, without the files a choice decided.

import type { Action, ModDuel } from "./generated/rendered-report";
import type { PatchChoices } from "./patch";

/**
 * The actions that make `side` win, as the mod manager is to get them:
 * file overrides without the files a choice in Assets decided, which are
 * counted in `kept`. `index` is the resolution's place in the duel. Where
 * `chosen` is null (the choices could not be read) no file override is
 * sent, and each one held back is counted in `unknown`.
 */
export function sideActions(
  duel: ModDuel,
  side: 0 | 1,
  chosen: ReadonlySet<string> | null = new Set(),
): { actions: { action: Action; index: number }[]; kept: number; unknown: number } {
  const actions: { action: Action; index: number }[] = [];
  let kept = 0;
  let unknown = 0;
  for (const [index, resolution] of duel.resolutions.entries()) {
    if (resolution.side !== side) {
      continue;
    }
    const { action } = resolution;
    if (action.type === "file-overrides" && chosen === null) {
      unknown += 1;
      continue;
    }
    if (action.type !== "file-overrides" || chosen === null || chosen.size === 0) {
      actions.push({ action, index });
      continue;
    }
    const files = action.files.filter((file) => !chosen.has(file.toLowerCase()));
    kept += action.files.length - files.length;
    if (files.length > 0) {
      actions.push({ action: { ...action, files }, index });
    }
  }
  return { actions, kept, unknown };
}

/** What of a carried out duel decides what is recorded. */
export interface PickResult {
  /** How many objects the pick hid. */
  hidden: number;
  /** The patch's choices after it. */
  choices: PatchChoices;
  /** How many actions failed or were held back. */
  failed: number;
}

/**
 * Carries out picking a side with `run` and records what became of it:
 * the choices where objects were hidden, and the side as decided only
 * where nothing failed, so that a duel not carried out can be picked
 * again. Where `run` rejects, nothing is recorded.
 */
export async function settlePick<R extends PickResult>(
  run: () => Promise<R>,
  record: {
    setChoices: (choices: PatchChoices) => void;
    decide: () => void;
    onDecided?: () => void;
  },
): Promise<R> {
  const result = await run();
  if (result.hidden > 0) {
    record.setChoices(result.choices);
  }
  record.onDecided?.();
  if (result.failed === 0) {
    record.decide();
  }
  return result;
}
