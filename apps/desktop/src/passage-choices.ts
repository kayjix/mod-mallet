// What deciding a whole passage (ADR 0072) does to the patch's choices:
// one side's version kept, or both, and the kept side's parts hidden by
// hand. Pure, so that a script can test it without a window.

import { shownAgainKeys } from "./decisions.ts";
import { isTheGamesOwn } from "./game-plugins.ts";
import type { AreaObjects } from "./generated/area-objects";
import type { Anchor, ObjectAnchors } from "./generated/object-anchors";
import type {
  MapPassage,
  MapSpot,
  ObjectRef,
  PassageGameObject,
} from "./generated/rendered-report";
import {
  chooseObject,
  chooseSpot,
  forgetObjects,
  freeObjects,
  goesWithSide,
  hiddenAt,
  hiddenKeysOf,
  matchKey,
  type PatchChoices,
  revealObjects,
  spotKey,
  standingKeysOf,
} from "./patch.ts";
import {
  type PassageKeep,
  passageRestores,
  type Restore,
  takesBack,
  withoutPassageRestores,
  withRestores,
} from "./restores.ts";
import type { StageSegment } from "./segments";

/** What deciding a passage needs of it: its spots' keys, its two plugins, and the passage. */
export interface PassageToDecide {
  plugins: [string, string];
  spots: { key: string }[];
  passage?: { passage: MapPassage };
}

/**
 * The parts of `plugin` in a passage that none of its `spots` names and
 * that may go: what hiding that mod's part at every spot of the passage
 * leaves standing unless they are hidden with it.
 */
export function unnamedParts(
  passage: MapPassage,
  spots: { parts?: { object: ObjectRef }[] | null }[],
  plugin: string,
): ObjectRef[] {
  const named = new Set(
    spots.flatMap((spot) => (spot.parts ?? []).map((part) => matchKey(part.object))),
  );
  const wanted = plugin.toLowerCase();
  return passage.parts
    .flat()
    .filter(
      (part) =>
        part.plugin.toLowerCase() === wanted &&
        goesWithSide(part) &&
        !named.has(matchKey(part.object)),
    )
    .map((part) => part.object);
}

/** One side's parts in the passage: its sections' parts once measured, else the scan's. */
export function sideParts(
  passage: MapPassage,
  segments: StageSegment[] | null,
  side: 0 | 1,
): ObjectRef[] {
  const measured = (segments ?? []).flatMap((segment) => segment.parts[side]);
  return measured.length > 0
    ? measured.map((object) => object.id)
    : passage.parts[side].map((part) => part.object);
}

/**
 * The choices with one side's version of the passage kept (`side`), or
 * both (`null`): the other side's parts hidden where the patch may hide
 * them, every spot of the passage decided alike, and the kept parts shown
 * again however they were hidden. `held` are parts that stay (the game
 * ties them in or needs them, ADR 0046, or characters walk on them, ADR
 * 0051), by {@link matchKey}: they are decided one by one, and a spot whose
 * choice would hide one of them is left as it was.
 *
 * Keeping one side's version also brings back every object of the game
 * the other side changed in the passage, as the game would have it without
 * that side (rule R7); keeping the game's version (`"game"`) hides both
 * sides' parts and brings back every object of the game either changed
 * (ADR 0117). Keeping both takes nothing back.
 */
