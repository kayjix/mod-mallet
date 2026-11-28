// How opaque the paths overlay is drawn (ADR 0095): one shared value of
// the tool (ADR 0104), the same in every view and kept for the next start.
// Pure, so that a test can run it.

import { SharedValue } from "./shared-value.ts";

/** How opaque the pieces of path are drawn, as a share of their colours' own. */
export const PATH_OPACITIES = [0.25, 0.5, 0.75, 1] as const;

const STORAGE = "mod-mallet.paths-mode.opacity";

/** An opacity as stored, or fully opaque for anything else. */
export function storedOpacity(text: string | null): number {
  const stored = Number(text);
  return PATH_OPACITIES.includes(stored as (typeof PATH_OPACITIES)[number]) ? stored : 1;
}

function initial(): number {
  try {
    return storedOpacity(localStorage.getItem(STORAGE));
  } catch {
    return 1;
  }
}

/** The opacity of the paths overlay, for every view at once. */
export const pathsOpacity = new SharedValue<number>(initial());

pathsOpacity.subscribe(() => {
  try {
    localStorage.setItem(STORAGE, String(pathsOpacity.get()));
  } catch {
    // Only a convenience.
  }
});
