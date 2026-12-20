// What the collisions' worklist is made of: its items, groups and sortings,
// and the rules that group and order them (ADR 0040).

import type { MapSpot, RenderedReport, SpotPart } from "./generated/rendered-report";
import type { Texts } from "./i18n";
import { kindOf, nearest, spotPosition, type WorkKind, worldShowing } from "./map-places";
import { goesWithSide, type Pair } from "./patch";

/** One plugin's objects at a spot. */
export interface Side {
  plugin: string;
  parts: SpotPart[];
  hideable: boolean;
  suggested: boolean;
}

/** One spot of the worklist. */
export interface Item {
  /** Its identity among the patch's choices (see {@link spotKey}). */
  key: string;
  spot: MapSpot;
  kind: WorkKind;
  /** The collision findings of its two mods: one per kind of collision. */
  pairs: Pair[];
  sides: Side[];
  /** The group it is in, by region, by pair of mods, and by passage (ADR 0072). */
  region: Group;
  mods: Group;
  /** Its passage the scan found, as a group; its region where it lies in none. */
  passageGroup: Group;
  /** The passage it belongs to: its spots of the same two mods close by. */
  passage: string;
  /** What a search finds it by, in lower case. */
  text: string;
}

/**
 * Where the camera of the view stays while a place larger than a spot is
 * looked at, such as a passage (ADR 0072): its middle, how far away, and
 * the spot it was framed from. Its spots are then picked without moving.
 */
export interface StageFrame {
  centre: [number, number, number];
  distance: number;
  spot: MapSpot;
}

export interface Group {
  key: string;
  label: string;
  aside: string | null;
  /** A passage the scan found (ADR 0072): picked by its name, it is decided as a whole. */
  passage?: string;
}

export type Grouping = "region" | "mods" | "passage";

/** The group of an item in a grouping. */
export function groupOf(item: Item, by: Grouping): Group {
  return by === "region" ? item.region : by === "mods" ? item.mods : item.passageGroup;
}

/** How the groups are ordered: by their open spots or all their spots, most or fewest first. */
export type Sorting = "open-down" | "open-up" | "spots-down" | "spots-up";

export const SORTINGS: Sorting[] = ["open-down", "open-up", "spots-down", "spots-up"];

/** The two mods of some findings, with what each could hide in all of them together. */
export function sidesOfMods(pairs: Pair[]): { plugin: string; objects: number }[] {
  const sides = new Map<string, { plugin: string; objects: number }>();
  for (const side of pairs.flatMap((pair) => pair.sides)) {
    const key = side.plugin.toLowerCase();
    const entry = sides.get(key) ?? { plugin: side.plugin, objects: 0 };
    entry.objects += side.objects.length;
    sides.set(key, entry);
  }
  return [...sides.values()];
}

/** How many spots some findings have together. */
export const spotsOf = (pairs: Pair[]) => pairs.reduce((sum, pair) => sum + pair.spots.length, 0);

/** The kinds of the worklist, the worst first. */
export const WORK_KINDS: WorkKind[] = ["duplicate", "door", "overlap", "deep", "touch"];

export const RANK: Record<WorkKind, number> = {
  duplicate: 0,
  door: 1,
  overlap: 2,
  deep: 3,
  touch: 4,
};

/** Game units in a metre, for the depth of a collision. */
export const UNITS_PER_METRE = 70;

/** From this crossing on, in game units (2 m), a touch counts as deep. */
const DEEP = 140;

/**
 * Spots of the same finding this close (about 8.6 m) belong to one small
 * passage of the window, for "Hide it in this passage". On a real setup
 * of about 400 plugins almost every spot had a neighbour within 300 units,
 * and 14 m (ADR 0040) joined structures that are apart.
 */
const PASSAGE = 600;

/** How far from a spot the camera comes, in cells: the two objects fill the view. */
export const CLOSE = 0.9;

/** From this many spots on, a pair of mods is better decided as a whole. */
export const MANY = 20;

/** Reads a remembered setting; only a convenience. */
export function remembered<T>(name: string, fallback: T, read: (value: string) => T | null): T {
  try {
    const value = localStorage.getItem(name);
    return value === null ? fallback : (read(value) ?? fallback);
  } catch {
    return fallback;
  }
}

export function remember(name: string, value: string) {
  try {
    localStorage.setItem(name, value);
  } catch {
    // Only a convenience.
  }
}

/** A spot's kind in the worklist: a touch that crosses far counts as deep. */
export function workKind(spot: MapSpot): WorkKind {
  const kind = kindOf(spot);
  return kind === "touch" && (spot.depth ?? 0) >= DEEP ? "deep" : kind;
}

/** The plugins of a spot with their objects there, in the order the spot names them. */
export function sidesOf(parts: SpotPart[]): Side[] {
  const sides = new Map<string, Side>();
  for (const part of parts) {
    const { plugin } = part;
    const side = sides.get(plugin) ?? { plugin, parts: [], hideable: false, suggested: false };
    side.parts.push(part);
    side.hideable ||= goesWithSide(part);
    side.suggested ||= part.suggested;
    sides.set(plugin, side);
  }
  return [...sides.values()];
}

