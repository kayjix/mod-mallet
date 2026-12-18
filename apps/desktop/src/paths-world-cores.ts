// How many cores "Mallet your world" may use, as a remembered default of
// the settings: few (2), half, or all. Half is what nothing said; all is
// only ever what the user chose, there or in the module for one run. Pure
// where a test can run it; the hook at the end is what the module reads.

import { useState } from "react";
import type { WorldRunRequest } from "./generated/world-module";
import { SharedValue } from "./shared-value.ts";
import { useShared } from "./use-shared.ts";

/** The choices of how many cores a run uses. */
export type Cores = NonNullable<WorldRunRequest["cores"]>;

/** The choices in the order the settings show them. */
export const CORES: readonly Cores[] = ["few", "half", "all"];

/** What no choice was made: half of the cores. */
export const DEFAULT_CORES: Cores = "half";

const STORAGE = "mod-mallet.world.cores";

/** A choice as kept; anything else, including nothing, is the default (so "all" is never a guess). */
export function parseCores(text: string | null): Cores {
  return CORES.find((cores) => cores === text) ?? DEFAULT_CORES;
}

function initial(): Cores {
  try {
    return parseCores(localStorage.getItem(STORAGE));
  } catch {
    return DEFAULT_CORES;
  }
}

/** The default of the settings, for every view at once and kept for the next start. */
export const worldCores = new SharedValue<Cores>(initial());

worldCores.subscribe(() => {
  try {
    localStorage.setItem(STORAGE, worldCores.get());
  } catch {
    // Only a convenience.
  }
});

/**
 * The default of the settings, and the way to change it.
 */
export function useWorldCoresDefault(): [Cores, (cores: Cores) => void] {
  return useShared(worldCores);
}

/**
 * The cores a run of the module uses: the default of the settings until the
 * user chooses otherwise in the module, which holds for the run being set up
 * and is not kept as the default.
 */
export function useWorldCores(): [Cores, (cores: Cores) => void] {
  const [standard] = useShared(worldCores);
  const [chosen, setChosen] = useState<Cores | null>(null);
  return [chosen ?? standard, setChosen];
}
