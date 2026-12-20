// The place file (package 6): everything that goes on at one place, a cell
// outside or an interior, gathered from what the window already knows. Only
// the gathering is here, pure and without the window; the page that shows it
// and puts each item's fix beside it is `PlaceFile.tsx`. Nothing here decides
// anything: every item leads back to the decision component that owns it.

import { consoleCommand, placeKey, placeLabel } from "./game-check.ts";
import { testKey, testsAt } from "./game-check-tests.ts";
import type { BookPatch, PatchBook, PlaceCheck } from "./generated/patch-book";
import type {
  MapMarker,
  MapSpot,
  ObjectRef,
  PathConflict,
  PathStack,
  RenderedDuel,
  UnlaidPaths,
} from "./generated/rendered-report";
import { CELL } from "./map-places.ts";
import { type Move, movesOf } from "./moves.ts";
import {
  decisionAt,
  matchKey,
  type PatchChoices,
  spotKey,
  undecideSpot,
  withoutObjectKeys,
} from "./patch.ts";
import { PATHBUILD } from "./path-builds.ts";
import { pathFixKey, spellOut } from "./paths-between.ts";
import { type Restore, restoresOf } from "./restores.ts";

/** A place: a cell outside in a worldspace, or an interior cell by its editor ID. */
export type PlaceRef = MapSpot["location"];

/** Where two places are the same cell; case of names does not matter. */
export function samePlace(a: PlaceRef, b: PlaceRef): boolean {
  return placeId(a) === placeId(b);
}

/** A place's identity, in lower case, to compare and to key lists by. */
export function placeId(place: PlaceRef): string {
  return placeKey(place).toLowerCase();
}

/**
 * A point of a place as something the map can show: an object of the place
 * stands in for a collision, so that "Show on map" and "Show in 3D" can fly
 * to a move or a mesh as they do to a collision. Null for an interior, which
 * the map does not show.
 */
export function spotAtObject(
  place: PlaceRef,
  object: { name: string; position: readonly [number, number, number] | readonly number[] },
): MapSpot | null {
  if (place.type !== "exterior") {
    return null;
  }
  const [x, y, z] = object.position;
  if (![x, y, z].every((value) => typeof value === "number" && Number.isFinite(value))) {
    return null;
  }
  return {
    console: consoleCommand(place),
    finding: "",
    location: place,
    objects: object.name,
    position: [x as number, y as number, z as number],
  };
}

/** The first object of a place that uses one of these model files, by its model. */
export function objectOfModels<T extends { model: string }>(
  objects: readonly T[] | null | undefined,
  files: readonly string[],
): T | undefined {
  const wanted = new Set(files.map(modelKey));
  return (objects ?? []).find((object) => wanted.has(modelKey(object.model)));
}

/** The cell outside that a point lies in. */
export const cellAt = (units: number): number => Math.floor(units / CELL);

/** The cell outside at a map marker. */
export function placeOfMarker(world: string, marker: Pick<MapMarker, "position">): PlaceRef {
  return {
    type: "exterior",
    world,
    x: cellAt(marker.position[0]),
    y: cellAt(marker.position[1]),
  };
}

/** One spot of a collision at the place, with where its decision stands. */
export interface PlaceSpot {
  spot: MapSpot;
  /** Its key among the choices; null where it names no objects. */
  key: string | null;
  /** Whether a decision covers it, whichever way. */
  decided: boolean;
  /** Whether it is pinned to solve later. */
  pinned: boolean;
  /** The plugin the scan suggests to hide there, if one side is clear. */
  suggested: string | null;
}

/** One move of an object at the place. */
export interface PlaceMove {
  object: ObjectRef;
  move: Move;
}

/** One version taken back at the place. */
export interface PlaceRestore {
  object: ObjectRef;
  restore: Restore;
}

/** What the user found in the game at the place, per patch. */
export interface PlaceResult {
  patch: BookPatch;
  check: PlaceCheck;
  /** The id of the test place the result is about, where it is not the patch's own place. */
  test?: string;
}

/** Everything that goes on at one place. */
export interface PlaceFile {
  place: PlaceRef;
  id: string;
  /** The place in words, from its internal name. */
  label: string;
  /** The console command that takes the player there. */
  command: string;
  /** Collisions that are not doors. */
  spots: PlaceSpot[];
  /** Doors in the same doorway. */
  doors: PlaceSpot[];
  conflicts: PathConflict[];
  stacks: PathStack[];
  unlaid: UnlaidPaths[];
  moves: PlaceMove[];
  restores: PlaceRestore[];
  results: PlaceResult[];
}

/** What the place file is worked out from. */
export interface PlaceFileInput {
  place: PlaceRef;
  /** Every spot of the report. */
  spots: Iterable<MapSpot>;
  pathConflicts?: PathConflict[];
  pathStacks?: PathStack[];
  unlaidPaths?: UnlaidPaths[];
  /** The decisions, as every page reads them. */
  choices: PatchChoices;
  /** What is decided for a spot: the plugin that goes, null for both, undefined where open. */
  decisionOf: (spot: MapSpot) => string | null | undefined;
  /** The user's patches, for the results of looking in the game. */
  book: PatchBook | null;
  /** The worldspace of a move outside, which does not say where it is; the main one. */
  mainWorld: string | null;
  /** The pinned spots, by key. */
  pins: ReadonlySet<string>;
}