export function keepPassage(
  choices: PatchChoices,
  spots: Map<string, MapSpot[]>,
  cluster: PassageToDecide,
  segments: StageSegment[] | null,
  side: PassageSide,
  held: Set<string> = new Set(),
): PatchChoices {
  const passage = cluster.passage?.passage;
  if (passage === undefined) {
    return choices;
  }
  const before = withoutPassageRestores(choices, passage);
  // What the scan says may not go (referred to from elsewhere, or the
  // distant view), and what the game ties in.
  const needed = new Set([
    ...held,
    ...passage.parts
      .flat()
      .filter((part) => !part.hideable)
      .map((part) => matchKey(part.object)),
  ]);
  if (side === null) {
    let next = revealObjects(before, spots, [
      ...sideParts(passage, segments, 0),
      ...sideParts(passage, segments, 1),
    ]);
    for (const { key } of cluster.spots) {
      next = chooseSpot(next, key, null);
    }
    return next;
  }
  const goes = (object: ObjectRef) => !isTheGamesOwn(object) && !needed.has(matchKey(object));
  if (side === "game") {
    // Neither side's version: every spot hides the second side's parts,
    // and the first side's go one by one.
    const all = [...sideParts(passage, segments, 0), ...sideParts(passage, segments, 1)];
    let next = forgetShown(
      before,
      all.filter((object) => !goes(object)),
    );
    for (const object of all) {
      if (goes(object)) {
        next = chooseObject(next, object, true);
      }
    }
    next = decideSpots(next, spots, cluster, cluster.plugins[1], held);
    return withRestores(next, passageRestores(passage, "game"));
  }
  const other = side === 0 ? 1 : 0;
  const loser = cluster.plugins[other];
  let next = revealObjects(before, spots, sideParts(passage, segments, side));
  const given = sideParts(passage, segments, other);
  // A part that stays was shown again by an earlier version kept: that is
  // no exception of this decision.
  next = forgetShown(
    next,
    given.filter((object) => !goes(object)),
  );
  for (const object of given) {
    if (goes(object)) {
      next = chooseObject(next, object, true);
    }
  }
  next = decideSpots(next, spots, cluster, loser, held);
  return withRestores(next, passageRestores(passage, side));
}

/**
 * Every spot of the passage decided against `loser` (rule R1). A part of
 * `loser` at one of them that stays (`held`: the game ties it in, or
 * characters walk on it) is marked as standing on purpose, which no spot's
 * choice hides (rule R3); it is listed under the passage's head.
 */
function decideSpots(
  choices: PatchChoices,
  spots: Map<string, MapSpot[]>,
  cluster: PassageToDecide,
  loser: string,
  held: ReadonlySet<string>,
): PatchChoices {
  const keys = cluster.spots.map(({ key }) => key);
  let next = choices;
  for (const key of keys) {
    next = chooseSpot(next, key, loser);
  }
  const wanted = new Set(keys);
  for (const list of spots.values()) {
    for (const spot of list) {
      const key = spotKey(spot);
      if (key === null || !wanted.has(key)) {
        continue;
      }
      for (const object of hiddenAt(spot.parts ?? [], loser)) {
        if (held.has(matchKey(object))) {
          next = chooseObject(next, object, false);
        }
      }
    }
  }
  return next;
}

/**
 * The choices without the "shown again" mark of `objects`: the mark an
 * earlier version kept left on a part that stays now would read as an
 * exception made by hand.
 */
function forgetShown(choices: PatchChoices, objects: ObjectRef[]): PatchChoices {
  const again = shownAgainKeys(choices);
  const marked = objects.filter((object) => again.has(matchKey(object)));
  return marked.length === 0 ? choices : forgetObjects(choices, marked);
}

/** Which version of a passage is kept: one side's, both (null), or the game's (ADR 0117). */
export type PassageSide = PassageKeep | null;

/** How far around a passage's box an object counts as part of the place, in game units (3 m). */
const AROUND_BOX = 210;

/**
 * The objects of the side kept, `side`, that `choices` hide on their own
 * in or right around the passage: hidden by hand, with the wand or one by
 * one. Keeping that side's version means its whole version, so these are
 * shown again with it, and the panel says so.
 */
