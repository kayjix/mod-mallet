// Where a run stands and what the window does with it, as pure functions so
// that the rules of the feature books (overview-and-tasks R1 to R3) can be
// tested without a window.
//
// A run (the automatic run of Step by step, or "Fix it now" on a tile of the
// overview) outlives the panel that shows it. Closing the panel never
// touches the run; only an explicit stop does, and a run that is stopping
// ends after the step it is in, because the engine cannot be interrupted
// halfway through writing a patch.

/** Where a run stands. */
export type RunPhase = "idle" | "running" | "stopping" | "finished" | "stopped";

/** The run and its panel. */
export interface RunLifecycle {
  phase: RunPhase;
  /** Whether the panel of the run is on screen. */
  open: boolean;
  /** Whether anything was already handed to the mod manager, so that stopping asks first. */
  wrote: boolean;
  /** Whether the panel was opened again on a run that was already going, which then says so. */
  reopened: boolean;
}

/** Something that happens to a run or its panel. */
export type RunEvent =
  | { type: "begin" }
  | { type: "wrote" }
  | { type: "close" }
  | { type: "open" }
  | { type: "stop" }
  | { type: "end"; stopped?: boolean }
  | { type: "forget" };

/** A run that has not begun, with no panel. */
export const NO_RUN: RunLifecycle = { phase: "idle", open: false, wrote: false, reopened: false };

/** Whether a run is going (it may be stopping), not over. */
export const isWorking = (phase: RunPhase): boolean => phase === "running" || phase === "stopping";

/** What the run and its panel become when `event` happens. */
export function reduceRun(state: RunLifecycle, event: RunEvent): RunLifecycle {
  switch (event.type) {
    case "begin":
      // A second run never begins beside a working one.
      return isWorking(state.phase)
        ? state
        : { phase: "running", open: true, wrote: false, reopened: false };
    case "wrote":
      return isWorking(state.phase) ? { ...state, wrote: true } : state;
    case "open":
      return { ...state, open: true, reopened: isWorking(state.phase) };
    case "close":
      // Closing hides the panel. A run that works goes on; a result that was
      // read is done with.
      return isWorking(state.phase) ? { ...state, open: false, reopened: false } : { ...NO_RUN };
    case "stop":
      return state.phase === "running" ? { ...state, phase: "stopping" } : state;
    case "end":
      return isWorking(state.phase)
        ? // Stopped only where a step really was left out: a stop that came in
          // the last step, which cannot be interrupted, ends as finished.
          { ...state, phase: event.stopped === true ? "stopped" : "finished" }
        : state;
    case "forget":
      return isWorking(state.phase) ? state : { ...NO_RUN };
  }
}

/**
 * What a click on a tile (or a step) does: ask first, or show the run that is
 * there. A result of Step by step is shown on that page and has no panel to
 * close, so it never blocks a tile.
 */
export function tileClickAction(phase: RunPhase, fromTile: boolean): "ask" | "show" {
  if (phase === "idle") {
    return "ask";
  }
  return isWorking(phase) || fromTile ? "show" : "ask";
}

/** Whether stopping needs a question first: only where something was already written. */
export function stopNeedsConfirm(state: RunLifecycle): boolean {
  return state.phase === "running" && state.wrote;
}

/**
 * Whether the small running sign shows: while a run works and it is not on
 * screen. A run of a tile is on screen in its panel over the overview, a run
 * of Step by step on that page.
 */
export function showsRunningSign(
  state: RunLifecycle,
  run: { fromTile: boolean },
  view: string,
): boolean {
  if (!isWorking(state.phase)) {
    return false;
  }
  return run.fromTile ? !(state.open && view === "overview") : view !== "review";
}
