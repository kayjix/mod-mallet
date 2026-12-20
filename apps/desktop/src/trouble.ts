// The trouble report of mods on the Mods page: which mod makes
// how much trouble, and the three ways out for a troublemaker: remove it,
// trim it (hide in the patch every object of the mod that is in a
// collision, and take back its changes to paths there) or let it win (hide
// the other side at all the places they share). Trimming and letting win
// are decisions in the patch, made by the same careful function as *Take
// suggestions* (`take-suggestions-run.tsx`), with the side to keep given
// instead of suggested. Pure, so that a script can test it.

import { isTheGamesOwn } from "./game-plugins.ts";
import type {
  ModTrouble,
  PairTrouble,
  PathConflict,
  RenderedReport,
} from "./generated/rendered-report";
import { matchKey } from "./patch.ts";
import type { Cluster } from "./review-clusters";
import { partsOfPlace, scanHideable } from "./take-suggestions.ts";

/** How many spots of a place are still open. */
const openIn = (cluster: Cluster) =>
  cluster.spots.filter(({ item }) => item.state === "open").length;

/** The grades, the worst last. */
export type Grade = ModTrouble["grade"];

/** The grades from the best to the worst. */
export const GRADES: readonly Grade[] = ["fine", "minor", "notable", "severe"];

/** How a grade ranks: the worse, the larger. */
export const gradeRank = (grade: Grade): number => GRADES.indexOf(grade);

/** The ways a problem mod can be dealt with in the patch (removing is Vortex's own). */
export type Way = "trim" | "win";

/** A mod as the plugins name it. */
export interface PluginMod {
  id: string;
  name: string;
}

/** The mod each plugin belongs to, by plugin name in any case; null for the game's own and unclaimed ones. */
export function pluginMods(report: RenderedReport): (plugin: string) => PluginMod | null {
  const found = new Map<string, PluginMod>();
  const names = new Map(report.mods.map((info) => [info.mod.id, info.mod.name]));
  const add = (plugin: string, id: string, fallback: string) =>
    found.set(plugin.toLowerCase(), { id, name: names.get(id) ?? fallback });
  for (const plugin of report.loadOrder ?? []) {
    if (plugin.provider != null) {
      add(plugin.name, plugin.provider.id, plugin.provider.name);
    }
  }
  for (const plugin of report.switchedOffPlugins ?? []) {
    add(plugin.plugin, plugin.mod.id, plugin.mod.name);
  }
  return (plugin) => found.get(plugin.toLowerCase()) ?? null;
}

/** The mods that have anything to report, the most trouble first. */
export function troubleOf(report: RenderedReport): ModTrouble[] {
  return report.trouble?.mods ?? [];
}

/** The report of each mod, by the mod's identity in the mod manager. */
export function troubleById(report: RenderedReport): Map<string, ModTrouble> {
  return new Map(troubleOf(report).map((trouble) => [trouble.mod.id, trouble]));
}

/** The pairs that meet at many places. */
export function pairsOfTrouble(report: RenderedReport): PairTrouble[] {
  return report.trouble?.pairs ?? [];
}

/** The pairs a mod is in, the most spots first. */
export function pairsOfMod(report: RenderedReport, modId: string): PairTrouble[] {
  return pairsOfTrouble(report).filter((pair) => pair.mods.some((mod) => mod.id === modId));
}

/** How the Mods page sorts and filters by trouble: the grade comes first. */
export function byTrouble(a: ModTrouble | undefined, b: ModTrouble | undefined): number {
  return (
    gradeRank(b?.grade ?? "fine") - gradeRank(a?.grade ?? "fine") ||
    (b?.score ?? 0) - (a?.score ?? 0)
  );
}

/** A place of a mod: a cluster of spots with the mod on one side and another mod on the other. */
export interface ModPlace {
  cluster: Cluster;
  /** The side of the cluster that is the mod's, 0 or 1. */
  side: 0 | 1;
}

/**
 * The places where the mod `modId` meets another mod: its clusters of
 * spots, with the side that is the mod's. Places of the mod's own plugins
 * against each other, or against plugins no mod owns, are left out.
 */
export function placesOfMod(
  clusters: readonly Cluster[],
  modId: string,
  modOf: (plugin: string) => PluginMod | null,
): ModPlace[] {
  const found: ModPlace[] = [];
  for (const cluster of clusters) {
    const first = modOf(cluster.plugins[0])?.id;
    const second = modOf(cluster.plugins[1])?.id;
    if (first === modId && second !== undefined && second !== modId) {
      found.push({ cluster, side: 0 });
    } else if (second === modId && first !== undefined && first !== modId) {
      found.push({ cluster, side: 1 });
    }
  }
  return found;
}