export function hiddenByHand(
  choices: PatchChoices,
  passage: MapPassage,
  segments: StageSegment[] | null,
  area: AreaObjects | null,
  side: 0 | 1,
): ObjectRef[] {
  const plugin = passage.plugins[side].toLowerCase();
  const inside = new Set(sideParts(passage, segments, side).map(matchKey));
  const [low, high] = [passage.min, passage.max];
  const near = (position: readonly number[]) =>
    [0, 1, 2].every(
      (axis) =>
        (position[axis] ?? 0) >= (low[axis] ?? 0) - AROUND_BOX &&
        (position[axis] ?? 0) <= (high[axis] ?? 0) + AROUND_BOX,
    );
  for (const object of area?.objects ?? []) {
    if (object.id.plugin.toLowerCase() === plugin && near(object.position)) {
      inside.add(matchKey(object.id));
    }
  }
  return freeObjects(choices).filter(
    (object) => object.plugin.toLowerCase() === plugin && inside.has(matchKey(object)),
  );
}

/**
 * What becomes of a part of the side given up (ADR 0046, 0072): it goes;
 * the game ties it in and it goes only when the user says so (careful);
 * characters walk on it (walked); the game needs it (locked); or it is the
 * game's own.
 */
export type PartFate = "go" | "careful" | "walked" | "locked" | "game";

/** What is known about the parts when a place is decided. */
export interface PartFacts {
  /** The game's verdict on a part (ADR 0046); undefined while not asked or not found. */
  tie: (object: ObjectRef) => ObjectAnchors | undefined;
  /** Whether the scan says it may be hidden; undefined where it does not say. */
  hideable: (object: ObjectRef) => boolean | undefined;
  /** Whether characters walk on it (ADR 0051), where that was asked. */
  walked?: (object: ObjectRef) => boolean;
}

/** The fate of one part of the side given up. */
export function fateOf(object: ObjectRef, facts: PartFacts): PartFate {
  if (isTheGamesOwn(object)) {
    return "game";
  }
  const tie = facts.tie(object);
  if (tie?.verdict === "locked" || (tie === undefined && facts.hideable(object) === false)) {
    return "locked";
  }
  if (facts.walked?.(object) === true) {
    return "walked";
  }
  return tie?.verdict === "careful" ? "careful" : "go";
}

/**
 * The facts of a passage's parts: the scan's word on each, the ties found,
 * and the pieces of path characters walk on each (by {@link matchKey}),
 * where they were asked. `walked` left out says they were not asked; `null`
 * says they could not be read, and then every part counts as walked on: what
 * is not known keeps its parts.
 */
export function passageFacts(
  passage: MapPassage,
  ties: ReadonlyMap<string, ObjectAnchors> | null,
  /** Left out: walks were not asked, every part counts as free. `null`: asked and unknown, every part counts as walked on. */
  walked?: ReadonlyMap<string, number> | null,
): PartFacts {
  const hideable = new Map(
    passage.parts.flat().map((part) => [matchKey(part.object), part.hideable] as const),
  );
  return {
    tie: (object) => ties?.get(matchKey(object)),
    hideable: (object) => hideable.get(matchKey(object)),
    walked: (object) => walked === null || (walked?.get(matchKey(object)) ?? 0) > 0,
  };
}

/** A part of the side given up that the decision leaves standing. */
export interface StayingPart {
  object: ObjectRef;
  /** Why: the game ties it in, needs it, or it is the game's own. */
  fate: Exclude<PartFate, "go">;
  /** What ties it in, where the game was asked. */
  reasons: Anchor["kind"][];
}

/** One version of a passage kept, as the view previews it and the decision makes it. */
export interface KeptVersion {
  /** The choices with that version kept. */
  choices: PatchChoices;
  /** What the patch hides then, by {@link matchKey}: the preview leaves out exactly these. */
  hidden: Set<string>;
  /** The parts of the side given up that go. */
  gone: ObjectRef[];
  /** The parts of the side given up that stay, and why. */
  stays: StayingPart[];
  /** The kept side's parts hidden by hand that are shown again with it. */
  byHand: ObjectRef[];
  /** The objects of the game brought back as an earlier version had them (ADR 0117). */
  restored: RestoredObject[];
}

/** An object of the game a decision brings back, and as which version. */
export interface RestoredObject {
  object: ObjectRef;
  restore: Restore;
  /** What the scan says of it in the passage. */
  game: PassageGameObject;
}

