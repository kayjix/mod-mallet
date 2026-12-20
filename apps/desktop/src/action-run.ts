// The shared shape of a UI action that can fail: busy while it runs, the
// failure kept so the user sees it, and busy cleared in every case. The
// pure part lives here so it can be tested; `use-action.ts` wraps it as a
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