/** Where a spot is, to join it with its neighbours; interiors by their cell. */
function placeOf(spot: MapSpot): string {
  return spot.location.type === "interior"
    ? `interior:${spot.location.cell}`
    : `world:${spot.location.world}`;
}

/**
 * The passages of `spots`: spots of the same finding (two mods) in the same
 * place, each within {@link PASSAGE} of another, joined; the key of each
 * spot's passage.
 */
export function passagesOf(spots: { key: string; spot: MapSpot }[]): Map<string, string> {
  const parent = new Map<string, string>();
  const root = (key: string): string => {
    let at = key;
    for (let next = parent.get(at); next !== undefined && next !== at; next = parent.get(at)) {
      at = next;
    }
    return at;
  };
  const byPlace = new Map<string, { key: string; at: [number, number, number] }[]>();
  for (const { key, spot } of spots) {
    parent.set(key, key);
    const at = spotPosition(spot) ?? [0, 0, 0];
    const place = `${spot.finding}|${placeOf(spot)}`;
    byPlace.set(place, [...(byPlace.get(place) ?? []), { key, at }]);
  }
  for (const members of byPlace.values()) {
    for (let i = 0; i < members.length; i += 1) {
      for (let j = i + 1; j < members.length; j += 1) {
        const a = members[i];
        const b = members[j];
        if (a === undefined || b === undefined) {
          continue;
        }
        if (Math.hypot(a.at[0] - b.at[0], a.at[1] - b.at[1], a.at[2] - b.at[2]) <= PASSAGE) {
          parent.set(root(a.key), root(b.key));
        }
      }
    }
  }
  return new Map(spots.map(({ key }) => [key, root(key)]));
}

/**
 * The region of the list a place belongs to: an interior cell, or the
 * marked place nearest to a position in a worldspace.
 */
export function regionOf(
  t: Texts,
  worlds: Map<string, RenderedReport["map"]["worlds"][number]>,
  at: { interior: boolean; place: string; position: readonly number[] | null },
): Group {
  if (at.interior) {
    return { key: `interior:${at.place}`, label: t.workInterior(at.place), aside: null };
  }
  // A city inside its walls takes the places of the world it is drawn on.
  const world = worldShowing(worlds.values(), at.place);
  const near =
    at.position === null ? undefined : nearest(world?.markers ?? [], at.position, 1)[0]?.marker;
  return near === undefined
    ? { key: `world:${at.place}`, label: at.place, aside: null }
    : {
        key: `world:${at.place}|${near.name}`,
        label: near.name || t.placesKind[near.kind],
        aside: at.place,
      };
}

/** The order of two groups by their open spots or all their spots. */
function byOrder(sort: Sorting, openA: number, openB: number, allA: number, allB: number): number {
  const [a, b] = sort.startsWith("open") ? [openA, openB] : [allA, allB];
  return sort.endsWith("up") ? a - b : b - a;
}

/** Groups of items, the groups with the most serious spots first, each worst first. */
export function grouped(
  items: Item[],
  by: Grouping,
  sort: Sorting,
  open: (item: Item) => boolean,
): { group: Group; items: Item[] }[] {
  const groups = new Map<string, { group: Group; items: Item[] }>();
  for (const item of items) {
    const group = groupOf(item, by);
    const entry = groups.get(group.key) ?? { group, items: [] };
    entry.items.push(item);
    groups.set(group.key, entry);
  }
  const serious = (entry: { items: Item[] }) =>
    entry.items.filter((item) => item.kind !== "touch").length;
  const worst = (entry: { items: Item[] }) =>
    Math.min(...entry.items.map((item) => RANK[item.kind]));
  const left = (entry: { items: Item[] }) => entry.items.filter(open).length;
  // Groups with nothing left to decide go last, either way.
  const done = (entry: { items: Item[] }) => (left(entry) === 0 ? 1 : 0);
  const passageFirst = (entry: { group: Group }) => (entry.group.passage === undefined ? 1 : 0);
  return [...groups.values()]
    .map((entry) => ({
      ...entry,
      // Worst first; the spots of one passage stay together.
      items: [...entry.items].sort(
        (a, b) =>
          RANK[a.kind] - RANK[b.kind] ||
          a.passage.localeCompare(b.passage) ||
          (b.spot.depth ?? 0) - (a.spot.depth ?? 0),
      ),
    }))
    .sort(
      (a, b) =>
        passageFirst(a) - passageFirst(b) ||
        done(a) - done(b) ||
        byOrder(sort, left(a), left(b), a.items.length, b.items.length) ||
        worst(a) - worst(b) ||
        serious(b) - serious(a) ||
        b.items.length - a.items.length ||
        a.group.label.localeCompare(b.group.label),
    );
}
