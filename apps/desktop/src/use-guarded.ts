// A UI action with a busy flag and a failure the window shows.

import { useCallback, useMemo, useReducer } from "react";
import { NO_RUNS, type RunState, reduceRun, runAction, stateOf } from "./action-run";

/** An action's state and how to run it. */
export interface Guarded extends RunState {
  /**
   * Runs `work`. Resolves to `{ ok: true, value }`, or `{ ok: false }` once
   * the failure is recorded in `error`; it never rejects.
   */
  run: <T>(work: () => Promise<T>) => Promise<{ ok: true; value: T } | { ok: false }>;
  /** Forgets the last failure. */
  clear: () => void;
}

/** One guarded action of a component: busy while it runs, its failure kept. */
export function useGuarded(): Guarded {
  const [count, dispatch] = useReducer(reduceRun, NO_RUNS);
  const run = useCallback(
    <T>(work: () => Promise<T>) =>
      runAction(
        {
          begin: () => dispatch({ type: "begin" }),
          fail: (reason) => dispatch({ type: "fail", reason }),
          end: () => dispatch({ type: "end" }),
        },
        work,
      ),
    [],
  );
  const clear = useCallback(() => dispatch({ type: "clear" }), []);
  const { busy, error } = stateOf(count);
  return useMemo(() => ({ busy, error, run, clear }), [busy, error, run, clear]);
}
