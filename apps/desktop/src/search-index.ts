// Search everywhere (package 6): what the global search looks through, and
// how it ranks. The index is built from the scan's report, plus the
// catalogue's things once they are read; searching it is pure and quick, so
// it runs at every key. Where a result leads is decided by the window
// (`global-search.tsx`); here each entry only names its target.

import type { Catalogue } from "./generated/catalogue";
import type { FileHit } from "./generated/file-hit";
import type { ObjectHit } from "./generated/object-hit";
import type {
  MapSpot,
  ModInfo,
  PathConflict,
  PathStack,
  RenderedDuel,
  RenderedFinding,
  UnlaidPaths,
  WorldMap,
} from "./generated/rendered-report";
import { spellOut } from "./paths-between.ts";
import { type PlaceRef, placeId, placeName, placeOfMarker } from "./place-file.ts";

/** What a result is, which also orders the groups. */
export type SearchKind = "place" | "mod" | "asset" | "object" | "file" | "finding";

/** The kinds in the order their groups are listed. */
export const SEARCH_KINDS: readonly SearchKind[] = [
  "place",
  "mod",
  "asset",
  "object",
  "file",
  "finding",
];

/** Where a result leads. */
export type SearchTarget =
  | { type: "place"; place: PlaceRef }
  | { type: "mod"; mod: string }
  | { type: "spot"; spot: MapSpot }
  | { type: "duel"; duel: string }
  | { type: "finding"; finding: string }
  | { type: "asset"; id: string }
  /** A placed object of the setup: opens the place where most of it stands. */
  | { type: "object-at"; place: PlaceRef }
  /** A file that is in no duel: its mod's page, else its path is copied. */
  | { type: "file"; path: string; mod: string | null };

/** One thing that can be found. */
export interface SearchEntry {
  /** Unique among entries. */
  id: string;
  kind: SearchKind;
  title: string;
  /** A line under the title: where it is, what it is. */
  detail: string;
  /** Lower case words it is found by, besides the title. */
  words: string;
  target: SearchTarget;
}

/** Most entries of files the index keeps: a setup can have tens of thousands. */
const MAX_FILES = 6000;

/** The words of an internal name: "WhiterunBreezehome" as "whiterun breezehome". */
export function wordsOf(internal: string): string {
  return `${internal} ${spellOut(internal)}`.toLowerCase();
}

/** What the report holds that is worth finding. */
export interface IndexInput {
  map: Pick<WorldMap, "spots" | "worlds">;
  mods: ModInfo[];
  duels: RenderedDuel[];
  findings: RenderedFinding[];
  pathConflicts?: PathConflict[];
  pathStacks?: PathStack[];
  unlaidPaths?: UnlaidPaths[];
  /** Interior cells the setup has, by editor ID, where they are listed. */
  interiorCells?: string[];
}

