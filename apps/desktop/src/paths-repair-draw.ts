// How a repair is drawn on the page of paths: its new paths triangulated, so
// that their polygons show, striped and bright while it is new, and settled
// into the dotted look of "repaired by Mod Mallet" after a moment. Pure, so
// that a test can run it.

import { useEffect, useState } from "react";
import { reducedMotion } from "./motion.ts";
import type { PathGroup, PathsOverlay, PathTriangles } from "./paths-layer.ts";

/** Okabe–Ito bluish green and vermilion, as the paths mode draws them (ADR 0071). */
const ADDED_RGB = [0.0, 0.62, 0.45] as const;
const REMOVED_RGB = [0.84, 0.37, 0.0] as const;

/** How long the repair stays bright after it pops up, in milliseconds, and in how many steps it fades. */
export const GLOW_MS = 2400;
export const GLOW_STEPS = 8;

/** How the repair is drawn: `glow` from 1 (just popped up) to 0 (settled), `proposed` before it is chosen. */
export interface RepairLook {
  glow: number;
  proposed: boolean;
  /** The part of the repair the legend lights, if any. */
  lit?: "added" | "removed" | "lost" | null;
}

/** The corners of triangles as one flat array, nine numbers a triangle. */
function corners(triangles: PathTriangles): Float32Array {
  const flat = new Float32Array(triangles.length * 9);
  let at = 0;
  for (const triangle of triangles) {
    for (const corner of triangle.slice(0, 3)) {
      flat[at++] = corner[0] ?? 0;
      flat[at++] = corner[1] ?? 0;
      flat[at++] = corner[2] ?? 0;
    }
  }
  return flat;
}

/** How a lit part stands out, as a lit mod's paths do in the paths mode. */
const LIT_RGBA = [0.94, 0.89, 0.26, 0.8] as const;

/** How much of its strength a part keeps while another is lit. */
const FADED = 0.35;

/**
 * The groups that draw `repair`: the new paths with their edges (striped
 * while new or only proposed, dotted once settled), the paths taken out as
 * red outlines. The part the legend lights stands out in the colour of a lit
 * mod, and the other part steps back.
 */
export function repairGroups(repair: PathsOverlay, look: RepairLook): PathGroup[] {
  const groups: PathGroup[] = [];
  const someLit = look.lit === "added" || look.lit === "removed";
  if (repair.removed.length > 0) {
    const lit = look.lit === "removed";
    groups.push(
      lit
        ? {
            kind: "repairRemoved",
            corners: corners(repair.removed),
            colour: [...LIT_RGBA],
            pattern: "solid",
            edges: true,
          }
        : {
            kind: "repairRemoved",
            corners: corners(repair.removed),
            colour: [...REMOVED_RGB, someLit ? 0.85 * FADED : 0.85],
            pattern: "outline",
            edges: false,
          },
    );
  }
  if (repair.added.length > 0) {
    const lit = look.lit === "added";
    const striped = look.proposed || look.glow > 0.4;
    groups.push(
      lit
        ? {
            kind: "repairAdded",
            corners: corners(repair.added),
            colour: [...LIT_RGBA],
            pattern: "solid",
            edges: true,
          }
        : {
            kind: "repairAdded",
            corners: corners(repair.added),
            colour: [
              ...ADDED_RGB,
              (look.proposed ? 0.6 : 0.6 + 0.35 * look.glow) * (someLit ? FADED : 1),
            ],
            pattern: striped ? "stripes" : "dots",
            edges: !someLit,
          },
    );
  }
  return groups;
}

/** The paths around a repair, stepped back while a part of the legend is lit. */
export function fadedGroups(groups: readonly PathGroup[]): PathGroup[] {
  return groups.map((group) => {
    const [r, g, b, a] = group.colour;
    return { ...group, colour: [r, g, b, a * FADED], edges: false };
  });
}

/** What a card was last seen to be: which place, and whether its repair was chosen. */
export interface ChosenSeen {
  place: string;
  chosen: boolean;
}

/**
 * Whether a repair has just been chosen in this session: the same place was
 * seen before, not yet chosen, and is now. Opening a card whose repair was
 * chosen earlier, or switching to another place, is not.
 */
export function newlyChosen(before: ChosenSeen | null, now: ChosenSeen): boolean {
  return before !== null && before.place === now.place && !before.chosen && now.chosen;
}

/**
 * The glow of a repair that pops up whenever `key` changes: 1, then fading
 * to 0 in {@link GLOW_STEPS} steps over {@link GLOW_MS}; always 0 where the
 * system asks for reduced motion, and while `on` is false.
 */
export function useRepairGlow(key: string, on: boolean): number {
  const [step, setStep] = useState(GLOW_STEPS);
  // biome-ignore lint/correctness/useExhaustiveDependencies: restarts whenever the key changes
  useEffect(() => {
    if (!on || reducedMotion()) {
      setStep(GLOW_STEPS);
      return;
    }
    setStep(0);
    const timer = window.setInterval(() => {
      setStep((now) => {
        if (now + 1 >= GLOW_STEPS) {
          window.clearInterval(timer);
        }
        return Math.min(GLOW_STEPS, now + 1);
      });
    }, GLOW_MS / GLOW_STEPS);
    return () => window.clearInterval(timer);
  }, [key, on]);
  return on ? 1 - step / GLOW_STEPS : 0;
}