/**
 * The plugin the scan suggests to hide at a spot: the one whose parts it
 * marks as the ones to go, when they all belong to one plugin.
 */
export function suggestedPlugin(spot: MapSpot): string | null {
  const plugins = new Set(
    (spot.parts ?? []).filter((part) => part.suggested && part.hideable).map((part) => part.plugin),
  );
  const [only] = [...plugins];
  return plugins.size === 1 && only !== undefined ? only : null;
}

/** Whether a point (east, north) lies in the cell of an exterior place. */
function inCell(place: Extract<PlaceRef, { type: "exterior" }>, at: [number, number, number]) {
  return cellAt(at[0]) === place.x && cellAt(at[1]) === place.y;
}

/** Gathers everything the window knows about one place. */
export function placeFileOf(input: PlaceFileInput): PlaceFile {
  const { place } = input;
  const here = (location: PlaceRef) => samePlace(location, place);
  const entries: PlaceSpot[] = [];
  for (const spot of input.spots) {
    if (!here(spot.location)) {
      continue;
    }
    const key = spotKey(spot);
    entries.push({
      spot,
      key,
      decided: input.decisionOf(spot) !== undefined,
      pinned: key !== null && input.pins.has(key),
      suggested: suggestedPlugin(spot),
    });
  }
  const isDoor = (entry: PlaceSpot) => entry.spot.kind === "door" || entry.spot.doors != null;
  const moves: PlaceMove[] = [];
  for (const { object, move } of movesOf(input.choices).values()) {
    const at =
      place.type === "interior"
        ? move.cell !== null && move.cell.toLowerCase() === place.cell.toLowerCase()
        : move.cell === null &&
          (input.mainWorld == null ||
            input.mainWorld.toLowerCase() === place.world.toLowerCase()) &&
          inCell(place, move.at);
    if (at) {
      moves.push({ object, move });
    }
  }
  const restores: PlaceRestore[] = [];
  for (const { object, restore } of restoresOf(input.choices).values()) {
    const at =
      place.type === "interior"
        ? restore.cell !== null && restore.cell.toLowerCase() === place.cell.toLowerCase()
        : restore.cell === null &&
          input.mainWorld?.toLowerCase() === place.world.toLowerCase() &&
          inCell(place, restore.at);
    if (at) {
      restores.push({ object, restore });
    }
  }
  const key = placeKey(place);
  const results: PlaceResult[] = [];
  for (const patch of input.book?.patches ?? []) {
    const check = patch.checks?.[key];
    if (check !== undefined) {
      results.push({ patch, check });
    }
    for (const test of testsAt(key)) {
      const own = patch.checks?.[testKey(test.id)];
      if (own !== undefined) {
        results.push({ patch, check: own, test: test.id });
      }
    }
  }
  return {
    place,
    id: placeId(place),
    label: placeName(place),
    command: consoleCommand(place),
    spots: entries.filter((entry) => !isDoor(entry)),
    doors: entries.filter(isDoor),
    conflicts: (input.pathConflicts ?? []).filter((each) => here(each.location)),
    stacks: (input.pathStacks ?? []).filter((each) => here(each.location)),
    unlaid: (input.unlaidPaths ?? []).filter((each) => here(each.location)),
    moves,
    restores,
    results,
  };
}

/** A place in words: an interior by its name spelt out, outside by world and cell. */
export function placeName(place: PlaceRef): string {
  return place.type === "interior"
    ? spellOut(place.cell)
    : placeLabel({ type: "exterior", world: place.world, x: place.x, y: place.y });
}

/**
 * Whether the choices keep paths for the place of `unlaid`: built for its
 * mod, or laid anew for the whole place (ADR 0118).
 */
export function isLaid(unlaid: UnlaidPaths, choices: PatchChoices): boolean {
  const { location } = unlaid;
  const place =
    location.type === "exterior" ? `${location.world} ${location.x},${location.y}` : location.cell;
  const owners = new Set(["relay", unlaid.plugin?.toLowerCase()]);
  return Object.entries(choices).some(([key, value]) => {
    if (value === null || !key.startsWith(PATHBUILD)) {
      return false;
    }
    const [owner, ...rest] = key.slice(PATHBUILD.length).split("|");
    return owner !== undefined && owners.has(owner) && rest.join("|") === place.toLowerCase();
  });
}

/**
 * The choices with whatever decides a spot taken back, wherever it comes
 * from: the spot's own choice, the choice for its whole pair, or parts of
 * it hidden on their own. The pair's choice takes the other spots of the
 * pair back with it.
 */