/**
 * Keeping one side's version of a passage (`side`), or both (`null`): the
 * one rule that the view's preview of a version and the decision both
 * follow, so that deciding hides exactly what the preview left out. Of
 * the other side, what the game ties in, needs or owns stays (`facts`);
 * the kept side's parts hidden by hand around the passage are shown again.
 * `hiddenOf` tells what a set of choices hides (the shared decisions, ADR
 * 0081).
 */
export function keptVersion(input: {
  choices: PatchChoices;
  spots: Map<string, MapSpot[]>;
  cluster: PassageToDecide;
  segments: StageSegment[] | null;
  area: AreaObjects | null;
  side: PassageSide;
  facts: PartFacts;
  hiddenOf?: (choices: PatchChoices) => Set<string>;
}): KeptVersion {
  const { choices, spots, cluster, segments, area, side, facts } = input;
  const hiddenOf = input.hiddenOf ?? ((next: PatchChoices) => hiddenKeysOf(spots, next));
  const passage = cluster.passage?.passage;
  if (passage === undefined) {
    return { choices, hidden: hiddenOf(choices), gone: [], stays: [], byHand: [], restored: [] };
  }
  if (side === null) {
    const next = keepPassage(choices, spots, cluster, segments, null);
    return {
      choices: next,
      hidden: hiddenOf(next),
      gone: [],
      stays: [],
      byHand: [],
      restored: [],
    };
  }
  const losing =
    side === "game"
      ? [...sideParts(passage, segments, 0), ...sideParts(passage, segments, 1)]
      : sideParts(passage, segments, side === 0 ? 1 : 0);
  const restored = passageRestores(passage, side);
  const held = new Set(
    losing.filter((object) => fateOf(object, facts) !== "go").map((object) => matchKey(object)),
  );
  const byHand = side === "game" ? [] : hiddenByHand(choices, passage, segments, area, side);
  const next = revealObjects(
    keepPassage(choices, spots, cluster, segments, side, held),
    spots,
    byHand,
  );
  const hidden = hiddenOf(next);
  return {
    choices: next,
    hidden,
    gone: losing.filter((object) => hidden.has(matchKey(object))),
    stays: staying(losing, hidden, facts),
    byHand,
    restored,
  };
}

/**
 * Of the parts `losing` of a side given up, those not in `hidden`, with
 * why they stay. A part that the rules would let go but that stays all
 * the same (a spot of it kept by hand) counts as careful.
 */
export function staying(
  losing: ObjectRef[],
  hidden: ReadonlySet<string>,
  facts: PartFacts,
): StayingPart[] {
  return losing
    .filter((object) => !hidden.has(matchKey(object)))
    .map((object) => {
      const fate = fateOf(object, facts);
      return {
        object,
        fate: fate === "go" ? "careful" : fate,
        reasons: (facts.tie(object)?.reasons ?? []).map((reason) => reason.kind),
      };
    });
}

/**
 * Whether a passage reads as "the game's version" (rule R6): every part of
 * both sides that the patch may hide and that nothing keeps standing (the
 * game ties it in, characters walk on it, or it was shown again on purpose)
 * is hidden, at least one part is, and the objects of the game the game's
 * version brings back are back. Hiding half of each side by hand does not
 * read so. `facts` null while the ties or walks are not known: then every
 * part that may go must be hidden.
 */
export function keptAsTheGame(
  passage: MapPassage,
  choices: PatchChoices,
  isHidden: (object: ObjectRef) => boolean,
  facts: PartFacts | null,
): boolean {
  const standing = standingKeysOf(choices);
  const going = passage.parts
    .flat()
    .filter(
      (part) =>
        goesWithSide(part) &&
        !standing.has(matchKey(part.object)) &&
        (facts === null || fateOf(part.object, facts) === "go"),
    );
  const back = passageRestores(passage, "game").length === 0 || takesBack(choices, passage, "game");
  return going.length > 0 && going.every((part) => isHidden(part.object)) && back;
}
