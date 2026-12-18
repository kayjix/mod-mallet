// How the hidden mini-game is opened and what it tells the rest of the
// window: an event opens it (ten quick clicks on Mal, the code word in the
// search), and an achievement event tells the achievements (package 19).

import { GOAL_METRES } from "./hammer-game-physics.ts";
import { registerClick } from "./hammer-game-scores.ts";

/** The event that opens the game. */
export const OPEN_GAME = "mallet:open-hammer-game";

/** Opens the game over the current page. */
export function openHammerGame(): void {
  window.dispatchEvent(new Event(OPEN_GAME));
}

/** Says that something earned an achievement the achievements cannot compute themselves. */
export function dispatchAchievement(id: "secret-game" | "game-distance-100"): void {
  window.dispatchEvent(new CustomEvent("mallet:achievement", { detail: { id } }));
}

/**
 * Looks at the furthest point of a flight that is going on. `fire` is true
 * exactly once per flight: in the step in which `metres` first reaches the
 * goal. Pass the returned `sent` back in with the next step.
 */
export function watchGoal(sent: boolean, metres: number): { sent: boolean; fire: boolean } {
  if (sent || metres < GOAL_METRES) {
    return { sent, fire: false };
  }
  return { sent: true, fire: true };
}

let foundSent = false;

/**
 * Tells the achievements that the game was found: once per session, however
 * often it is opened. Returns whether it told them now.
 */
export function announceFound(send: (id: "secret-game") => void = dispatchAchievement): boolean {
  if (foundSent) {
    return false;
  }
  foundSent = true;
  send("secret-game");
  return true;
}

/** For tests: the game has not been found yet. */
export function forgetFound(): void {
  foundSent = false;
}

let clicks: number[] = [];

/** Notes a click on Mal; the tenth within a few seconds opens the game. */
export function clickMal(now = Date.now()): void {
  const next = registerClick(clicks, now);
  clicks = next.times;
  if (next.found) {
    openHammerGame();
  }
}
