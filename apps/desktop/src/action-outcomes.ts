// What became of an action the window asked for, by its status: handed to
// the mod manager, left to the user, or not carried out. One place for
// every page that counts outcomes, so that a step Mod Organizer leaves to
// the user (ADR 0064) is never counted as a failure.

/** Outcomes after which the mod manager has the change in hand. */
export const HANDED_ON: ReadonlySet<string> = new Set([
  "started",
  "installing",
  "applied",
  "deploying",
]);

/** Outcomes after which no further action can succeed either. */
export const UNREACHABLE: ReadonlySet<string> = new Set([
  "link-missing",
  "manager-not-running",
  "no-answer",
  "wrong-game",
  // An older link still running in Vortex (ADR 0115): only a restart helps.
  "unsupported",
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

/** Whether the mod manager has the change in hand after an outcome with status `status`. */
export function isHandedOn(status: string): boolean {
  return tallyOf(status) === "handed-on";
}

/** What brings the Vortex extension up to date, as the window offers it. */
export type LinkRepair = "update" | "restart";

/**
 * What the window offers after the outcome with status `status`, given
 * how the link stands: the extension installed anew where it is missing
 * or old, a restart of Vortex where the new one is installed but Vortex
 * still runs the old. An extension too old for a request answers
 * `unsupported`, or the engine does not send the request at all and says
 * the same. Nothing where the outcome is about something else, or the
 * link is already current and loaded.
 */
export function linkRepair(
  status: string,
  link: { installed: boolean; restartNeeded: boolean },
): LinkRepair | null {
  if (status !== "unsupported") {
    return null;
  }
  if (!link.installed) {
    return "update";
  }
  return link.restartNeeded ? "restart" : null;
}
