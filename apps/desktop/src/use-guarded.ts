// A UI action with a busy flag and a failure the window shows.

import { useCallback, useMemo, useRef, useState } from "react";
import { IDLE, type RunState, runAction } from "./action-run";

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
  const [state, setState] = useState<RunState>(IDLE);
  const running = useRef(0);
  const run = useCallback(
    <T>(work: () => Promise<T>) =>
      runAction(
        {
          begin: () => {
            running.current += 1;
            setState({ busy: true, error: null });
          },
          fail: (reason) => setState({ busy: true, error: reason }),
          end: () => {
            running.current -= 1;
            setState((last) => ({ busy: running.current > 0, error: last.error }));
          },
        },
        work,
      ),
    [],
  );
  const clear = useCallback(() => setState((last) => ({ ...last, error: null })), []);
  return useMemo(() => ({ ...state, run, clear }), [state, run, clear]);
}
