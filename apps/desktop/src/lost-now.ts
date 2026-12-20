// A lost place stands where the patch puts it. The scan reads the setup
// without Mod Mallet's own plugins, so the places a paths conflict loses are
// listed where the game has them today; a place that a move takes along (a
// seat on a boat that was moved) is drawn and judged where it stands after
// the move: the engine is asked whether characters reach it there, over the
// paths the patch leaves, and a place they reach is not lost any more. The
// view keeps the dashed line of the move as the hint to where it came from.
// Pure, so that a test can run it.

import { movesForWays } from "./carried-moves.ts";
import type { PathBuild } from "./generated/path-build-check";
import type { LostPlace, ObjectMove, ObjectRef } from "./generated/rendered-report";
import type { SpotsReach } from "./generated/spots-reach";
import { CELL, worldOrCell } from "./map-places.ts";
import type { PatchChoices } from "./patch.ts";
import { pathBuildsOf } from "./path-builds.ts";

/** The least reach, in game units, of the area the moves are taken from. */
const LEAST_RADIUS = 2048;

/** How far beyond the lost places the area reaches. */
const AROUND = 1024;

/** Where a card's lost places lie: a worldspace, or an interior cell. */
export type LostLocation =
  { type: "exterior"; world: string; x: number; y: number } | { type: "interior"; cell: string };

/** What the engine is asked about the lost places of a card. */
export interface LostAsk {
  /** The worldspace, or the interior cell. */
  place: string;
  /** The middle of the places outside; null inside. */
  centre: [number, number] | null;
  /** The places, where the game has them today. */
  spots: { object: ObjectRef; at: [number, number, number] }[];
  /** The moves the choices keep in or near the places. */
  moves: ObjectMove[];
  /** The regions the choices lay anew there. */
  builds: PathBuild[];
}

const keyOf = (object: ObjectRef) => `${object.plugin.toLowerCase()}|${object.localId}`;

/**
 * What to ask about `lost`: null where there is nothing to ask, because no
 * place is lost or the choices move nothing in or near them (then every
 * place stands where the scan found it).
 */
export function lostAsk(
  location: LostLocation,
  lost: readonly LostPlace[],
  choices: PatchChoices,
): LostAsk | null {
  if (lost.length === 0) {
    return null;
  }
  const interior = location.type === "interior";
  const place = worldOrCell(location);
  const xs = lost.map((each) => each.destination.position[0]);
  const ys = lost.map((each) => each.destination.position[1]);
  const centre: [number, number] = [
    (Math.min(...xs) + Math.max(...xs)) / 2,
    (Math.min(...ys) + Math.max(...ys)) / 2,
  ];
  const reach = Math.max(
    LEAST_RADIUS,
    Math.max(Math.max(...xs) - centre[0], Math.max(...ys) - centre[1]) + AROUND,
  );
  const area = { world: place, centre, radius: reach };
  const moves = movesForWays(choices, area, interior);
  if (moves.length === 0) {
    return null;
  }
  const lower = place.toLowerCase();
  const builds = pathBuildsOf(choices).filter(
    (build) =>
      build.relay != null &&
      (build.location.type === "exterior"
        ? !interior &&
          build.location.world.toLowerCase() === lower &&
          Math.abs((build.location.x + 0.5) * CELL - centre[0]) <= reach + CELL &&
          Math.abs((build.location.y + 0.5) * CELL - centre[1]) <= reach + CELL
        : interior && build.location.cell.toLowerCase() === lower),
  );
  return {
    place,
    centre: interior ? null : centre,
    spots: lost.map((each) => ({
      object: each.destination.object,
      at: [
        each.destination.position[0],
        each.destination.position[1],
        each.destination.position[2],
      ],
    })),
    moves,
    builds,
  };
}

/** One text for an ask: the same ask is not sent twice. */
export function lostAskKey(ask: LostAsk | null): string {
  return ask === null ? "" : JSON.stringify(ask);
}

/**
 * The lost places as the patch leaves them, from the engine's answer: a
 * place that a move takes elsewhere stands there, and is left out where
 * characters reach it there. A place that does not move stays as the scan
 * found it, and so does every place while there is no answer.
 */
export function lostNow(lost: readonly LostPlace[], answer: SpotsReach | null): LostPlace[] {
  if (answer === null) {
    return [...lost];
  }
  const now = new Map(answer.spots.map((spot) => [keyOf(spot.object), spot]));
  const out: LostPlace[] = [];
  for (const place of lost) {
    const found = now.get(keyOf(place.destination.object));
    const [x, y, z] = place.destination.position;
    if (found === undefined || (found.at[0] === x && found.at[1] === y && found.at[2] === z)) {
      out.push(place);
      continue;
    }
    if (found.state === "reached") {
      continue;
    }
    out.push({ ...place, destination: { ...place.destination, position: found.at } });
  }
  return out;
}

/** How many of `lost` a move takes to where characters reach them. */
export function reachedAfterMove(lost: readonly LostPlace[], answer: SpotsReach | null): number {
  return lost.length - lostNow(lost, answer).length;
}
