// Why an object is hidden, moved or kept (ADR 0102): every object explains
// itself, from the same snapshot of the decisions every page reads (ADR
// 0081).
//
// The decisions say what is hidden, but many objects are hidden "on their
// own" (an `object:` choice), which says nothing about why: hidden by hand,
// with one mod's objects around a spot, taken along by the magic wand, or
// left over from a collision that is gone since (its partner's mod was
// removed). The window now keeps a note beside the decisions for the ways
// it hides objects on their own for a reason (`hiddenWith` in the book);
// for what was hidden before there were notes, an object close to a
// decided spot of its own mod counts as hidden around that spot.
//
// Pure, so that the tests replay it without a window.

import type { Decisions, PatchRef } from "./decisions.ts";
import type { HiddenWith } from "./generated/patch-book";
import type { MapPassage, MapSpot, ObjectRef } from "./generated/rendered-report";
import { moveKey } from "./moves.ts";
import { decisionAt, keyOf, matchKey, type PatchChoices, spotKey } from "./patch.ts";

/** What an object's decision is about, from its cause's point of view. */
export type Reason =
  /** Hidden by the decision of its spot. */
  | "spot"
  /** Hidden by the decision of its two mods as a whole. */
  | "pair"
  /** Hidden by stacked doors merged into another door (ADR 0067). */
  | "door"
  /** Hidden by the decision of its passage as a whole (ADR 0072). */
  | "passage"
  /** Hidden with one mod's objects around a spot. */
  | "around"
  /** Hidden together with another object, as the magic wand took it along. */
  | "together"
  /** Left hidden when a decision was taken back for another object only. */
  | "decision"
  /** Hidden on its own, picked by hand in a 3D view. */
  | "hand"
  /** Hidden on its own, where a collision still names it; how, no note says. */
  | "own"
  /** Hidden on its own, where no collision involves it any more. */
  | "orphan"
  /** Moved a little to one side (ADR 0060). */
  | "moved"
  /** Kept: its spot keeps both, the other side goes, or it was shown again on purpose. */
  | "kept"
  /**
   * Left standing by its passage's decision, which gave up its side: the
   * game relies on it (ADR 0046, 0072).
   */
  | "held"
  /** Nothing decided about it. */
  | "none";

/** Why an object is hidden, moved or kept. */
export interface Provenance {
  /** What the patch does to it. */
  state: "hidden" | "moved" | "kept" | "shown";
  reason: Reason;
  /** The key of the choice that makes it, among the decisions; null where none does. */
  key: string | null;
  /** The patches that make that choice, the one that counts last. */
  patches: PatchRef[];
  /** The spot of a collision it belongs to, or was hidden around. */
  spot: MapSpot | null;
  /** The passage it belongs to (ADR 0072). */
  passage: MapPassage | null;
  /** The object it was taken along with, for {@link Reason} "together". */
  with: ObjectRef | null;
  /** Whether a collision still involves it: a spot or a passage names it. */
  conflict: boolean;
  /** Whether its spot is pinned to solve later (ADR 0050). */
  pinned: boolean;
  /**
   * Whether the decision is larger than the object: its pair's or its
   * passage's, which showing it again takes back for it only.
   */
  wider: boolean;
  /** Whether the reason is told from where it stands, not from a note (objects hidden before notes). */
  guessed: boolean;
}

/** Where an object stands, as the 3D view that picked it knows. */
export interface Whereabouts {
  /** The worldspace or interior cell. */
  place: string;
  interior: boolean;
  /** In game units. */
  position: readonly number[];
}

/** Game units in a metre. */
const UNITS_PER_METRE = 70;

/**
 * How far around a decided spot an object hidden on its own, without a
 * note, counts as hidden with it: as far as the "around" tool reached
 * (ADR 0095) before the magic wand took its place (ADR 0103).
 */
export const NEAR_SPOT = 40 * UNITS_PER_METRE;

/** The spots that name an object, with their findings. */
function spotsNaming(spots: Map<string, MapSpot[]>, object: ObjectRef): MapSpot[] {
  const match = matchKey(object);
  const found: MapSpot[] = [];
  for (const list of spots.values()) {
    for (const spot of list) {
      if ((spot.parts ?? []).some((part) => matchKey(part.object) === match)) {
        found.push(spot);
      }
    }
  }
  return found;
}

