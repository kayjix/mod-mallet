// What became of an action the window asked for, by its status: handed to
// the mod manager, left to the user, or not carried out. One place for
// every page that counts outcomes, so that a step Mod Organizer leaves to
// the user (ADR 0064) is never counted as a failure.

/** Outcomes after which the mod manager has the change in hand. */
export const HANDED_ON: ReadonlySet<string> = new Set(["started", "installing", "applied"]);

/** Outcomes after which no further action can succeed either. */
export const UNREACHABLE: ReadonlySet<string> = new Set([
  "link-missing",
  "manager-not-running",
  "no-answer",
  "wrong-game",
]);

/**
 * The outcome of a mod manager that takes no requests: the answer says
 * what to do there by hand. Nothing failed, and nothing was handed on.
 */
export const BY_HAND = "by-hand";

/** How an outcome counts. */
export type Tally = "handed-on" | "by-hand" | "failed";

/** How the outcome with status `status` counts. */
export function tallyOf(status: string): Tally {
  if (HANDED_ON.has(status)) {
    return "handed-on";
  }
  return status === BY_HAND ? "by-hand" : "failed";
}
