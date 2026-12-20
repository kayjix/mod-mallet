// The check list for the game, after a patch is written (ADR 0116 spirit,
// package 9.1 of the plan).
//
// Nothing a patch writes is proven until someone has stood in the game
// at the place. The list has one row per place the patch changes: the
// console command that takes the player there, what the patch did there,
// and what to look for. The user ticks a place as fine or not fine with a
// note; the result is kept in the patch book, per patch and place key.
// This module only works out the rows and the book's changes; the texts are
// in `game-check-texts.ts` and the page that shows them in `game-check.tsx`.

import type { BookPatch, PlaceCheck } from "./generated/patch-book";
import type { MapSpot, ObjectRef, Patch, RenderedReport } from "./generated/rendered-report";
import { CELL } from "./map-places.ts";
import { movesOf } from "./moves.ts";
import { matchKey, type PatchChoices, spotKey } from "./patch.ts";
import { stateOf } from "./patch-names.ts";
import { PATHBUILD, readPathBuild } from "./path-builds.ts";
import { PATHEDIT, readPathEdit } from "./path-edits.ts";
import { PATHFIX, readPathDecision } from "./paths-between.ts";
import { isRestoreKey, objectOfRestoreKey } from "./restores.ts";
import { PATHWORLD, readWorldChoice } from "./world-choice.ts";

/** What a patch did at a place, as far as the player can see it. */
export type CheckKind =
  | "hidden"
  | "doors"
  | "moved"
  | "restored"
  | "pathsRepaired"
  | "pathsBuilt"
  | "pathsEdited"
  | "doorPaths";

/** The kinds in the order the list names them. */
export const CHECK_KINDS: CheckKind[] = [
  "hidden",
  "doors",
  "moved",
  "restored",
  "pathsRepaired",
  "pathsBuilt",
  "pathsEdited",
  "doorPaths",
];

/** One kind of change at a place, with how many things it is about. */
export interface CheckChange {
  kind: CheckKind;
  count: number;
}

/** A place the game's console can take the player to. */
export type CheckPlace =
  | { type: "interior"; cell: string }
  | { type: "exterior"; world: string; x: number; y: number }
  /** Objects hidden on their own that no spot places: no console command takes the player there. */
  | { type: "unplaced"; plugin: string };

/** One row of the list. */
export interface CheckRow {
  /** The place's key: `cell:<editor id>` or `<world>|x,y`, as the repairs by themselves key a place. */
  key: string;
  place: CheckPlace;
  /** The place in words. */
  label: string;
  /** The console command that takes the player there. */
  command: string;
  changes: CheckChange[];
  /** The ticked decisions of the patch that make the changes here. */
  decisions: string[];
  /** The changes as a short text that is the same for the same changes. */
  signature: string;
}

/** The key of a place. */
export function placeKey(place: CheckPlace): string {
  switch (place.type) {
    case "interior":
      return `cell:${place.cell}`;
    case "exterior":
      return `${place.world}|${place.x},${place.y}`;
    case "unplaced":
      return `objects:${place.plugin}`;
  }
}

/** The console command that takes the player to a place. */
export function consoleCommand(place: CheckPlace): string {
  switch (place.type) {
    case "interior":
      return `coc ${place.cell}`;
    case "exterior":
      return `cow ${place.world} ${place.x} ${place.y}`;
    case "unplaced":
      return "";
  }
}

/** A place in words: an interior by its name, outside by world and cell. */
export function placeLabel(place: CheckPlace): string {
  switch (place.type) {
    case "interior":
      return place.cell;
    case "exterior":
      return `${place.world} ${place.x}, ${place.y}`;
    case "unplaced":
      return place.plugin;
  }
}

const placeOfSpot = (location: MapSpot["location"]): CheckPlace =>
  location.type === "interior"
    ? { type: "interior", cell: location.cell }
    : { type: "exterior", world: location.world, x: location.x, y: location.y };

