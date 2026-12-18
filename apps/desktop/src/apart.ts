// Moving one side of a collision apart instead of hiding it: the pure
// part. A variant of the engine's proposal is a set of moves, one per
// object, the same moves the move mode records (`moves.ts`); accepting it
// is recording them. Step by step's automatic mode lists the proposals as
// questions with `listApartQuestions` and never records one by itself.

import type { Api } from "./api";
import type { ObjectRef } from "./generated/rendered-report";
import type {
  ProposedMove,
  SeparationProposals,
  SeparationVariant,
} from "./generated/separation-proposals";
import type { Move } from "./moves.ts";
import { matchKey } from "./patch.ts";

/** One side of a collision: its parts, and what the magic wand takes with them. */
export interface ApartSide {
  /** The plugin the side counts as. */
  plugin: string;
  /** The parts of the collision. */
  parts: ObjectRef[];
  /** More objects of the side that go with it (the wand's), if any. */
  extra: ObjectRef[];
}

/** The kinds of collision a group can be moved apart from: inside each other, and crossing deeply. */
export const APART_KINDS: readonly string[] = ["overlap", "touch"];

/** Whether the engine is worth asking about a collision of this kind. */
export function canMoveApart(kind: string, outside: boolean): boolean {
  return outside && APART_KINDS.includes(kind);
}

/** The objects of each side, each once, for the engine. */
export function sidesForEngine(sides: ApartSide[]): ObjectRef[][] {
  return sides.map((side) => {
    const seen = new Set<string>();
    return [...side.parts, ...side.extra].filter((object) => {
      const key = matchKey(object);
      if (seen.has(key)) {
        return false;
      }
      seen.add(key);
      return true;
    });
  });
}

/** The move a proposed one is, as the choices keep it. */
export function moveOfProposal(proposed: ProposedMove, cell: string | null = null): Move {
  return {
    dx: proposed.offset[0],
    dy: proposed.offset[1],
    dz: proposed.offset[2],
    rz: (((proposed.turn % 360) + 360) % 360) as number,
    at: proposed.from,
    cell,
  };
}

/** The moves of a variant, to record. */
export function variantChanges(
  variant: SeparationVariant,
  cell: string | null = null,
): { object: ObjectRef; move: Move }[] {
  return variant.moves.map((proposed) => ({
    object: proposed.object,
    move: moveOfProposal(proposed, cell),
  }));
}

/** The moves of a variant by the key the views draw them under, to show without recording. */
export function previewMoves(variant: SeparationVariant): Map<string, Move> {
  return new Map(variantChanges(variant).map(({ object, move }) => [matchKey(object), move]));
}

/** The keys of the objects a variant moves, to light them up in the view. */
export function movedKeys(variant: SeparationVariant): Set<string> {
  return new Set(variant.moves.map((proposed) => matchKey(proposed.object)));
}

/** How far a variant goes, in whole metres (a metre is about 70 game units). */
export function metres(units: number): number {
  return Math.round((units / 70) * 10) / 10;
}

/** What the engine could say of a collision: a place to ask about and who stands where. */
export interface ApartSpot {
  /** The collision's identity. */
  key: string;
  /** The worldspace whose land it stands on; null inside. */
  place: string | null;
  /** Where the collision is, east and north; null inside. */
  centre: [number, number] | null;
  /** The kind of collision. */
  kind: string;
  sides: ApartSide[];
}

/** A question for the user: this collision could be moved apart, and how. */
export interface ApartQuestion {
  spotKey: string;
  proposals: SeparationProposals;
  /** The best variant, which the question suggests. */
  best: SeparationVariant;
}

/**
 * The collisions among `spots` that can be moved apart, with the variants
 * the engine found. Only asks: nothing here records a move. Step by step's
 * automatic mode hands these to the user as questions, since where a
 * building or a boat ends up is a matter of taste and of the setup.
 */
