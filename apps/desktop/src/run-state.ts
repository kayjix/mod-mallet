import { useSyncExternalStore } from "react";

/**
 * What the automatic run shows, kept outside the page: the user may leave
 * Step by step while the run goes on and come back to its steps, its report
 * and what it left, so the state must outlive the component that started it.
 */
export interface RunState<P> {
  progress: P | null;
  running: boolean;
  undone: string | null;
}

/** A small store of the run's state, read by the page and written by the run. */
export function createRunStore<P>() {
  let state: RunState<P> = { progress: null, running: false, undone: null };
  const listeners = new Set<() => void>();
  const set = (next: Partial<RunState<P>>) => {
    state = { ...state, ...next };
    for (const listener of listeners) {
      listener();
    }
  };
  return {
    get: () => state,
    subscribe: (listener: () => void) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    setProgress: (progress: P | null) => set({ progress }),
    setRunning: (running: boolean) => set({ running }),
    setUndone: (undone: string | null) => set({ undone }),
  };
}

/** Reads a run store from a component. */
export function useRunStore<P>(store: ReturnType<typeof createRunStore<P>>): RunState<P> {
  return useSyncExternalStore(store.subscribe, store.get);
}

/**
 * Whether a click may start a run: not while one goes on. Closing the
 * window of a run does not stop it, so the next click on the same button
 * finds it still working and shows it instead of starting a second one that
 * would build the same patch again beside it.
 */
export function mayStartRun(state: Pick<RunState<unknown>, "running">): boolean {
  return !state.running;
}
