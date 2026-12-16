// Which models stand at which places, as far as the window has read them
// (package 6): every time a 3D view or the place file reads the objects of a
// place, the models found there are noted, so that an asset can say where it
// is used and an object where its assets come from. Nothing is read for this
// on its own; it only remembers what was read anyway, until the setup changes.

import { useSyncExternalStore } from "react";
import type { AreaObjects } from "./generated/area-objects";
import { cellAt, modelKey, type PlaceRef, placeId } from "./place-file.ts";

/** What was read at one place. */
interface Seen {
  place: PlaceRef;
  /** How many objects use each model, by {@link modelKey}. */
  models: Map<string, number>;
}

const seen = new Map<string, Seen>();
const listeners = new Set<() => void>();
let version = 0;

function changed(): void {
  version += 1;
  for (const listener of listeners) {
    listener();
  }
}

/**
 * Notes the models of objects read at one place, replacing what was noted
 * for that place before.
 */
export function noteModels(place: PlaceRef, models: Iterable<string>): void {
  seen.set(placeId(place), { place, models: countOf(models) });
  changed();
}

/**
 * Notes what a reading of an area or an interior cell found: an interior
 * under its cell, objects outside under the cell each stands in. An area
 * only partly covers a cell, so its cells are added to, not replaced.
 */
export function noteArea(found: AreaObjects | null, interior: boolean): void {
  if (found === null) {
    return;
  }
  if (interior) {
    noteModels(
      { type: "interior", cell: found.world },
      found.objects.map((object) => object.model),
    );
    return;
  }
  const cells = new Map<string, { place: PlaceRef; models: string[] }>();
  for (const object of found.objects) {
    const place: PlaceRef = {
      type: "exterior",
      world: found.world,
      x: cellAt(object.position[0]),
      y: cellAt(object.position[1]),
    };
    const id = placeId(place);
    const cell = cells.get(id) ?? { place, models: [] };
    cell.models.push(object.model);
    cells.set(id, cell);
  }
  for (const [id, cell] of cells) {
    // A cell read again would count its objects twice: each model keeps the larger of the readings.
    const merged = new Map(seen.get(id)?.models ?? []);
    for (const [key, count] of countOf(cell.models)) {
      merged.set(key, Math.max(merged.get(key) ?? 0, count));
    }
    seen.set(id, { place: cell.place, models: merged });
  }
  changed();
}

/** How many times each model is in a list, by {@link modelKey}. */
function countOf(models: Iterable<string>): Map<string, number> {
  const counts = new Map<string, number>();
  for (const model of models) {
    if (model !== "") {
      const key = modelKey(model);
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
  }
  return counts;
}

/** A place where a model stands, and how many objects use it there. */
export interface ModelPlace {
  place: PlaceRef;
  count: number;
}

/** The places read so far where objects use `model` (a path below the data directory). */
export function placesOfModel(model: string): ModelPlace[] {
  const key = modelKey(model);
  const found: ModelPlace[] = [];
  for (const { place, models } of seen.values()) {
    const count = models.get(key);
    if (count !== undefined) {
      found.push({ place, count });
    }
  }
  return found.sort((a, b) => b.count - a.count);
}

/** The models noted at a place, with how many objects use each. */
export function modelsAt(place: PlaceRef): Map<string, number> {
  return seen.get(placeId(place))?.models ?? new Map();
}

/** How many places were read so far. */
export const placesRead = (): number => seen.size;

/** Forgets everything noted, as when the setup changed. */
export function forgetModels(): void {
  seen.clear();
  changed();
}

/** Re-renders when something was noted; the value only changes then. */
export function useModelUses(): number {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => version,
    () => version,
  );
}

/** Notes that a place was looked at, also where nothing was found there. */
export function markRead(place: PlaceRef): void {
  const id = placeId(place);
  if (!seen.has(id)) {
    seen.set(id, { place, models: new Map() });
    changed();
  }
}

/** Whether the objects of a place were read. */
export const hasRead = (place: PlaceRef): boolean => seen.has(placeId(place));