/** Builds the index of a report. */
export function indexOf(input: IndexInput): SearchEntry[] {
  const entries: SearchEntry[] = [];
  const places = new Map<string, SearchEntry>();
  const addPlace = (place: PlaceRef, title: string, detail: string, strong: boolean) => {
    const id = `place:${placeId(place)}`;
    const known = places.get(id);
    // A map marker's name beats the internal name of the same cell.
    if (known !== undefined && !strong) {
      return;
    }
    places.set(id, {
      id,
      kind: "place",
      title,
      detail,
      words: `${wordsOf(place.type === "interior" ? place.cell : place.world)} ${title.toLowerCase()}`,
      target: { type: "place", place },
    });
  };
  for (const world of input.map.worlds) {
    for (const marker of world.markers ?? []) {
      if (marker.origin === "removed" || marker.name === "") {
        continue;
      }
      addPlace(placeOfMarker(world.name, marker), marker.name, world.name, true);
    }
  }
  const known = (place: PlaceRef) => {
    addPlace(place, placeName(place), place.type === "interior" ? place.cell : place.world, false);
  };
  for (const cell of input.interiorCells ?? []) {
    known({ type: "interior", cell });
  }
  for (const spot of input.map.spots) {
    known(spot.location);
  }
  for (const each of [
    ...(input.pathConflicts ?? []),
    ...(input.pathStacks ?? []),
    ...(input.unlaidPaths ?? []),
  ]) {
    known(each.location);
  }
  entries.push(...places.values());
  for (const info of input.mods) {
    entries.push({
      id: `mod:${info.mod.id}`,
      kind: "mod",
      title: info.mod.name,
      detail: info.version ?? "",
      words: "",
      target: { type: "mod", mod: info.mod.name },
    });
  }
  const objects = new Set<string>();
  for (const spot of input.map.spots) {
    for (const part of spot.parts ?? []) {
      const where = placeName(spot.location);
      const id = `object:${part.name.toLowerCase()}|${placeId(spot.location)}`;
      if (part.name === "" || objects.has(id)) {
        continue;
      }
      objects.add(id);
      entries.push({
        id,
        kind: "object",
        title: part.name,
        detail: `${where} · ${part.plugin}`,
        words: part.name.toLowerCase(),
        target: { type: "spot", spot },
      });
    }
  }
  let files = 0;
  for (const { duel } of input.duels) {
    for (const file of duel.files ?? []) {
      if (files >= MAX_FILES) {
        break;
      }
      files += 1;
      entries.push({
        id: `file:${duel.id}|${file.path.toLowerCase()}`,
        kind: "file",
        title: file.path.split(/[\\/]/).pop() ?? file.path,
        detail: file.path,
        words: file.path.toLowerCase(),
        target: { type: "duel", duel: duel.id },
      });
    }
  }
  for (const rendered of input.findings) {
    entries.push({
      id: `finding:${rendered.finding.id}`,
      kind: "finding",
      title: rendered.title,
      detail: rendered.headline,
      words: rendered.headline.toLowerCase(),
      target: { type: "finding", finding: rendered.finding.id },
    });
  }
  return entries;
}

/** The things of the catalogue as entries: by their name and their editor ID. */
export function catalogueEntries(catalogue: Catalogue): SearchEntry[] {
  return catalogue.items.map((item) => ({
    id: `asset:${item.id}`,
    kind: "asset",
    title: item.name ?? item.editorId ?? item.id,
    detail: [item.editorId, item.plugin].filter((part) => part != null && part !== "").join(" · "),
    words: `${(item.editorId ?? "").toLowerCase()} ${wordsOf(item.editorId ?? "")}`,
    target: { type: "asset", id: item.id },
  }));
}

/** How well an entry matches words: lower is better; null where it does not match. */
export function scoreOf(entry: SearchEntry, words: string[]): number | null {
  const title = entry.title.toLowerCase();
  const rest = `${entry.detail.toLowerCase()} ${entry.words}`;
  let score = 0;
  for (const word of words) {
    let best: number;
    if (title === word) {
      best = 0;
    } else if (title.startsWith(word)) {
      best = 1;
    } else if (title.split(/[^\p{L}\p{N}]+/u).some((part) => part.startsWith(word))) {
      best = 2;
    } else if (title.includes(word)) {
      best = 3;
    } else if (rest.includes(word)) {
      best = 4;
    } else {
      return null;
    }
    score += best;
  }
  return score;
}

/**
 * What matches `query`: every word of it must be in an entry; entries are
 * grouped by kind, each group's best matches first, at most `perKind` of a
 * kind. Nothing for a query shorter than two letters.
 */
export function search(entries: SearchEntry[], query: string, perKind = 6): SearchEntry[] {
  const words = query
    .toLowerCase()
    .split(/\s+/u)
    .filter((word) => word !== "");
  if (words.join("").length < 2) {
    return [];
  }
  const groups = new Map<SearchKind, { entry: SearchEntry; score: number }[]>();
  for (const entry of entries) {
    const score = scoreOf(entry, words);
    if (score !== null) {
      groups.set(entry.kind, [...(groups.get(entry.kind) ?? []), { entry, score }]);
    }
  }
  const found: SearchEntry[] = [];
  for (const kind of SEARCH_KINDS) {
    const group = groups.get(kind) ?? [];
    group.sort(
      (a, b) =>
        a.score - b.score ||
        a.entry.title.length - b.entry.title.length ||
        a.entry.title.localeCompare(b.entry.title),
    );
    found.push(...group.slice(0, perKind).map((each) => each.entry));
  }
  return found;
}