/** A spot by its key. */
function spotByKey(spots: Map<string, MapSpot[]>, key: string): MapSpot | null {
  for (const list of spots.values()) {
    for (const spot of list) {
      if (spotKey(spot) === key) {
        return spot;
      }
    }
  }
  return null;
}

/**
 * The spot a note's key names: a spot by its key, or, for a decision of a
 * whole pair, the spot of that finding among `named` (else its first).
 */
function noteSpot(
  spots: Map<string, MapSpot[]>,
  key: string,
  named: readonly MapSpot[],
): MapSpot | null {
  return (
    spotByKey(spots, key) ??
    named.find((spot) => spot.finding === key) ??
    spots.get(key)?.[0] ??
    null
  );
}

/** Whether a spot stands in the place of `where`. */
function inPlace(spot: MapSpot, where: Whereabouts): boolean {
  const { location } = spot;
  return where.interior
    ? location.type === "interior" && location.cell.toLowerCase() === where.place.toLowerCase()
    : location.type === "exterior" && location.world.toLowerCase() === where.place.toLowerCase();
}

/** Where a spot stands, if it says. */
function positionOf(spot: MapSpot): readonly number[] | null {
  return spot.position ?? null;
}

/**
 * The decided spot nearest to an object hidden on its own, within
 * {@link NEAR_SPOT}, whose decision hides the object's mod there: the spot
 * it was most likely hidden around, before the window kept notes.
 */
export function nearestDecidedSpot(
  decisions: Decisions,
  object: ObjectRef,
  where: Whereabouts,
): MapSpot | null {
  const plugin = object.plugin.toLowerCase();
  let best: { spot: MapSpot; distance: number } | null = null;
  for (const list of decisions.spots.values()) {
    for (const spot of list) {
      const at = positionOf(spot);
      if (at === null || !inPlace(spot, where)) {
        continue;
      }
      const decided = decisions.decisionOf(spot);
      if (typeof decided !== "string" || decided.toLowerCase() !== plugin) {
        continue;
      }
      const distance = Math.hypot(
        (at[0] ?? 0) - (where.position[0] ?? 0),
        (at[1] ?? 0) - (where.position[1] ?? 0),
        (at[2] ?? 0) - (where.position[2] ?? 0),
      );
      if (distance <= NEAR_SPOT && (best === null || distance < best.distance)) {
        best = { spot, distance };
      }
    }
  }
  return best?.spot ?? null;
}

/** The object a note's key names, for one taken along: `plugin:localId`. */
function objectOfNote(key: string): ObjectRef | null {
  const colon = key.lastIndexOf(":");
  const localId = Number(key.slice(colon + 1));
  return colon > 0 && Number.isInteger(localId) ? { plugin: key.slice(0, colon), localId } : null;
}

/** The note kept for an object hidden on its own, if any. */
export function noteOf(
  notes: Readonly<Record<string, HiddenWith>>,
  object: ObjectRef,
): HiddenWith | null {
  return notes[matchKey(object)] ?? null;
}

/**
 * Why `object` is hidden, moved or kept, from a snapshot of the decisions.
 * `where` is where it stands, as the view that picked it knows: it lets an
 * object hidden on its own before there were notes tell the spot it was
 * likely hidden around.
 */