export function takeBackSpot(choices: PatchChoices, spot: MapSpot): PatchChoices {
  const key = spotKey(spot);
  let next = key === null ? { ...choices } : undecideSpot(choices, key);
  delete next[spot.finding];
  if (decisionAt(next, spot.finding, key, spot.parts ?? []) !== undefined) {
    next = withoutObjectKeys(
      next,
      new Set((spot.parts ?? []).map((part) => matchKey(part.object))),
    );
  }
  return next;
}

/** Where the decision of a spot comes from: its own choice, its pair's, or hidden parts. */
export function decisionSource(
  choices: PatchChoices,
  spot: MapSpot,
): "spot" | "pair" | "parts" | null {
  const key = spotKey(spot);
  if (key !== null && key in choices) {
    return "spot";
  }
  if (spot.finding in choices) {
    return "pair";
  }
  return decisionAt(choices, spot.finding, key, spot.parts ?? []) === undefined ? null : "parts";
}

/** How many things at the place are still open for the user. */
export function openCount(file: PlaceFile, choices: PatchChoices): number {
  const spots = [...file.spots, ...file.doors].filter((entry) => !entry.decided).length;
  const paths = file.conflicts.filter(
    (each) => each.state?.type === "broken" && !(pathFixKey(each.navmesh) in choices),
  ).length;
  return spots + paths + file.unlaid.filter((each) => !isLaid(each, choices)).length;
}

/** Whether nothing at all is known about the place. */
export function isQuiet(file: PlaceFile): boolean {
  return (
    file.spots.length +
      file.doors.length +
      file.conflicts.length +
      file.stacks.length +
      file.unlaid.length +
      file.moves.length +
      file.restores.length +
      file.results.length ===
    0
  );
}

/** A model path as the game spells it for comparing: lower case, forward slashes, below `meshes/`. */
export function modelKey(path: string): string {
  const flat = path
    .trim()
    .toLowerCase()
    .replaceAll("\\", "/")
    .replace(/^data\//, "");
  return flat.startsWith("meshes/") ? flat : `meshes/${flat}`;
}

/** A duel whose files include models standing at a place. */
export interface PlaceDuel {
  rendered: RenderedDuel;
  /** The files of the duel that are models at the place, as the duel spells them. */
  files: string[];
}

/**
 * The duels over files that are models of objects at a place: which of the
 * mods' versions of those meshes wins there is what these decide.
 */
export function duelsAtModels(duels: RenderedDuel[], models: Iterable<string>): PlaceDuel[] {
  const wanted = new Set([...models].filter((model) => model !== "").map(modelKey));
  if (wanted.size === 0) {
    return [];
  }
  const found: PlaceDuel[] = [];
  for (const rendered of duels) {
    const files = (rendered.duel.files ?? [])
      .filter((file) => file.topic === "meshes" && wanted.has(modelKey(file.path)))
      .map((file) => file.path);
    if (files.length > 0) {
      found.push({ rendered, files });
    }
  }
  return found;
}

/** A place with what is still open there. */
export interface BusyPlace {
  place: PlaceRef;
  open: number;
}

/**
 * The places that have something open, the busiest first: spots nobody
 * decided, broken paths nobody decided about, and things placed without
 * paths.
 */
export function placesWithWork(
  input: Omit<PlaceFileInput, "place" | "book" | "mainWorld" | "pins">,
): BusyPlace[] {
  const found = new Map<string, BusyPlace>();
  const add = (place: PlaceRef) => {
    const id = placeId(place);
    const entry = found.get(id) ?? { place, open: 0 };
    entry.open += 1;
    found.set(id, entry);
  };
  for (const spot of input.spots) {
    if (input.decisionOf(spot) === undefined) {
      add(spot.location);
    }
  }
  for (const each of input.pathConflicts ?? []) {
    if (each.state?.type === "broken" && !(pathFixKey(each.navmesh) in input.choices)) {
      add(each.location);
    }
  }
  for (const each of input.unlaidPaths ?? []) {
    if (!isLaid(each, input.choices)) {
      add(each.location);
    }
  }
  return [...found.values()].sort(
    (a, b) => b.open - a.open || placeName(a.place).localeCompare(placeName(b.place)),
  );
}

/**
 * Every place the report knows something about, the ones with the most
 * still open first: where to read objects to learn which models stand
 * where.
 */
export function knownPlaces(
  input: Omit<PlaceFileInput, "place" | "book" | "mainWorld" | "pins">,
): PlaceRef[] {
  const places = new Map<string, PlaceRef>();
  for (const { place } of placesWithWork(input)) {
    places.set(placeId(place), place);
  }
  const all = [
    ...[...input.spots].map((spot) => spot.location),
    ...(input.pathConflicts ?? []).map((each) => each.location),
    ...(input.pathStacks ?? []).map((each) => each.location),
    ...(input.unlaidPaths ?? []).map((each) => each.location),
  ];
  for (const place of all) {
    if (!places.has(placeId(place))) {
      places.set(placeId(place), place);
    }
  }
  return [...places.values()];
}