/** The cell a point outside lies in. */
const cellAt = (value: number) => Math.floor(value / CELL);

/** The main world of a scan: the one marked so, else Tamriel, else the first; null where the scan knows no world. */
export function mainWorldOf(report: RenderedReport): string | null {
  const worlds = report.map?.worlds ?? [];
  return (
    worlds.find((world) => world.main === true)?.name ??
    worlds.find((world) => world.name === "Tamriel")?.name ??
    worlds[0]?.name ??
    null
  );
}

/** The world used where none of the scan's data places a cell: the main one; Tamriel only where the scan lists no world at all. */
function defaultWorld(report: RenderedReport): string {
  return mainWorldOf(report) ?? "Tamriel";
}

/** Names the mod of a plugin; the plugin itself where none is known. */
export type ModOf = (plugin: string) => string;

/**
 * The world a cell outside lies in, for the console's `cow` command, looked
 * up in the scan's data: the worlds in which mods place objects in that cell
 * (the one where the object's own mod places some first, then the main one,
 * then the one with most objects there), else the worlds whose bounds hold the
 * cell, else the main world.
 */
export function worldOfCell(
  report: RenderedReport,
  x: number,
  y: number,
  plugin?: string,
  modOf?: ModOf,
): string {
  const worlds = report.map?.worlds ?? [];
  const owners = report.map?.owners ?? [];
  const wanted = new Set(
    plugin === undefined ? [] : [plugin.toLowerCase(), (modOf?.(plugin) ?? plugin).toLowerCase()],
  );
  const scored = worlds.flatMap((world) => {
    const cell = (world.cells ?? []).find((each) => each.x === x && each.y === y);
    if (cell === undefined) {
      return [];
    }
    const own = (cell.owners ?? []).some((owner) =>
      wanted.has((owners[owner] ?? "").toLowerCase()),
    );
    return [{ name: world.name, own, main: world.main === true, objects: cell.objects }];
  });
  const best = scored.sort(
    (a, b) =>
      Number(b.own) - Number(a.own) ||
      Number(b.main) - Number(a.main) ||
      b.objects - a.objects ||
      a.name.localeCompare(b.name),
  )[0];
  if (best !== undefined) {
    return best.name;
  }
  const bounded = worlds.filter(
    (world) =>
      world.bounds !== null &&
      world.bounds !== undefined &&
      x >= world.bounds.west &&
      x <= world.bounds.east &&
      y >= world.bounds.south &&
      y <= world.bounds.north,
  );
  return (
    bounded.find((world) => world.main === true)?.name ?? bounded[0]?.name ?? defaultWorld(report)
  );
}

/** Where every object of a spot stands, by the object's {@link matchKey}. */
function spotsOfObjects(report: RenderedReport): Map<string, MapSpot> {
  const found = new Map<string, MapSpot>();
  for (const spot of report.map?.spots ?? []) {
    for (const part of spot.parts ?? []) {
      const key = matchKey(part.object);
      if (!found.has(key)) {
        found.set(key, spot);
      }
    }
  }
  return found;
}

/** The object a key of the form `<prefix>:<plugin>|<id>` names. */
function objectOfKey(key: string): ObjectRef | null {
  const bar = key.lastIndexOf("|");
  const colon = key.indexOf(":");
  const localId = Number(key.slice(bar + 1));
  if (colon < 0 || bar <= colon || !Number.isInteger(localId)) {
    return null;
  }
  return { plugin: key.slice(colon + 1, bar), localId };
}

/** The place a repair's world or interior name and middle point stand for. */
function placeOfRepair(place: string, centre: [number, number] | null | undefined): CheckPlace {
  return centre === null || centre === undefined
    ? { type: "interior", cell: place }
    : { type: "exterior", world: place, x: cellAt(centre[0]), y: cellAt(centre[1]) };
}

/** Collects the rows, one per place key. */
class Rows {
  readonly rows = new Map<string, CheckRow>();

