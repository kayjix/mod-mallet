// One question per pair of mods and area (ADR 0116): the open places of
// Step by step grouped by the two mods that build there and the city or
// town they lie around, so that a large setup asks "Lux Via or JK's around
// Whiterun?" once instead of place by place. Pure, so that a script can
// test it; the answer is carried out by `takeEverySuggestion`.

import type { MapMarker, RenderedReport } from "./generated/rendered-report";
import { nearest, worldShowing } from "./map-places.ts";
import type { Cluster } from "./review-clusters";

/** How many spots of a place are open (as `openIn` counts them). */
const openIn = (cluster: Cluster) =>
  cluster.spots.filter(({ item }) => item.state === "open").length;

/** The kinds of map marker an area is named after: places a player knows by name. */
const AREA_KINDS = new Set<MapMarker["kind"]>(["city", "town"]);

/** Where an area is. */
export interface Area {
  /** Its identity: the world and the marker, or `inside`. */
  key: string;
  /** The city or town it lies around; null for the interiors, or a world without one. */
  near: string | null;
  /** The world it lies in; null for the interiors. */
  world: string | null;
}

/** One question: two mods that build in the same area, and their open places there. */
export interface PairArea {
  /** Its identity: the two mods and the area. */
  key: string;
  /** The two mods, by the names the mod manager shows. */
  mods: [string, string];
  area: Area;
  /** The open places, the largest first. */
  places: Cluster[];
  /** How many of them are passages, where both mods build the same thing. */
  passages: number;
  /** How many spots are open in them. */
  spots: number;
}

/** The area a place lies in: around the nearest city or town of its world, or inside. */
export function areaOf(cluster: Cluster, worlds: RenderedReport["map"]["worlds"]): Area {
  const location = cluster.spots[0]?.item.spot.location;
  if (location === undefined || location.type !== "exterior") {
    return { key: "inside", near: null, world: null };
  }
  const world = worldShowing(worlds, location.world);
  const markers = (world?.markers ?? []).filter((marker) => AREA_KINDS.has(marker.kind));
  const near = nearest(markers, cluster.centre, 1)[0]?.marker;
  const name = world?.name ?? location.world;
  return near === undefined
    ? { key: `world:${name}`, near: null, world: name }
    : { key: `world:${name}|${near.name}`, near: near.name, world: name };
}

/**
 * The open places of `clusters` by pair of mods and area, the pair with
 * the most places first. Places of one mod's own plugins against each
 * other are left out: there is no pair to ask about.
 */
export function pairAreas(
  clusters: readonly Cluster[],
  worlds: RenderedReport["map"]["worlds"],
  modOf: (plugin: string) => string,
): PairArea[] {
  const groups = new Map<string, PairArea>();
  for (const cluster of clusters) {
    const open = openIn(cluster);
    if (open === 0) {
      continue;
    }
    const mods = [modOf(cluster.plugins[0]), modOf(cluster.plugins[1])].sort((a, b) =>
      a.localeCompare(b),
    ) as [string, string];
    if (mods[0].toLowerCase() === mods[1].toLowerCase()) {
      continue;
    }
    const area = areaOf(cluster, worlds);
    const key = `${mods[0]}|${mods[1]}|${area.key}`;
    const group = groups.get(key) ?? { key, mods, area, places: [], passages: 0, spots: 0 };
    group.places.push(cluster);
    group.passages += cluster.passage === undefined ? 0 : 1;
    group.spots += open;
    groups.set(key, group);
  }
  for (const group of groups.values()) {
    group.places.sort((a, b) => b.spots.length - a.spots.length);
  }
  return [...groups.values()].sort(
    (a, b) => b.places.length - a.places.length || a.key.localeCompare(b.key),
  );
}

/**
 * The side of a place that belongs to `mod`, for an answer "prefer this
 * mod here"; null where neither side does.
 */
export function sideOfMod(
  cluster: Cluster,
  mod: string,
  modOf: (plugin: string) => string,
): 0 | 1 | null {
  const wanted = mod.toLowerCase();
  if (modOf(cluster.plugins[0]).toLowerCase() === wanted) {
    return 0;
  }
  if (modOf(cluster.plugins[1]).toLowerCase() === wanted) {
    return 1;
  }
  return null;
}
