// Taking every clear suggestion at once (ADR 0050, 0072): the one careful
// rule that Map collisions and Step by step share, and that a guided
// "Fix my Skyrim" can call. Place by place: of the side given up only what
// may go is hidden; what the game needs or ties in stays; a place where
// characters walk on what would go is left to the user; the game's own
// objects never go; decisions made by hand are kept. Pure, so that a
// script can test it without a window; what the game says about the parts
// is asked beforehand (`take-suggestions-run.ts`).

import { isTheGamesOwn } from "./game-plugins.ts";
import type { MapPassage, MapSpot, ObjectRef } from "./generated/rendered-report";
import { fateOf, type PartFacts, type StayingPart } from "./passage-choices.ts";
import {
  chooseObject,
  chooseSpot,
  decisionAt,
  goesWithSide,
  hiddenAt,
  matchKey,
  type PatchChoices,
  pinsOf,
  spotKey,
} from "./patch.ts";
import type { StageSegment } from "./segments";
import { type Suggestion, suggestionOf, suggestionOfPassage } from "./suggest.ts";

/** Why a side of a place is suggested to keep. */
export type SuggestedBy =
  /** It takes far more room (`suggest.ts`), measured or from the scan's passage. */
  | "size"
  /** Both place the same model twice, and the scan suggests the copies of the other. */
  | "copies";

/** The side of a place suggested to keep, and why. */
export interface PlaceSuggestion {
  side: 0 | 1;
  by: SuggestedBy;
  /** The sizes behind it, where it is by size. */
  size: Suggestion | null;
}

/** What a suggestion is taken from: a place's two plugins, its spots and its passage. */
export interface PlaceToRead {
  plugins: [string, string];
  spots: { key: string; item: { spot: MapSpot; kind: string } }[];
  passage?: { passage: MapPassage };
}

/**
 * The side of a place suggested to keep: by size, from its measured
 * sections or, before it is measured, from the scan's passage; else, where
 * every spot is the same model placed twice, the side whose copies the
 * scan does not suggest hiding (the plugin that places more solid
 * objects keeps them). Null where nothing is clear.
 */
export function placeSuggestion(
  place: PlaceToRead,
  measured: readonly StageSegment[] | undefined,
): PlaceSuggestion | null {
  const size =
    measured !== undefined && measured.length > 0
      ? suggestionOf([...measured])
      : place.passage !== undefined
        ? suggestionOfPassage(place.passage.passage)
        : null;
  if (size !== null) {
    return { side: size.side, by: "size", size };
  }
  if (place.spots.length === 0 || place.spots.some(({ item }) => item.kind !== "duplicate")) {
    return null;
  }
  const votes = [0, 1].map(
    (side) =>
      place.spots
        .flatMap(({ item }) => item.spot.parts ?? [])
        .filter(
          (part) =>
            part.suggested && part.plugin.toLowerCase() === place.plugins[side]?.toLowerCase(),
        ).length,
  );
  const [first = 0, second = 0] = votes;
  if (first > 0 && second === 0) {
    return { side: 1, by: "copies", size: null };
  }
  if (second > 0 && first === 0) {
    return { side: 0, by: "copies", size: null };
  }
  return null;
}

/** A part of a place, with where it stands where that is known (to ask the paths there). */
export interface PlacePart {
  id: ObjectRef;
  position?: [number, number, number] | null;
}

/**
 * Each side's parts of a place: its measured sections' parts, else the
 * scan's passage's, else its spots' own.
 */
export function partsOfPlace(
  place: PlaceToRead,
  measured: readonly StageSegment[] | undefined,
): [PlacePart[], PlacePart[]] {
  const sides = [0, 1] as const;
  const known = sides.map((side) =>
    (measured ?? []).flatMap((segment) =>
      segment.parts[side].map((object) => ({ id: object.id, position: object.position })),
    ),
  );
  if ((known[0]?.length ?? 0) + (known[1]?.length ?? 0) > 0) {
    return [known[0] ?? [], known[1] ?? []];
  }
  const passage = place.passage?.passage;
  if (passage !== undefined) {
    return [
      passage.parts[0].map((part) => ({ id: part.object })),
      passage.parts[1].map((part) => ({ id: part.object })),
    ];
  }
  const ofSide = (side: 0 | 1) => {
    const plugin = place.plugins[side].toLowerCase();
    const found = new Map<string, PlacePart>();
    for (const part of place.spots.flatMap(({ item }) => item.spot.parts ?? [])) {
      if (part.plugin.toLowerCase() === plugin && !found.has(matchKey(part.object))) {
        found.set(matchKey(part.object), { id: part.object });
      }
    }
    return [...found.values()];
  };
  return [ofSide(0), ofSide(1)];
}