  add(place: CheckPlace, kind: CheckKind, count: number): void {
    const key = placeKey(place);
    const row = this.rows.get(key) ?? {
      key,
      place,
      label: placeLabel(place),
      command: consoleCommand(place),
      changes: [],
      decisions: [],
      signature: "",
    };
    const known = row.changes.find((change) => change.kind === kind);
    if (known === undefined) {
      row.changes.push({ kind, count });
    } else {
      known.count += count;
    }
    this.rows.set(key, row);
  }
}

/**
 * The rows of the check list of a patch as it is written: one per place
 * where it hides, moves, brings back or repairs something, sorted by the
 * place's name. `ticked` is the patch's ticked decisions; they say which
 * decisions to take back where a place is not fine.
 */
export function checkListOf(
  report: RenderedReport,
  written: Patch,
  ticked: PatchChoices,
  modOf?: ModOf,
): CheckRow[] {
  const rows = new Rows();
  const where = spotsOfObjects(report);
  const exteriorOf = (point: readonly number[], plugin: string): CheckPlace => {
    const x = cellAt(point[0] ?? 0);
    const y = cellAt(point[1] ?? 0);
    return { type: "exterior", world: worldOfCell(report, x, y, plugin, modOf), x, y };
  };

  // Objects hidden at collision spots and passages; doors of stacked doors apart.
  for (const part of written.parts) {
    for (const object of part.objects) {
      const spot = where.get(matchKey(object));
      if (spot !== undefined) {
        rows.add(placeOfSpot(spot.location), spot.doors ? "doors" : "hidden", 1);
      } else {
        // No spot places it: one row for the mod's objects hidden on their own.
        rows.add({ type: "unplaced", plugin: object.plugin }, "hidden", 1);
      }
    }
  }

  // Moves, doors merged into one, and objects of the game brought back.
  for (const move of written.moves?.moves ?? []) {
    const spot = where.get(matchKey(move.object));
    const place: CheckPlace =
      move.cell !== null && move.cell !== undefined
        ? { type: "interior", cell: move.cell }
        : spot !== undefined
          ? placeOfSpot(spot.location)
          : exteriorOf(move.from, move.object.plugin);
    const kind: CheckKind =
      move.restore !== null && move.restore !== undefined
        ? "restored"
        : move.teleport !== null && move.teleport !== undefined
          ? "doors"
          : "moved";
    rows.add(place, kind, 1);
  }

  // Paths: repaired by themselves or by choice, doors re-attached, built,
  // repaired between mods, edited by hand.
  const repairs = written.repairs;
  for (const each of repairs?.places ?? []) {
    const place = placeOfRepair(each.place, each.centre);
    const doors = each.doors?.length ?? 0;
    if (doors > 0) {
      rows.add(place, "doorPaths", doors);
    }
    if (each.every === true) {
      rows.add(place, "pathsRepaired", 1);
    } else if (each.navmeshes.length > 0) {
      rows.add(place, "pathsRepaired", each.navmeshes.length);
    }
  }
  for (const each of repairs?.between ?? []) {
    rows.add(placeOfSpot(each.location), "pathsRepaired", 1);
  }
  for (const each of repairs?.builds ?? []) {
    rows.add(placeOfSpot(each.location), "pathsBuilt", Math.max(1, each.objects.length));
  }
  for (const each of repairs?.edits ?? []) {
    rows.add(placeOfSpot(each.location), "pathsEdited", 1);
  }

  // Which decisions make the changes at each place.
  const finding = new Map<string, MapSpot[]>();
  const bySpotKey = new Map<string, MapSpot>();
  for (const spot of report.map?.spots ?? []) {
    finding.set(spot.finding, [...(finding.get(spot.finding) ?? []), spot]);
    const key = spotKey(spot);
    if (key !== null) {
      bySpotKey.set(key, spot);
    }
  }
  const moves = movesOf(ticked);
  for (const [key, value] of Object.entries(ticked)) {
    const places = placesOfDecision(key, value, { exteriorOf, where, finding, bySpotKey, moves });
    for (const place of places) {
      const row = rows.rows.get(placeKey(place));
      if (row !== undefined && !row.decisions.includes(key)) {
        row.decisions.push(key);
      }
    }
  }

  return [...rows.rows.values()]
    .map((row) => {
      const changes = CHECK_KINDS.flatMap((kind) => row.changes.filter((c) => c.kind === kind));
      return {
        ...row,
        changes,
        decisions: row.decisions.sort(),
        signature: changes.map((change) => `${change.kind}:${change.count}`).join(","),
      };
    })
    .sort((a, b) => a.label.localeCompare(b.label) || a.key.localeCompare(b.key));
}