export function provenanceOf(
  decisions: Decisions,
  object: ObjectRef,
  where?: Whereabouts | null,
): Provenance {
  const named = spotsNaming(decisions.spots, object);
  const match = matchKey(object);
  const passage =
    decisions.passages.find((candidate) =>
      candidate.parts.flat().some((part) => matchKey(part.object) === match),
    ) ?? null;
  const first = named[0] ?? null;
  const pinnedKey = (spot: MapSpot | null) => {
    const key = spot === null ? null : spotKey(spot);
    return key !== null && `pin:${key}` in decisions.choices;
  };
  const base: Provenance = {
    state: "shown",
    reason: "none",
    key: null,
    patches: [],
    spot: first,
    passage,
    with: null,
    conflict: named.length > 0 || passage !== null,
    pinned: named.some((spot) => pinnedKey(spot)),
    wider: false,
    guessed: false,
  };
  const hiding = decisions.hiding(object);
  if (hiding !== null) {
    const spot = hiding.spot === null ? first : (spotByKey(decisions.spots, hiding.spot) ?? first);
    const source = spot === null ? null : sourceOf(decisions.choices, spot);
    if (hiding.by === "door") {
      return {
        ...base,
        state: "hidden",
        reason: "door",
        key: source,
        patches: hiding.patches,
        spot,
      };
    }
    if (hiding.by === "passage") {
      return {
        ...base,
        state: "hidden",
        reason: "passage",
        key: source ?? keyOf(object),
        patches: hiding.patches,
        spot,
        wider: true,
      };
    }
    if (hiding.by === "spot") {
      const pair = source !== null && spot !== null && source === spot.finding;
      return {
        ...base,
        state: "hidden",
        reason: pair ? "pair" : "spot",
        key: source,
        patches: hiding.patches,
        spot,
        wider: pair,
      };
    }
    // Hidden on its own: the note says why, where there is one.
    const own = {
      ...base,
      state: "hidden" as const,
      key: `object:${object.plugin}|${object.localId}`,
    };
    const note = noteOf(decisions.hiddenWith, object);
    if (note?.by === "hand") {
      return { ...own, reason: "hand", patches: hiding.patches };
    }
    if (note !== null) {
      const at = note.by === "together" ? null : noteSpot(decisions.spots, note.key, named);
      const withObject = note.by === "together" ? objectOfNote(note.key) : null;
      if (note.by === "together") {
        return {
          ...own,
          reason: "together",
          patches: hiding.patches,
          with: withObject,
          spot: first,
        };
      }
      if (at !== null) {
        return { ...own, reason: note.by, patches: hiding.patches, spot: at, conflict: true };
      }
      // The spot it was hidden with is gone: no collision is left there.
      return base.conflict
        ? { ...own, reason: "own", patches: hiding.patches }
        : { ...own, reason: "orphan", patches: hiding.patches, spot: null };
    }
    if (base.conflict) {
      return { ...own, reason: "own", patches: hiding.patches };
    }
    const near = where == null ? null : nearestDecidedSpot(decisions, object, where);
    return near === null
      ? { ...own, reason: "orphan", patches: hiding.patches, spot: null }
      : {
          ...own,
          reason: "around",
          patches: hiding.patches,
          spot: near,
          key: own.key,
          guessed: true,
        };
  }
  const move = decisions.moveOf(object);
  if (move !== null) {
    const key = moveKey(object);
    return { ...base, state: "moved", reason: "moved", key, patches: decisions.patchesOf(key) };
  }
  if (decisions.shownAgain(object)) {
    const key = `object:${object.plugin}|${object.localId}`;
    return { ...base, state: "kept", reason: "kept", key, patches: decisions.patchesOf(key) };
  }
  // Of a passage decided against its mod, and still there: the decision
  // left it, as the game relies on it.
  if (passage !== null) {
    const decided = decisions.decisionOfPassage(passage);
    if (decided.type === "hidden" && decided.plugin.toLowerCase() === object.plugin.toLowerCase()) {
      return { ...base, state: "kept", reason: "held" };
    }
  }
  // Part of a spot that is decided: kept there.
  for (const spot of named) {
    if (decisions.decisionOf(spot) !== undefined) {
      const source = sourceOf(decisions.choices, spot);
      return {
        ...base,
        state: "kept",
        reason: "kept",
        key: source,
        patches: source === null ? [] : decisions.patchesOf(source),
        spot,
        wider: source !== null && source === spot.finding,
      };
    }
  }
  return base;
}

/** The choice a spot's decision comes from: its own, or its finding's. */
function sourceOf(choices: PatchChoices, spot: MapSpot): string | null {
  const key = spotKey(spot);
  if (key !== null && key in choices) {
    return key;
  }
  if (spot.finding in choices) {
    return spot.finding;
  }
  return decisionAt(choices, spot.finding, key, spot.parts ?? []) === undefined ? null : key;
}

