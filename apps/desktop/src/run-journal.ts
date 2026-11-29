// The journal of Step by step's automatic runs (ADR 0116): what one run
// decided and asked of the mod manager, kept in the patch book, so that
// one button takes it back. Pure, so that a script can test it.

import type { PatchBook, RunDecision, RunRequest, StepRun } from "./generated/patch-book";
import type { Action } from "./generated/rendered-report";

/** How many runs the book keeps; older ones fall out. */
export const KEPT_RUNS = 10;

/** The decisions that differ between two states of a patch, as a run keeps them. */
export function decisionsDiff(
  before: Record<string, string | null>,
  after: Record<string, string | null>,
): RunDecision[] {
  const keys = new Set([...Object.keys(before), ...Object.keys(after)]);
  const changed: RunDecision[] = [];
  for (const key of [...keys].sort()) {
    const had = key in before;
    const has = key in after;
    const was = had ? (before[key] ?? null) : null;
    const now = has ? (after[key] ?? null) : null;
    if (had !== has || was !== now) {
      changed.push({ key, had, before: was, after: now, removed: !has });
    }
  }
  return changed;
}

/** `book` with `run` kept as the latest, and only the last {@link KEPT_RUNS}. */
export function withRun(book: PatchBook, run: StepRun): PatchBook {
  const runs = [...(book.runs ?? []).filter((each) => each.id !== run.id), run];
  return { ...book, runs: runs.slice(-KEPT_RUNS) };
}

/** Whether the patch still holds a key as the run left it. */
function asRunLeft(decisions: Record<string, string | null>, change: RunDecision): boolean {
  if (change.removed === true) {
    return !(change.key in decisions);
  }
  return change.key in decisions && (decisions[change.key] ?? null) === (change.after ?? null);
}

/**
 * Takes a run's decisions back in `book`: each key the run changed gets the
 * value it had before, or goes where the patch did not hold it. A key the
 * user changed since the run is left as the user made it; it is counted in
 * `kept`. The run is marked undone.
 */
export function undoDecisions(book: PatchBook, run: StepRun): { book: PatchBook; kept: number } {
  let kept = 0;
  const patches = book.patches.map((patch) => {
    if (patch.id !== run.patch) {
      return patch;
    }
    const decisions = { ...patch.decisions };
    for (const change of run.decisions ?? []) {
      if (!asRunLeft(decisions, change)) {
        kept += 1;
        continue;
      }
      if (change.had) {
        decisions[change.key] = change.before ?? null;
      } else {
        delete decisions[change.key];
      }
    }
    return { ...patch, decisions };
  });
  const runs = (book.runs ?? []).map((each) =>
    each.id === run.id ? { ...each, undone: true } : each,
  );
  return { book: { ...book, patches, runs }, kept };
}

/** Whether the mod manager took a request. */
export function handedOn(request: RunRequest): boolean {
  return ["started", "installing", "applied", "deploying"].includes(request.status);
}

/**
 * The requests that take a run's requests back, the last first: those
 * that were carried out and have a way back. A request without one (a
 * sort, a deployment) is counted in `without`.
 */
export function undoRequests(run: StepRun): { actions: Action[]; without: number } {
  const actions: Action[] = [];
  let without = 0;
  for (const request of [...(run.requests ?? [])].reverse()) {
    if (!handedOn(request)) {
      continue;
    }
    if (request.undo == null) {
      without += 1;
    } else {
      actions.push(request.undo);
    }
  }
  return { actions, without };
}