/** What the scan says of each part of a place: whether the patch may hide it, by {@link matchKey}. */
export function scanHideable(place: PlaceToRead): Map<string, boolean> {
  const found = new Map<string, boolean>();
  for (const part of [
    ...place.spots.flatMap(({ item }) => item.spot.parts ?? []),
    ...(place.passage?.passage.parts.flat() ?? []),
  ]) {
    // Not hideable anywhere wins.
    found.set(
      matchKey(part.object),
      (found.get(matchKey(part.object)) ?? true) && goesWithSide(part),
    );
  }
  return found;
}

/** One place offered to {@link takeSuggestions}. */
export interface PlaceToTake {
  /** Its identity, as the pages know it. */
  key: string;
  plugins: [string, string];
  /** Its spots, with their keys among the choices. */
  spots: { key: string; spot: MapSpot }[];
  /** The side suggested to keep; null where there is no clear suggestion. */
  keep: 0 | 1 | null;
  /** Each side's parts. */
  parts: [ObjectRef[], ObjectRef[]];
  /** What is known of the parts: the game's ties, the scan's word, and where characters walk. */
  facts: PartFacts;
  /**
   * The game's ties or where characters walk could not be read for it: the
   * place stays open, since "nothing found" would hide what may be tied.
   */
  unknown?: boolean;
  /** With `unknown`: the plugins whose ties could not be read whole, when that is why. */
  unknownPlugins?: string[];
}

/** Why a place was left for the user. */
export type LeftWhy =
  /** No side is clearly the one to keep. */
  | "no-suggestion"
  /** Characters walk on what would go (ADR 0051). */
  | "walked"
  /** Only parts tied into the game could go (ADR 0046): hidden only when the user says so. */
  | "tied"
  /** Nothing of the side given up may go: the game needs it, or it is the game's own. */
  | "nothing"
  /** Stacked doors are open there: they are merged in the door panel (ADR 0067), not hidden. */
  | "doors"
  /** What the game ties in or where characters walk could not be read: nothing is hidden. */
  | "unknown";

/** A place left open, with why and the parts that made it so. */
export interface LeftPlace {
  key: string;
  why: LeftWhy;
  /** The parts characters walk on, or the tied ones; empty otherwise. */
  parts: ObjectRef[];
  /** With `unknown`: the plugins that could not be read, when that is why. */
  plugins?: string[];
}

/** A place decided as suggested. */
export interface TakenPlace {
  key: string;
  /** The side kept. */
  keep: 0 | 1;
  /** The plugin given up. */
  loser: string;
  /** Its parts hidden now. */
  gone: ObjectRef[];
  /** Its parts that stay, and why: tied in or needed. The game's own objects are never listed. */
  stays: StayingPart[];
  /**
   * The spots holding a part that stays: the spot is decided, the part is
   * marked as standing on purpose (rule R3) and listed; the user may hide
   * it anyway.
   */
  open: string[];
}

/** What taking the suggestions did: the choices after it, the places decided, the ones left and why. */
export interface TakeResult {
  choices: PatchChoices;
  taken: TakenPlace[];
  left: LeftPlace[];
}

/** The objects with a choice of their own (hidden or shown again by hand), by {@link matchKey}. */
function ownChoices(choices: PatchChoices): Set<string> {
  const found = new Set<string>();
  for (const key of Object.keys(choices)) {
    if (key.startsWith("object:")) {
      const rest = key.slice("object:".length);
      const bar = rest.lastIndexOf("|");
      found.add(`${rest.slice(0, bar)}:${rest.slice(bar + 1)}`.toLowerCase());
    }
  }
  return found;
}

/**
 * Takes the suggestion of every place in `places` (one batch, so one undo
 * takes it back): of the side given up, the parts whose fate is *go* are
 * hidden and the spots of the place still open are decided against it.
 * The rest is left as it is:
 *
 * - a place without a suggestion, with stacked doors still open (they are
 *   merged in the door panel), or where characters walk on a part that
 *   would go, stays open;
 * - a place where only tied-in parts could go, or nothing, stays open;
 * - tied-in and needed parts stay, and a spot that holds one stays open,
 *   since deciding it would hide them;
 * - the game's own objects never go;
 * - a spot pinned to solve later by hand stays open, with its parts;
 * - spots already decided keep their decision, their parts are left
 *   alone, and so is every part hidden or shown again by hand.
 *
 * A place none of whose spots is open is passed over.
 */
