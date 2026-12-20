// What a 3D view could not read or make, collected for the quiet chip that
// says so. Pure, so that the collecting can be tested.

import type { ViewLayer } from "./incomplete-texts";

/** What is missing from a view: files that were not read, layers that failed. */
export interface ViewGaps {
  unreadable: readonly string[];
  failed: readonly ViewLayer[];
}

/** A view with nothing missing. */
export const NO_GAPS: ViewGaps = { unreadable: [], failed: [] };

/** One more thing missing. */
export type ViewGap =
  | { kind: "unreadable"; names: readonly string[] | undefined }
  | { kind: "failed"; layer: ViewLayer };

/** `gaps` with `gap` added; the same object when it adds nothing, so that no redraw follows. */
export function withGap(gaps: ViewGaps, gap: ViewGap): ViewGaps {
  if (gap.kind === "failed") {
    return gaps.failed.includes(gap.layer)
      ? gaps
      : { ...gaps, failed: [...gaps.failed, gap.layer] };
  }
  const fresh = (gap.names ?? []).filter((name) => !gaps.unreadable.includes(name));
  const unique = [...new Set(fresh)];
  return unique.length === 0 ? gaps : { ...gaps, unreadable: [...gaps.unreadable, ...unique] };
}

/** How many things the chip counts. */
export function gapCount(gaps: ViewGaps): number {
  return gaps.unreadable.length + gaps.failed.length;
}