/**
 * The objects hidden on their own that no collision involves, with their
 * notes: what the collisions' list offers to look at again, place by place.
 */
export function hiddenWithoutConflict(
  decisions: Decisions,
): { object: ObjectRef; note: HiddenWith | null }[] {
  const named = new Set<string>();
  for (const list of decisions.spots.values()) {
    for (const spot of list) {
      for (const part of spot.parts ?? []) {
        named.add(matchKey(part.object));
      }
    }
  }
  for (const passage of decisions.passages) {
    for (const part of passage.parts.flat()) {
      named.add(matchKey(part.object));
    }
  }
  const found: { object: ObjectRef; note: HiddenWith | null }[] = [];
  for (const object of decisions.hiddenObjects) {
    if (named.has(matchKey(object))) {
      continue;
    }
    const note = noteOf(decisions.hiddenWith, object);
    // Hidden around a spot that is still there: it has a conflict to go to.
    if (
      note !== null &&
      note.by !== "together" &&
      note.by !== "hand" &&
      noteSpot(decisions.spots, note.key, []) !== null
    ) {
      continue;
    }
    found.push({ object, note });
  }
  return found;
}

/** An object as a view holds it: its identity and where it stands. */
interface Placed {
  id: ObjectRef;
  position: readonly number[];
}

/**
 * The notes for objects hidden together with `first` (ADR 0102), as the
 * magic wand or a selection hides them: each says it went with `first`,
 * and where it stands, so that the collisions' list can offer it again
 * place by place. `first` itself is the user's own pick: hidden by hand.
 */
export function togetherNotes(
  first: ObjectRef,
  objects: readonly Placed[],
  place: { place: string; interior: boolean } | null,
): Record<string, HiddenWith> {
  const notes: Record<string, HiddenWith> = {};
  for (const object of objects) {
    if (matchKey(object.id) === matchKey(first)) {
      notes[matchKey(object.id)] = { by: "hand", key: "", ...placeOf(place, object.position) };
      continue;
    }
    notes[matchKey(object.id)] = {
      by: "together",
      key: matchKey(first),
      ...placeOf(place, object.position),
    };
  }
  return notes;
}

/**
 * The notes for objects hidden with what stood around a spot (ADR 0102),
 * with where they stand where the view holds them.
 */
export function aroundNotes(
  spot: MapSpot,
  objects: readonly ObjectRef[],
  standing: readonly Placed[] = [],
): Record<string, HiddenWith> {
  const key = spotKey(spot);
  if (key === null) {
    return {};
  }
  const at = new Map(standing.map((object) => [matchKey(object.id), object.position]));
  const place =
    spot.location.type === "interior"
      ? { place: spot.location.cell, interior: true }
      : { place: spot.location.world, interior: false };
  const notes: Record<string, HiddenWith> = {};
  for (const object of objects) {
    notes[matchKey(object)] = {
      by: "around",
      key,
      ...placeOf(place, at.get(matchKey(object)) ?? null),
    };
  }
  return notes;
}

/** A note's place and position, as far as they are known. */
function placeOf(
  place: { place: string; interior: boolean } | null,
  position: readonly number[] | null,
): Pick<HiddenWith, "place" | "interior" | "at"> {
  return {
    ...(place === null ? {} : { place: place.place }),
    ...(place?.interior === true ? { interior: true } : {}),
    ...(position === null
      ? {}
      : {
          at: [
            Math.round(position[0] ?? 0),
            Math.round(position[1] ?? 0),
            Math.round(position[2] ?? 0),
          ] as [number, number, number],
        }),
  };
}

/** The notes for objects hidden by hand, one by one (ADR 0102). */
export function handNotes(
  objects: readonly Placed[],
  place: { place: string; interior: boolean } | null,
): Record<string, HiddenWith> {
  const notes: Record<string, HiddenWith> = {};
  for (const object of objects) {
    notes[matchKey(object.id)] = { by: "hand", key: "", ...placeOf(place, object.position) };
  }
  return notes;
}
