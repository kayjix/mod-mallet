// Which greeting the overview opens with, by how the setup stands. Pure, so
// that a script can test it; the words are in `overview-promise-texts.ts`.

import type { Verdict } from "./health.ts";

/** The situation a greeting is for. */
export type Greeting =
  | { kind: "scan" }
  | { kind: "crash" }
  | { kind: "done" }
  | { kind: "almost"; left: number }
  | { kind: "default" };

/** From this score, with nothing waiting, the game is in good shape. */
const GOOD_SCORE = 95;

/** Up to this many things left, with little to gain from a click, it is "almost there". */
const ALMOST = 3;

/**
 * The greeting for a setup: not scanned yet, likely to crash, nothing
 * waiting, only a few things left, or the plain invitation to repair.
 */
export function greetingOf(input: {
  scanned: boolean;
  verdict: Verdict;
  score: number;
  /** What waits for the user, in all (the tiles' numbers added). */
  waiting: number;
  /** Whether one click is forecast to lift the score by a step or more. */
  promises: boolean;
}): Greeting {
  if (!input.scanned) {
    return { kind: "scan" };
  }
  if (input.verdict === "crashes") {
    return { kind: "crash" };
  }
  if (input.waiting === 0 && input.score >= GOOD_SCORE) {
    return { kind: "done" };
  }
  if (input.waiting > 0 && input.waiting <= ALMOST && !input.promises) {
    return { kind: "almost", left: input.waiting };
  }
  return { kind: "default" };
}
