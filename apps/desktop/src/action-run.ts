// The shared shape of a UI action that can fail: busy while it runs, the
// failure kept so the user sees it, and busy cleared in every case. The
// pure part lives here so it can be tested; `use-guarded.ts` wraps it as a
// hook.

/** What the user sees of an action: whether it runs and how it failed. */
export interface RunState {
  busy: boolean;
  /** The reason the last run failed, or `null`. */
  error: string | null;
}

/** The state of an action that has not been started. */
export const IDLE: RunState = { busy: false, error: null };

/** The reason `error` gives, as one line the user can read. */
export function errorText(error: unknown): string {
  if (error instanceof Error && error.message !== "") {
    return error.message;
  }
  if (typeof error === "string" && error !== "") {
    return error;
  }
  if (typeof error === "object" && error !== null) {
    const message = (error as { message?: unknown }).message;
    if (typeof message === "string" && message !== "") {
      return message;
    }
  }
  const text = String(error);
  return text === "" || text === "[object Object]" ? "unknown error" : text;
}

/** Where a run reports to. */
export interface ActionSink {
  begin: () => void;
  fail: (reason: string) => void;
  end: () => void;
}

/**
 * Runs `work` with busy set and cleared in every case, and the failure
 * handed to `fail` instead of thrown. Returns the result, or `undefined`
 * where the work failed, so a caller that goes on only after success can
 * test for it. `end` is called last, after `fail`.
 */
export async function runAction<T>(
  sink: ActionSink,
  work: () => Promise<T>,
): Promise<{ ok: true; value: T } | { ok: false }> {
  sink.begin();
  try {
    return { ok: true, value: await work() };
  } catch (error: unknown) {
    sink.fail(errorText(error));
    return { ok: false };
  } finally {
    sink.end();
  }
}

/** What a guarded action keeps: how many runs are going and the last failure. */
export interface RunCount {
  /** Runs that have begun and not ended; overlapping runs count each. */
  running: number;
  error: string | null;
}

/** Nothing running, no failure. */
export const NO_RUNS: RunCount = { running: 0, error: null };

/** What happens to a guarded action. */
export type RunEvent =
  { type: "begin" } | { type: "fail"; reason: string } | { type: "end" } | { type: "clear" };

/**
 * The count after `event`: a run beginning forgets the last failure, a
 * failure is kept after the run ends, and busy lasts until the last of
 * several overlapping runs has ended.
 */
export function reduceRun(state: RunCount, event: RunEvent): RunCount {
  switch (event.type) {
    case "begin":
      return { running: state.running + 1, error: null };
    case "fail":
      return { ...state, error: event.reason };
    case "end":
      return { ...state, running: Math.max(0, state.running - 1) };
    case "clear":
      return { ...state, error: null };
  }
}

/** What the user sees of `count`. */
export function stateOf(count: RunCount): RunState {
  return { busy: count.running > 0, error: count.error };
}