/** Where a finding is dealt with, from what the report holds about it. */
export type FindingRoute =
  | { type: "spot"; spot: MapSpot }
  | { type: "paths"; at: string }
  | { type: "duel"; duel: string }
  | { type: "view"; view: "overview" };

/**
 * The page that deals with a finding: its collision's spot, its mesh of
 * paths, its duel of files, else the overview's Next up.
 */
export function routeOfFinding(
  finding: string,
  parts: {
    spots: ReadonlyMap<string, MapSpot[]>;
    pathConflicts?: PathConflict[];
    pathStacks?: PathStack[];
    unlaidPaths?: UnlaidPaths[];
    duels: RenderedDuel[];
  },
): FindingRoute {
  const spot = parts.spots.get(finding)?.[0];
  if (spot !== undefined) {
    return { type: "spot", spot };
  }
  const conflict = (parts.pathConflicts ?? []).find(
    (each) => each.finding === finding || (each.findings ?? []).includes(finding),
  );
  if (conflict !== undefined) {
    return { type: "paths", at: conflict.navmesh };
  }
  if (
    (parts.pathStacks ?? []).some((each) => each.finding === finding) ||
    (parts.unlaidPaths ?? []).some((each) => each.finding === finding)
  ) {
    return { type: "paths", at: finding };
  }
  const duel = parts.duels.find((each) => each.duel.findings.includes(finding));
  if (duel !== undefined) {
    return { type: "duel", duel: duel.duel.id };
  }
  return { type: "view", view: "overview" };
}

/**
 * The placed objects of the setup found by the plugins, as entries: by
 * editor ID and name, each leading to the place where most of it stands.
 * An object that no cell names is left out.
 */
export function objectEntries(hits: readonly ObjectHit[]): SearchEntry[] {
  const entries: SearchEntry[] = [];
  for (const hit of hits) {
    const first = hit.places[0];
    if (first === undefined) {
      continue;
    }
    const place = first.place as PlaceRef;
    const more = hit.placeCount > 1 ? ` +${hit.placeCount - 1}` : "";
    entries.push({
      id: `placed:${hit.editorId.toLowerCase()}`,
      kind: "object",
      title: hit.name ?? hit.editorId,
      detail: `${hit.editorId} · ${hit.count}× · ${placeName(place)}${more}`,
      words: `${hit.editorId.toLowerCase()} ${wordsOf(hit.editorId)}`,
      target: { type: "object-at", place },
    });
  }
  return entries;
}

/** The files of the setup that are in no duel, as entries; those of a duel are in the index already. */
export function fileEntries(
  hits: readonly FileHit[],
  known: { paths: ReadonlySet<string>; modName: (folder: string) => string | null },
): SearchEntry[] {
  const entries: SearchEntry[] = [];
  for (const hit of hits) {
    if (known.paths.has(hit.path)) {
      continue;
    }
    const mod = hit.modId == null ? null : known.modName(hit.modId);
    entries.push({
      id: `file-of-setup:${hit.path}`,
      kind: "file",
      title: hit.path.split("/").pop() ?? hit.path,
      detail: mod === null ? hit.path : `${hit.path} · ${mod}`,
      words: hit.path,
      target: { type: "file", path: hit.path, mod },
    });
  }
  return entries;
}

/** The paths of the files the duels of a report name, lower case. */
export function duelPaths(duels: readonly RenderedDuel[]): Set<string> {
  const paths = new Set<string>();
  for (const { duel } of duels) {
    for (const file of duel.files ?? []) {
      paths.add(file.path.toLowerCase());
    }
  }
  return paths;
}
