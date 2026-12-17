// How the hidden mini-game is opened and what it tells the rest of the
// window: an event opens it (ten quick clicks on Mal, the code word in the
// search), and an achievement event tells the achievements (package 19).

import { registerClick } from "./hammer-game-scores";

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

let clicks: number[] = [];

/** Notes a click on Mal; the tenth within a few seconds opens the game. */
export function clickMal(now = Date.now()): void {
  const next = registerClick(clicks, now);
  clicks = next.times;
  if (next.found) {
    openHammerGame();
  }
}
