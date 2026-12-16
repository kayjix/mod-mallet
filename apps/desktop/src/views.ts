// The pages of the window (ADR 0048), as one list that the shell and its
// tests both read, so that a new page cannot be added without the tests
// seeing it.

/**
 * The pages of the window: all games, and the pages of the game in use,
 * starting with its overview. Assets is the home of the duels about files,
 * with the comparison stage and the ranking. `places` is the first run.
 */
export const VIEWS = [
  "games",
  "overview",
  "review",
  "tasks",
  "collisions",
  "patch",
  "map",
  "assets",
  "paths",
  "catalogue",
  "mods",
  "toolbox",
  "settings",
  "places",
] as const;

/** One page of the window. */
export type ViewName = (typeof VIEWS)[number];