export async function listApartQuestions(
  api: Pick<Api, "separationProposals">,
  spots: ApartSpot[],
): Promise<ApartQuestion[]> {
  const questions: ApartQuestion[] = [];
  for (const spot of spots) {
    if (spot.place === null || spot.centre === null || !canMoveApart(spot.kind, true)) {
      continue;
    }
    try {
      const proposals = await api.separationProposals(
        spot.place,
        spot.centre[0],
        spot.centre[1],
        sidesForEngine(spot.sides),
        true,
      );
      const best = proposals?.variants[0];
      if (proposals !== null && best !== undefined) {
        questions.push({ spotKey: spot.key, proposals, best });
      }
    } catch {
      // A place that cannot be read is left out.
    }
  }
  return questions;
}

/**
 * Tells whether work that finishes later still belongs to the state it
 * started in: every `next()` (a new accept, putting back, a new collision)
 * makes earlier tickets stale.
 */
export function generationGuard(): { next: () => number; current: (ticket: number) => boolean } {
  let now = 0;
  return {
    next: () => {
      now += 1;
      return now;
    },
    current: (ticket) => ticket === now,
  };
}

/**
 * The places where characters do something that a variant moves, each at
 * the spot it would stand at after the move: what the reach check asks
 * about (package 16). `isSpot` says which objects are such places.
 */
export function movedSpots(
  variant: SeparationVariant,
  isSpot: (object: ObjectRef) => boolean,
): { object: ObjectRef; at: [number, number, number] }[] {
  return variant.moves
    .filter((proposed) => isSpot(proposed.object))
    .map((proposed) => ({
      object: proposed.object,
      at: [
        proposed.from[0] + proposed.offset[0],
        proposed.from[1] + proposed.offset[1],
        proposed.from[2] + proposed.offset[2],
      ],
    }));
}

/** How many of the asked spots characters do not reach, and how many were asked. */
export function reachSummary(reach: readonly { state: string }[]): { total: number; lost: number } {
  return {
    total: reach.length,
    lost: reach.filter((spot) => spot.state === "cut-off" || spot.state === "off-paths").length,
  };
}

/**
 * The points (east, north) whose surroundings the region laid anew after a
 * move takes the paths conflicts from: the collision's middle and the corners
 * of the box around what the move touches, where it stood and where it
 * stands after (at most five points), so that a conflict anywhere along a
 * long pier or ship counts, not only one near the collision's middle.
 */
export function groupPoints(
  moves: readonly { from: readonly number[]; offset: readonly number[] }[],
  centre: readonly [number, number],
): [number, number][] {
  const xs: number[] = [];
  const ys: number[] = [];
  for (const { from, offset } of moves) {
    const [x, y] = [from[0] ?? 0, from[1] ?? 0];
    xs.push(x, x + (offset[0] ?? 0));
    ys.push(y, y + (offset[1] ?? 0));
  }
  const points: [number, number][] = [[Math.round(centre[0]), Math.round(centre[1])]];
  if (xs.length === 0) {
    return points;
  }
  const west = Math.round(Math.min(...xs));
  const east = Math.round(Math.max(...xs));
  const south = Math.round(Math.min(...ys));
  const north = Math.round(Math.max(...ys));
  for (const corner of [
    [west, south],
    [west, north],
    [east, south],
    [east, north],
  ] as [number, number][]) {
    if (!points.some(([x, y]) => x === corner[0] && y === corner[1])) {
      points.push(corner);
    }
  }
  return points;
}

/** Points closer than this, in game units, count as one: the region is a box around them. */
const SAME_POINT = 32;

/**
 * The points of several lists, each once: the surroundings of the corners
 * overlap, so the same conflict is told several times, a little differently.
 */
export function distinctPoints(
  lists: readonly (readonly [number, number][])[],
): [number, number][] {
  const out: [number, number][] = [];
  for (const point of lists.flat()) {
    const near = out.some(
      (kept) =>
        Math.abs(kept[0] - point[0]) <= SAME_POINT && Math.abs(kept[1] - point[1]) <= SAME_POINT,
    );
    if (!near) {
      out.push(point);
    }
  }
  return out;
}
