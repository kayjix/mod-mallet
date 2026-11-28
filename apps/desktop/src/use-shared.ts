// A shared value of a tool (ADR 0104) as React reads it.

import { useSyncExternalStore } from "react";
import type { SharedValue } from "./shared-value";

/** The value now, kept up to date, and its change. */
export function useShared<T>(shared: SharedValue<T>): [T, SharedValue<T>["set"]] {
  const value = useSyncExternalStore(shared.subscribe, shared.get);
  return [value, shared.set];
}
