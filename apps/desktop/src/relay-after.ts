// The paths laid anew after a move was accepted: the one flow both ways of
// moving share, "Move apart" for a collision (`apart-panel.tsx`) and the move
// mode that moves what was picked by hand (`move-mode.tsx`). The region
// takes in the paths conflicts along the whole moved group, the engine lays
// it and rates it, and the places that went along are checked for reach on
// those paths. Whether the paths are taken by themselves is the caller's rule
// (rated good with nothing lost); this only reports. Nothing is written.

import { distinctPoints, groupPoints, reachSummary } from "./apart.ts";
import type { Api } from "./api";
import type { ObjectMove, ObjectRef, PathBuildCheck } from "./generated/path-build-check";
import type { PathConflict, PathStack } from "./generated/rendered-report";
import type { RelayArea } from "./paths-relay.ts";
import { relayBuild } from "./paths-relay.ts";

/** The width of a cell in game units. */
const CELL = 4096;

/** The cell of the worldspace `place` that `centre` lies in, as the region laid anew names it. */
export function relayLocation(place: string, centre: readonly [number, number]) {
  return {
    type: "exterior" as const,
    world: place,
    x: Math.floor(centre[0] / CELL),
    y: Math.floor(centre[1] / CELL),
  };
}

/** What a move says to the paths: where each moved object stood and how far it went. */
export interface MovedPart {
  object: ObjectRef;
  from: readonly number[];
  offset: readonly number[];
}

/** What the region laid anew after a move came to. */
export interface LaidAfterMove {
  /** The region, with the conflicts' points taken in. */
  area: RelayArea;
  /** The engine's answer; null where it could not be asked. */
  found: PathBuildCheck | null;
  /** Whether the result is rated good with nothing lost: what is taken by itself. Never where the points are incomplete. */
  good: boolean;
  /** Whether the conflicts' points could not all be read: the region may lack places, so nothing is taken by itself. */
  incomplete: boolean;
  /** How many places that went along there are, and how many characters do not reach; null where not told. */
  reach: { total: number; lost: number } | null;
}

/** Whether a check rates the result good with nothing lost, and was not refused. */
export function takenByItself(found: PathBuildCheck | null): boolean {
  return (
    found !== null &&
    found.refusal == null &&
    found.quality?.tier === "good" &&
    found.lost.length === 0
  );
}

/**
 * Lays the paths anew around a move: asks which conflicts lie along the
 * moved parts, builds the region, and checks the reach of `asked`, the places
 * that went along, on the paths it lays. `stale` says the user went on, then
 * nothing more is asked and the answer is null. `onArea` is told the region
 * as soon as it is known, to show it while the engine works.
 */
export async function layAfterMove(args: {
  api: Api;
  place: string;
  centre: [number, number];
  parts: readonly MovedPart[];
  conflicts: PathConflict[];
  stacks: PathStack[];
  /** What the patch hides and moves, as the decisions are after the move. */
  world: { hidden: ObjectRef[]; moves: ObjectMove[] } | undefined;
  asked: { object: ObjectRef; at: [number, number, number] }[];
  stale: () => boolean;
  onArea: (area: RelayArea) => void;
}): Promise<LaidAfterMove | null> {
  const { api, place, centre, parts, asked } = args;
  const location = relayLocation(place, centre);
  let incomplete = false;
  const lists = await Promise.all(
    groupPoints(parts, centre).map((around) =>
      api
        .relayConflictPoints(location, args.conflicts, args.stacks, around)
        .catch((): [number, number][] => {
          incomplete = true;
          return [];
        }),
    ),
  );
  if (args.stale()) {
    return null;
  }
  const here: [number, number] = [centre[0], centre[1]];
  const area: RelayArea = {
    location,
    objects: parts.map(({ object }) => object),
    points: [here, ...distinctPoints(lists)],
  };
  args.onArea(area);
  const build = relayBuild(area, args.world);
  const found = await api.pathBuild(build);
  if (args.stale() || found === null || found.refusal != null) {
    return args.stale() ? null : { area, found, good: false, incomplete, reach: null };
  }
  const good = !incomplete && takenByItself(found);
  let reach: LaidAfterMove["reach"] = null;
  if (asked.length > 0) {
    const answer = await api.spotsReachRelaid(place, build, asked).catch(() => null);
    if (answer !== null) {
      reach = reachSummary(answer.spots);
    }
  }
  return args.stale() ? null : { area, found, good, incomplete, reach };
}
