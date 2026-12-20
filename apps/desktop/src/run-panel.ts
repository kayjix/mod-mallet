import { useSyncExternalStore } from "react";
import type { Tile } from "./overview-tiles.ts";
import { isWorking, NO_RUN, type RunEvent, type RunLifecycle, reduceRun } from "./run-lifecycle.ts";

/**
 * The run and its panel, kept outside the pages: the panel opens over the
 * overview, the small sign in the window's bar reopens it from anywhere, and
 * a click on a tile or a step finds the run that works instead of starting
 * another (overview-and-tasks R2 and R3).
 */
export interface RunPanel extends RunLifecycle {
  /** The tile the run was started from; null for a run of Step by step. */
  tile: Tile | null;
}

let state: RunPanel = { ...NO_RUN, tile: null };
const listeners = new Set<() => void>();

const publish = (next: RunPanel) => {
  state = next;
  for (const listener of listeners) {
    listener();
  }
};

/** The panel's state as it is now. */
export const runPanel = {
  get: (): RunPanel => state,
  subscribe: (listener: () => void) => {
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  },
  /** Applies `event`; a run belongs to the tile its question was asked on, if any. */
  dispatch: (event: RunEvent) => {
    const next = reduceRun(state, event);
    publish({ ...next, tile: next.phase === "idle" && !next.open ? null : state.tile });
  },
  /**
   * Begins a run, from a tile's panel or from Step by step; a run that works
   * is never replaced, and a stale origin never carries over to the next run.
   */
  begin: (fromTile: boolean) => {
    const next = reduceRun(state, { type: "begin" });
    if (next !== state) {
      publish({ ...next, tile: fromTile ? state.tile : null });
    }
  },
  /** Opens the panel on a tile that is about to ask, before any run; an old result is dropped. */
  ask: (tile: Tile) =>
    publish(
      isWorking(state.phase) ? { ...state, tile, open: true } : { ...NO_RUN, tile, open: true },
    ),
};

/** Reads the panel from a component. */
export function useRunPanel(): RunPanel {
  return useSyncExternalStore(runPanel.subscribe, runPanel.get, runPanel.get);
}
