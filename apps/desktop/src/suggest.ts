// The suggested side of a place or segment (ADR 0050), by size alone:
// where one mod builds a house and the other has a lantern post behind it,
// keep the house. Apart from LOOT's word and the suggestions about whole
// mods; this one only measures.

import type { MapPassage } from "./generated/rendered-report";
import type { StageSegment } from "./segments";

/** From this ratio of room taken, the bigger side is clearly the one to keep. */
export const VOLUME_RATIO = 20;

/** From this ratio of parts, with at least {@link SUPPORT_RATIO} the room, the side with more parts is. */
export const PART_RATIO = 20;
export const SUPPORT_RATIO = 5;

/** Game units in a metre, for room in cubic metres. */
const UNITS_PER_METRE = 70;

/** The side to keep, and what the two sides bring. */
export interface Suggestion {
  side: 0 | 1;
  parts: [number, number];
  /** Room taken, in cubic metres. */
  volumes: [number, number];
  /** The names of the parts of the side to give up, if it has a single one. */
  single: string | null;
}

/**
 * The side clearly to keep in `segments`, if one is: at least
 * {@link VOLUME_RATIO} times the room of the other, however many parts
 * either has (one huge bridge against a fence of thirty posts keeps the
 * bridge); or at least {@link PART_RATIO} times the parts with at least
 * {@link SUPPORT_RATIO} times the room. Otherwise none: the place is for
 * the user to look at.
 */
export function suggestionOf(segments: StageSegment[]): Suggestion | null {
  const parts: [number, number] = [0, 1].map((side) =>
    segments.reduce((sum, segment) => sum + (segment.parts[side]?.length ?? 0), 0),
  ) as [number, number];
  const volumes: [number, number] = [0, 1].map((side) =>
    segments.reduce((sum, segment) => sum + (segment.volumes[side] ?? 0), 0),
  ) as [number, number];
  const metres = UNITS_PER_METRE ** 3;
  return suggestionFrom(parts, [volumes[0] / metres, volumes[1] / metres], (losingSide) => {
    const losing = segments.flatMap((segment) => segment.parts[losingSide]);
    return losing.length === 1
      ? (losing[0]?.name ?? losing[0]?.model.split(/[\\/]/).pop() ?? null)
      : null;
  });
}

/**
 * The side clearly to keep in a passage (ADR 0072), by the same rule, from
 * what the scan measured: its parts and the room their boxes take. Known
 * before the passage is read in 3D.
 */
export function suggestionOfPassage(passage: MapPassage): Suggestion | null {
  const parts: [number, number] = [passage.parts[0].length, passage.parts[1].length];
  const litres = 1000;
  return suggestionFrom(
    parts,
    [passage.volumes[0] / litres, passage.volumes[1] / litres],
    (losingSide) => {
      const losing = passage.parts[losingSide];
      return losing.length === 1 ? (losing[0]?.name ?? null) : null;
    },
  );
}

/** The side to keep by parts and room (in cubic metres), if one is clear. */
function suggestionFrom(
  parts: [number, number],
  volumes: [number, number],
  single: (losingSide: 0 | 1) => string | null,
): Suggestion | null {
  if (parts[0] === 0 || parts[1] === 0) {
    return null;
  }
  // No room measured on either side is not "clearly keep side 0": nothing is known.
  if (volumes[0] <= 0 && volumes[1] <= 0) {
    return null;
  }
  for (const side of [0, 1] as const) {
    const other = side === 0 ? 1 : 0;
    const byRoom = volumes[other] > 0 && volumes[side] >= VOLUME_RATIO * volumes[other];
    const byParts =
      parts[side] >= PART_RATIO * parts[other] && volumes[side] >= SUPPORT_RATIO * volumes[other];
    if (byRoom || byParts) {
      return { side, parts, volumes, single: single(other) };
    }
  }
  return null;
}
