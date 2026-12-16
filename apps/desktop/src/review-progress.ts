// How far Step by step has come (ADR 0050, 0083): which steps show ✓,
// what the report counts, and the places measured so far. Pure, so that a
// script can test it without a window.

import type { ReviewStep } from "./review-texts";

/**
 * Whether a step shows ✓: nothing open in it; for a step without a count,
 * once it was left with "Next step"; the report, which has no next step,
 * once it was shown.
 */
export function isStepDone(step: ReviewStep, count: number | null, seen: readonly ReviewStep[]) {
  return count === 0 || (count === null && seen.includes(step));
}

/** The steps seen once `step` is shown: the report counts as seen when it is looked at. */
export function seenOnShow(seen: readonly ReviewStep[], step: ReviewStep): readonly ReviewStep[] {
  return step === "report" && !seen.includes(step) ? [...seen, step] : seen;
}

/**
 * The asset collisions decided of all, counted in one list (the duels
 * about files), so that the report's "decided of" and the step's "open"
 * agree.
 */
export function assetTally(
  duels: readonly { duel: { id: string } }[],
  decisions: Record<string, number>,
): { open: number; decided: number; total: number } {
  const open = duels.filter((rendered) => decisions[rendered.duel.id] === undefined).length;
  return { open, decided: duels.length - open, total: duels.length };
}

/**
 * What was measured of the places, kept per report while the window is open,
 * so that leaving the page does not forget it. A new scan starts afresh,
 * unless what it is built on is the same: a re-check that read only the
 * mod manager's part carries the measurements over (`carry`), and the
 * window keeps them on disk for as long as the setup looks the same
 * (`onChange`, `seed`; ADR 0120).
 */
export class MeasuredPlaces<S extends object, T> {
  private readonly kept = new WeakMap<S, Map<string, T>>();

  /** Called with every new measurement, to keep it beyond this run. */
  onChange: ((places: ReadonlyMap<string, T>) => void) | null = null;

  /** What is measured in `scan` so far. */
  of(scan: S): ReadonlyMap<string, T> {
    return this.kept.get(scan) ?? new Map();
  }

  /** Keeps what a place measured; the measurements of `scan` with it. */
  add(scan: S, place: string, found: T): ReadonlyMap<string, T> {
    const next = new Map(this.of(scan)).set(place, found);
    this.kept.set(scan, next);
    this.onChange?.(next);
    return next;
  }

  /** Takes the measurements of `from` over to `to`, which is built on the same setup. */
  carry(from: S, to: S): void {
    const known = this.kept.get(from);
    if (known !== undefined && from !== to) {
      this.kept.set(to, new Map([...known, ...this.of(to)]));
    }
  }

  /** Adds what was kept on disk to `scan`, without overwriting what is measured. */
  seed(scan: S, entries: Iterable<[string, T]>): void {
    const next = new Map(entries);
    for (const [place, found] of this.of(scan)) {
      next.set(place, found);
    }
    if (next.size > 0) {
      this.kept.set(scan, next);
    }
  }
}