interface Finders {
  exteriorOf: (point: readonly number[], plugin: string) => CheckPlace;
  where: Map<string, MapSpot>;
  finding: Map<string, MapSpot[]>;
  bySpotKey: Map<string, MapSpot>;
  moves: ReturnType<typeof movesOf>;
}

/** The places one decision of the patch has an effect at, as far as they can be told. */
function placesOfDecision(key: string, value: string | null, find: Finders): CheckPlace[] {
  const spot = find.bySpotKey.get(key);
  if (spot !== undefined) {
    return [placeOfSpot(spot.location)];
  }
  if (key.startsWith(PATHFIX)) {
    const decision = readPathDecision(value);
    return decision?.type === "repair" ? [placeOfSpot(decision.choice.location)] : [];
  }
  if (key.startsWith(PATHBUILD)) {
    const build = readPathBuild(value);
    return build === null ? [] : [placeOfSpot(build.location)];
  }
  if (key.startsWith(PATHWORLD)) {
    const choice = readWorldChoice(value);
    return choice === null ? [] : [placeOfSpot(choice.location)];
  }
  if (key.startsWith(PATHEDIT)) {
    const edit = readPathEdit(value);
    return edit === null ? [] : [placeOfSpot(edit.location)];
  }
  if (key.startsWith("move:") || isRestoreKey(key) || key.startsWith("object:")) {
    const object = isRestoreKey(key) ? objectOfRestoreKey(key) : objectOfKey(key);
    if (object === null) {
      return [];
    }
    const at = find.where.get(matchKey(object));
    if (at !== undefined) {
      return [placeOfSpot(at.location)];
    }
    const cell = jsonField(value, "cell");
    const point = jsonPoint(value) ?? find.moves.get(matchKey(object))?.move.at ?? null;
    if (typeof cell === "string") {
      return [{ type: "interior", cell }];
    }
    if (point !== null) {
      return [find.exteriorOf(point, object.plugin)];
    }
    // An object hidden on its own that no spot places.
    return key.startsWith("object:") ? [{ type: "unplaced", plugin: object.plugin }] : [];
  }
  // A collision decided as a whole: every place of its spots.
  return (find.finding.get(key) ?? []).map((each) => placeOfSpot(each.location));
}

function jsonField(value: string | null, field: string): unknown {
  if (value === null) {
    return undefined;
  }
  try {
    const parsed: unknown = JSON.parse(value);
    return typeof parsed === "object" && parsed !== null
      ? (parsed as Record<string, unknown>)[field]
      : undefined;
  } catch {
    return undefined;
  }
}

function jsonPoint(value: string | null): [number, number] | null {
  const at = jsonField(value, "at");
  return Array.isArray(at) && typeof at[0] === "number" && typeof at[1] === "number"
    ? [at[0], at[1]]
    : null;
}

/** Where a row stands. */
export type CheckState =
  | { status: "open" }
  | { status: "fine"; check: PlaceCheck }
  | { status: "notFine"; check: PlaceCheck }
  /** Checked, but the patch changed there since. */
  | { status: "stale"; check: PlaceCheck };

