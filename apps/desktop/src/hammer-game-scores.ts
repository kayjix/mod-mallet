// What the hidden mini-game keeps: the five best throws of this window,
// a habit of the window like the theme, in the browser's local storage; and
// the way it is found: ten quick clicks on Mal, or the code word in the search.

/** One throw on the list. */
export interface Score {
  metres: number;
  /** When it was thrown, as an ISO time. */
  at: string;
}

/** How many throws the list keeps. */
export const TOP = 5;

const KEY = "mod-mallet.hammer-game";

/** Reads a stored list; anything that is not a list is an empty list, and entries that are not valid scores are left out singly, never an error. */
export function parseScores(raw: string | null): Score[] {
  if (raw === null) {
    return [];
  }
  try {
    const value: unknown = JSON.parse(raw);
    if (!Array.isArray(value)) {
      return [];
    }
    const found: Score[] = [];
    for (const item of value) {
      if (typeof item === "object" && item !== null) {
        const { metres, at } = item as { metres?: unknown; at?: unknown };
        if (typeof metres === "number" && Number.isFinite(metres) && metres >= 0) {
          found.push({ metres, at: typeof at === "string" ? at : "" });
        }
      }
    }
    return found.sort((a, b) => b.metres - a.metres).slice(0, TOP);
  } catch {
    return [];
  }
}

/** The list with a new throw, best first; `place` is its place (1 = best) or null if it did not make it. */
export function addScore(
  scores: readonly Score[],
  score: Score,
): { scores: Score[]; place: number | null } {
  // An earlier equal throw keeps its place.
  const ahead = scores.filter((old) => old.metres >= score.metres).length;
  const next = [...scores.slice(0, ahead), score, ...scores.slice(ahead)].slice(0, TOP);
  return { scores: next, place: ahead < TOP && score.metres > 0 ? ahead + 1 : null };
}

/** The list kept for this window. */
export function readScores(): Score[] {
  try {
    return parseScores(localStorage.getItem(KEY));
  } catch {
    return [];
  }
}

/** Keeps the list for the next start. */
export function writeScores(scores: readonly Score[]): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(scores));
  } catch {
    // Not being able to keep a high score is not worth an error.
  }
}

/** How many clicks, within how long, find the game. */
export const SECRET_CLICKS = 10;
export const SECRET_WINDOW_MS = 4000;

/** Notes a click on Mal: the clicks still counting, and whether this one finds the game. */
export function registerClick(
  times: readonly number[],
  now: number,
  needed = SECRET_CLICKS,
  windowMs = SECRET_WINDOW_MS,
): { times: number[]; found: boolean } {
  const recent = [...times.filter((at) => now - at < windowMs), now];
  return recent.length >= needed ? { times: [], found: true } : { times: recent, found: false };
}

/** Whether a search query is the code word of the game. */
export function isGameCode(query: string): boolean {
  const word = query.trim().toLowerCase();
  return word === "hammerzeit" || word === "hammertime";
}