/**
 * The side to keep at a place, for `takeEverySuggestion`: trimming keeps
 * the other mod's side, so that the mod's own objects there go; letting
 * win keeps the mod's side.
 */
export function keepFor(way: Way, places: readonly ModPlace[]): (cluster: Cluster) => 0 | 1 | null {
  const sides = new Map(places.map((place) => [place.cluster.key, place.side]));
  return (cluster) => {
    const side = sides.get(cluster.key);
    if (side === undefined) {
      return null;
    }
    return way === "win" ? side : side === 0 ? 1 : 0;
  };
}

/** What a way would do, known before asking the game: what the user is shown before it is taken. */
export interface WayPreview {
  /** Open places it would decide. */
  places: number;
  /** Of them, passages: where both mods build the same thing. */
  passages: number;
  /** Open spots in those places. */
  spots: number;
  /** Objects the patch would hide, each once. */
  hidden: number;
  /** Objects of the side given up that stay: the game needs them, or they are the game's own. */
  staying: number;
  /** Places with stacked doors still open: left for the door panel. */
  doors: number;
  /** The mods whose objects go, with how many objects of each. */
  losing: { mod: string; objects: number }[];
}

/**
 * What `way` would do at `places`, from what the scan says of the parts
 * (the game's ties are asked when the way is taken, so a few more parts
 * may stay then). Only places with an open spot count: the decided ones
 * keep their decision.
 */
export function previewWay(
  way: Way,
  places: readonly ModPlace[],
  modOf: (plugin: string) => PluginMod | null,
): WayPreview {
  const preview: WayPreview = {
    places: 0,
    passages: 0,
    spots: 0,
    hidden: 0,
    staying: 0,
    doors: 0,
    losing: [],
  };
  const seen = new Set<string>();
  const byMod = new Map<string, number>();
  for (const { cluster, side } of places) {
    const open = openIn(cluster);
    if (open === 0) {
      continue;
    }
    if (cluster.spots.some(({ item }) => item.state === "open" && item.spot.doors != null)) {
      preview.doors += 1;
      continue;
    }
    preview.places += 1;
    preview.passages += cluster.passage === undefined ? 0 : 1;
    preview.spots += open;
    const losing = way === "trim" ? side : side === 0 ? 1 : 0;
    const parts = partsOfPlace(cluster, undefined)[losing];
    const hideable = scanHideable(cluster);
    const name = modOf(cluster.plugins[losing])?.name ?? cluster.plugins[losing];
    for (const part of parts) {
      const key = matchKey(part.id);
      if (seen.has(key)) {
        continue;
      }
      seen.add(key);
      if (hideable.get(key) !== false && !isTheGamesOwn(part.id)) {
        preview.hidden += 1;
        byMod.set(name, (byMod.get(name) ?? 0) + 1);
      } else {
        preview.staying += 1;
      }
    }
  }
  preview.losing = [...byMod.entries()]
    .map(([mod, objects]) => ({ mod, objects }))
    .sort((a, b) => b.objects - a.objects || a.mod.localeCompare(b.mod));
  return preview;
}

/** Where a place lies, as one text, the same for a spot's and a mesh's location. */
export function cellKey(
  location:
    | { type: "exterior"; world: string; x: number; y: number }
    | { type: "interior"; cell: string },
): string {
  return location.type === "interior"
    ? `i:${location.cell.toLowerCase()}`
    : `e:${location.world.toLowerCase()}:${location.x}:${location.y}`;
}

/** The cells of the places, as {@link cellKey}s. */
export function cellsOf(places: readonly ModPlace[]): Set<string> {
  const cells = new Set<string>();
  for (const { cluster } of places) {
    for (const { item } of cluster.spots) {
      cells.add(cellKey(item.spot.location));
    }
  }
  return cells;
}

/**
 * The broken meshes of paths whose version the game takes from one of
 * `plugins` and that lie in one of `cells`, or anywhere with `null`:
 * what trimming takes back, as the mod's changes to paths.
 */
export function brokenPathsAt(
  report: RenderedReport,
  plugins: readonly string[],
  cells: ReadonlySet<string> | null,
): PathConflict[] {
  const own = new Set(plugins.map((plugin) => plugin.toLowerCase()));
  return (report.pathConflicts ?? []).filter(
    (conflict) =>
      conflict.state?.type === "broken" &&
      own.has(conflict.winner.toLowerCase()) &&
      (cells === null || cells.has(cellKey(conflict.location))),
  );
}