export function takeSuggestions(input: {
  choices: PatchChoices;
  places: readonly PlaceToTake[];
}): TakeResult {
  let next = input.choices;
  const taken: TakenPlace[] = [];
  const left: LeftPlace[] = [];
  const pinned = pinsOf(input.choices);
  for (const place of input.places) {
    const own = ownChoices(next);
    // A spot without a key of its own cannot be decided on its own.
    const open = place.spots.filter(({ spot }) => {
      const key = spotKey(spot);
      return (
        key !== null &&
        !pinned.has(key) &&
        decisionAt(next, spot.finding, key, spot.parts ?? []) === undefined
      );
    });
    if (open.length === 0) {
      continue;
    }
    if (place.keep === null) {
      left.push({ key: place.key, why: "no-suggestion", parts: [] });
      continue;
    }
    if (place.unknown === true) {
      left.push({
        key: place.key,
        why: "unknown",
        parts: [],
        ...(place.unknownPlugins === undefined ? {} : { plugins: place.unknownPlugins }),
      });
      continue;
    }
    if (open.some(({ spot }) => spot.doors != null)) {
      left.push({ key: place.key, why: "doors", parts: [] });
      continue;
    }
    const losingSide = place.keep === 0 ? 1 : 0;
    const loser = place.plugins[losingSide];
    // Parts of spots already decided follow those decisions.
    const settled = new Set(
      place.spots
        .filter((entry) => !open.includes(entry))
        .flatMap(({ spot }) => (spot.parts ?? []).map((part) => matchKey(part.object))),
    );
    const seen = new Set<string>();
    const losing = place.parts[losingSide].filter((object) => {
      const key = matchKey(object);
      if (seen.has(key) || settled.has(key) || own.has(key)) {
        return false;
      }
      seen.add(key);
      return true;
    });
    const fates = losing.map((object) => ({ object, fate: fateOf(object, place.facts) }));
    const of = (fate: string) =>
      fates.filter((entry) => entry.fate === fate).map((entry) => entry.object);
    const walked = of("walked");
    if (walked.length > 0) {
      left.push({ key: place.key, why: "walked", parts: walked });
      continue;
    }
    const go = of("go");
    if (go.length === 0) {
      const tied = of("careful");
      left.push(
        tied.length > 0
          ? { key: place.key, why: "tied", parts: tied }
          : { key: place.key, why: "nothing", parts: [] },
      );
      continue;
    }
    // What stays and a spot's decision would hide is marked as standing on
    // purpose; the spot is decided all the same (rules R1 and R3).
    const held = new Set(
      fates
        .filter((entry) => entry.fate === "careful" || entry.fate === "locked")
        .map((entry) => matchKey(entry.object)),
    );
    const holding = open.filter(({ spot }) =>
      hiddenAt(spot.parts ?? [], loser).some((object) => held.has(matchKey(object))),
    );
    for (const object of go) {
      next = chooseObject(next, object, true);
    }
    for (const entry of open) {
      const key = spotKey(entry.spot);
      if (key !== null) {
        next = chooseSpot(next, key, loser);
      }
    }
    for (const entry of holding) {
      for (const object of hiddenAt(entry.spot.parts ?? [], loser)) {
        if (held.has(matchKey(object))) {
          next = chooseObject(next, object, false);
        }
      }
    }
    taken.push({
      key: place.key,
      keep: place.keep,
      loser,
      gone: go,
      stays: fates
        .filter((entry) => entry.fate !== "go" && !isTheGamesOwn(entry.object))
        .map(({ object, fate }) => ({
          object,
          fate: fate === "go" ? "careful" : (fate as StayingPart["fate"]),
          reasons: (place.facts.tie(object)?.reasons ?? []).map((reason) => reason.kind),
        })),
      open: holding.map((entry) => entry.key),
    });
  }
  return { choices: next, taken, left };
}

/** Whether two sets of choices choose the same: a batch can be undone only while nothing changed since. */
export function sameChoices(first: PatchChoices, second: PatchChoices): boolean {
  if (first === second) {
    return true;
  }
  const keys = Object.keys(first);
  return (
    keys.length === Object.keys(second).length &&
    keys.every((key) => key in second && first[key] === second[key])
  );
}

/**
 * The choices `now` with a batch that started from `before` and ended at
 * `after` laid over them: only the keys the batch changed. A decision made
 * while the batch ran (a key the batch did not touch) is kept.
 */
export function withBatch(
  now: PatchChoices,
  before: PatchChoices,
  after: PatchChoices,
): PatchChoices {
  if (now === before) {
    return after;
  }
  const next = { ...now };
  for (const key of new Set([...Object.keys(before), ...Object.keys(after)])) {
    if (before[key] === after[key]) {
      continue;
    }
    if (key in after) {
      next[key] = after[key] ?? null;
    } else {
      delete next[key];
    }
  }
  return next;
}