/** What the patch book says about a row. */
export function stateOfRow(row: CheckRow, patch: BookPatch): CheckState {
  const check = patch.checks?.[row.key];
  if (check === undefined) {
    return { status: "open" };
  }
  if (check.changes !== row.signature) {
    return { status: "stale", check };
  }
  return { status: check.fine ? "fine" : "notFine", check };
}

/** The counts of a list: how many are fine, not fine, still open (stale ones count as open). */
export function summaryOf(
  rows: CheckRow[],
  patch: BookPatch,
): { total: number; fine: number; notFine: number; open: number } {
  let fine = 0;
  let notFine = 0;
  for (const row of rows) {
    const state = stateOfRow(row, patch).status;
    fine += state === "fine" ? 1 : 0;
    notFine += state === "notFine" ? 1 : 0;
  }
  return { total: rows.length, fine, notFine, open: rows.length - fine - notFine };
}

/** The patch with the result of looking at a row; an empty note is left out. */
export function withCheck(
  patch: BookPatch,
  row: CheckRow,
  fine: boolean,
  note: string,
  now: number,
): BookPatch {
  const trimmed = note.trim();
  const check: PlaceCheck = {
    fine,
    at: now,
    changes: row.signature,
    ...(trimmed === "" ? {} : { note: trimmed }),
  };
  return { ...patch, checks: { ...(patch.checks ?? {}), [row.key]: check } };
}

/** The patch without the result for a place, to look again. */
export function withoutCheck(patch: BookPatch, key: string): BookPatch {
  const { [key]: _gone, ...rest } = patch.checks ?? {};
  return { ...patch, checks: rest };
}

/**
 * The patch with the changes at a row taken back: its decisions unticked,
 * and the result dropped, as there is nothing left to look at there. A
 * decision that covers other places too (a collision decided as a whole)
 * is unticked for all of them.
 */
export function withTakenBack(patch: BookPatch, row: CheckRow): BookPatch {
  const unticked = [...new Set([...(patch.unticked ?? []), ...row.decisions])];
  return withoutCheck({ ...patch, unticked }, row.key);
}

/**
 * The decisions of the patch that show as checked in the game: those of
 * rows that are fine, with the day it was.
 */
export function checkedDecisions(rows: CheckRow[], patch: BookPatch): Map<string, number> {
  const found = new Map<string, number>();
  for (const row of rows) {
    const state = stateOfRow(row, patch);
    if (state.status === "fine") {
      for (const key of row.decisions) {
        found.set(key, Math.max(found.get(key) ?? 0, state.check.at));
      }
    }
  }
  return found;
}

/**
 * The places of the patch a visit in the game found fine, by place key, with
 * the day: what a page goes by where the decision at a place is kept under
 * another key than its spot's.
 */
export function checkedPlaces(rows: CheckRow[], patch: BookPatch): Map<string, number> {
  const found = new Map<string, number>();
  for (const row of rows) {
    const state = stateOfRow(row, patch);
    if (state.status === "fine") {
      found.set(row.key, Math.max(found.get(row.key) ?? 0, state.check.at));
    }
  }
  return found;
}

/** The latest of the days (Unix milliseconds) in `days` that `keys` have, if any has one. */
export function latestCheck(
  days: ReadonlyMap<string, number>,
  keys: readonly string[],
): number | null {
  let latest: number | null = null;
  for (const key of keys) {
    const day = days.get(key);
    if (day !== undefined && (latest === null || day > latest)) {
      latest = day;
    }
  }
  return latest;
}

/**
 * Whether the check list of `patch` is worth working out: never before a
 * scan has a report, as there is nothing to list it against. With "installed"
 * it also waits for the report to carry its mods and the patch to be in the
 * game.
 */
export function checksWanted(
  report: RenderedReport | null,
  patch: BookPatch | undefined,
  only: "checked" | "installed",
): boolean {
  if (report === null || patch === undefined) {
    return false;
  }
  return only === "checked"
    ? Object.keys(patch.checks ?? {}).length > 0
    : patch.off !== true && Array.isArray(report.mods) && stateOf(report, patch) === "in-game";
}
