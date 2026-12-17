// The journal of Step by step's automatic runs (ADR 0116): what one run
// decided and asked of the mod manager, kept in the patch book, so that
// one button takes it back. Pure, so that a script can test it.

import type {
  PairRule,
  PatchBook,
  RunDecision,
  RunRequest,
  RunRule,
  RunUnticked,
  StepRun,
} from "./generated/patch-book";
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

/** What a run did to each patch's list of unticked decisions, between two states of the book. */
export function untickedDiff(before: PatchBook, after: PatchBook): RunUnticked[] {
  const was = new Map(before.patches.map((patch) => [patch.id, patch.unticked ?? []]));
  const changed: RunUnticked[] = [];
  for (const patch of after.patches) {
    const now = patch.unticked ?? [];
    const had = was.get(patch.id) ?? [];
    const added = now.filter((key) => !had.includes(key));
    const removed = had.filter((key) => !now.includes(key));
    if (added.length > 0 || removed.length > 0) {
      changed.push({ patch: patch.id, added, removed });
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
  const unticked = new Map((run.unticked ?? []).map((change) => [change.patch, change]));
  const patches = book.patches.map((patch) => {
    const ticks = unticked.get(patch.id);
    if (ticks !== undefined) {
      // What the run unticked is ticked again, what it ticked is unticked again.
      const back = (patch.unticked ?? []).filter((key) => !(ticks.added ?? []).includes(key));
      for (const key of ticks.removed ?? []) {
        if (!back.includes(key)) {
          back.push(key);
        }
      }
      patch = { ...patch, unticked: back };
    }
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

/** The journal entries for `rules` written into `book`: each rule's identity and what it replaced. */
export function ruleChanges(before: PatchBook, rules: readonly PairRule[]): RunRule[] {
  const had = new Map((before.pairRules ?? []).map((rule) => [rule.id, rule]));
  return rules.map((rule) => {
    const was = had.get(rule.id);
    const change: RunRule = { id: rule.id, after: rule };
    if (was !== undefined) {
      change.before = was;
    }
    return change;
  });
}

/** Whether two rules answer the same way. */
function sameRule(a: PairRule, b: PairRule | null | undefined): boolean {
  return b != null && a.id === b.id && (a.prefer ?? null) === (b.prefer ?? null);
}

/**
 * Takes a run's pair rules back: a rule goes, or the rule it replaced
 * comes back. A rule the user changed since the run is left; it is counted
 * in `kept`.
 */
export function undoRules(book: PatchBook, run: StepRun): { book: PatchBook; kept: number } {
  let rules = [...(book.pairRules ?? [])];
  let kept = 0;
  for (const change of [...(run.rules ?? [])].reverse()) {
    const at = rules.findIndex((rule) => rule.id === change.id);
    const now = at < 0 ? undefined : rules[at];
    if (now === undefined || !sameRule(now, change.after)) {
      if (now !== undefined) {
        kept += 1;
      }
      continue;
    }
    rules = rules.filter((rule) => rule.id !== change.id);
    if (change.before != null) {
      rules.push(change.before);
    }
  }
  const { pairRules: _old, ...rest } = book;
  return { book: rules.length === 0 ? rest : { ...rest, pairRules: rules }, kept };
}
