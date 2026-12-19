// The tiles under the score on the overview: one per sort of problem that
// takes points off, with what it takes now, what Mod Mallet can reach with
// one click, and the two ways on: "Fix it now" (the automatic run, limited
// to that sort) and "Fix it yourself" (the page where the sort is handled).
//
// Pure: it only regroups the rows of the forecast (`forecast.ts`), which come
// from the same score the ring shows, so the tiles and the ring tell one
// story. Nothing here changes a setup.

import type { AutoScope } from "./automatic-plan.ts";
import type { ForecastRow } from "./forecast.ts";

/** The sorts of problems a tile stands for, in player words (the names are in the texts). */
export type TileKind =
  | "walking"
  | "unpathed"
  | "stacked"
  | "places"
  | "unwritten"
  | "files"
  | "leftovers"
  | "versions"
  | "crashes"
  | "missing"
  | "models"
  | "mods"
  | "other";

/** Where "Fix it yourself" leads: a page of the app, or the list of everything that is open. */
export type TileTarget = "collisions" | "assets" | "paths" | "patch" | "mods" | "everything";

/** What one sort of problem is, by the kind of finding it comes from. */
const BY_FINDING_KIND: Record<string, TileKind> = {
  "navmeshes.paths-broken": "walking",
  "navmeshes.door-cut-off": "walking",
  "navmeshes.changes-undone": "walking",
  "navmeshes.paths-damaged": "walking",
  "navmeshes.objects-without-paths": "unpathed",
  "patch.hides-walkway": "unpathed",
  "navmeshes.paths-stacked": "stacked",
  "assets.archive-over-archive": "files",
  "assets.loose-over-archive": "files",
  "meshes.retexture-bypassed": "files",
  "npcs.face-mismatch": "files",
  "plugins.switched-off-but-loaded": "leftovers",
  "plugins.switched-off-left-behind": "leftovers",
  "plugins.game-rewrote-load-order": "leftovers",
  "plugins.stray-in-data": "leftovers",
  "plugins.master-missing": "missing",
  "plugins.requirement-missing": "missing",
  "installer.options-now-recommended": "missing",
  "installer.options-no-longer-fit": "missing",
  "meshes.made-for-other-game": "models",
  "meshes.texture-missing": "models",
  "mods.collides-widely": "mods",
  "mods.mostly-overridden": "mods",
  "mods.duplicates-another": "mods",
  "extender.plugin-incompatible": "versions",
  "extender.plugin-not-loaded": "versions",
  "extender.plugin-no-version-data": "versions",
};

/** The sort of problem a row of the forecast is about. */
export function tileKindOf(row: Pick<ForecastRow, "kind" | "key">): TileKind {
  if (row.kind === "open-spots") {
    return "places";
  }
  if (row.kind === "waiting-spots") {
    return "unwritten";
  }
  const kind = row.key.split("|")[1] ?? "";
  const known = BY_FINDING_KIND[kind];
  if (known !== undefined) {
    return known;
  }
  if (kind.startsWith("versions.")) {
    return "versions";
  }
  if (kind.startsWith("crashes.")) {
    return "crashes";
  }
  return "other";
}

/**
 * What the run limited to this sort takes, or null where Mod Mallet takes
 * nothing on its own for it. The scopes are the steps of the automatic run.
 */
export function fixNowScope(kind: TileKind): LimitedScope | null {
  switch (kind) {
    case "walking":
      return "paths";
    case "places":
      return "places";
    case "unwritten":
      return "patch";
    case "files":
      return "files";
    case "leftovers":
      return "cleanup";
    default:
      return null;
  }
}

/** The page where the user handles a sort of problem by hand. */
export function fixYourselfTarget(kind: TileKind): TileTarget {
  switch (kind) {
    case "walking":
    case "unpathed":
    case "stacked":
      return "paths";
    case "places":
      return "collisions";
    case "unwritten":
      return "patch";
    case "files":
      return "assets";
    case "mods":
      return "mods";
    default:
      return "everything";
  }
}

/** What a run limited to one sort of problem can be limited to. */
export type LimitedScope = Exclude<AutoScope, "all">;

/** One tile of the overview. */
export interface Tile {
  kind: TileKind;
  /** The long sentence of the heaviest problem of this sort, for the tooltip. */
  title: string;
  /** How many there are now, and after one click on this tile. */
  count: { now: number; after: number };
  /** What they take off the score now, and after one click on this tile. */
  points: { now: number; after: number };
  /** What "Fix it now" runs; null where one click on this tile changes nothing. */
  scope: LimitedScope | null;
  /** Where "Fix it yourself" leads. */
  target: TileTarget;
}

/**
 * The tiles of a forecast: the rows of one sort of problem together, the
 * heaviest first, at most `limit` of them. A tile offers "Fix it now" only
 * where the click really brings its count down.
 */
export function tilesOf(rows: readonly ForecastRow[], limit = 6): Tile[] {
  const byKind = new Map<TileKind, { tile: Tile; weight: number }>();
  for (const row of rows) {
    const kind = tileKindOf(row);
    const entry = byKind.get(kind);
    if (entry === undefined) {
      byKind.set(kind, {
        weight: row.now.points,
        tile: {
          kind,
          title: row.title,
          count: { now: row.now.count, after: row.after.count },
          points: { now: row.now.points, after: row.after.points },
          scope: null,
          target: fixYourselfTarget(kind),
        },
      });
      continue;
    }
    entry.tile.count.now += row.now.count;
    entry.tile.count.after += row.after.count;
    entry.tile.points.now += row.now.points;
    entry.tile.points.after += row.after.points;
    if (row.now.points > entry.weight && row.title !== "") {
      entry.weight = row.now.points;
      entry.tile.title = row.title;
    }
  }
  return [...byKind.values()]
    .map(({ tile }) => {
      const scope = fixNowScope(tile.kind);
      return { ...tile, scope: scope !== null && tile.count.after < tile.count.now ? scope : null };
    })
    .sort((a, b) => b.points.now - a.points.now)
    .slice(0, limit);
}
