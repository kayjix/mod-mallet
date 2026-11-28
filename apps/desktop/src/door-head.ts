// The first line of a spot of stacked doors (ADR 0067): what keeping each
// door means. Every door's line is laid out at once, so that pointing at
// another card swaps which one shows without moving anything.

import type { DoorTexts } from "./door-texts";
import type {
  DoorGroup,
  DoorMerge,
  MapSpot,
  ObjectRef,
  StackedDoor,
} from "./generated/rendered-report";

/** Whether two references name the same placed object. */
export const sameObject = (a: ObjectRef, b: ObjectRef) =>
  a.plugin.toLowerCase() === b.plugin.toLowerCase() && a.localId === b.localId;

/** A plugin's name without its ending. */
export const short = (plugin: string) => plugin.replace(/\.(esp|esm|esl)$/i, "");

/** A place as people can find it: an interior by its name, outside by world and cell. */
export function placeName(location: MapSpot["location"]): string {
  return location.type === "interior"
    ? location.cell
    : `${location.world} ${location.x}, ${location.y}`;
}

/** What keeping one door means, in the panel's first line. */
export interface OutcomeLine {
  /** Whose door is kept: the heading. */
  heading: string;
  /** Where it then leads. */
  text: string;
}

/**
 * One line per door of the group, in the group's order: what keeping that
 * door means. A door without a plan gets none (`null`), so that indexes
 * stay those of the doors.
 */
export function outcomeLines(d: DoorTexts, group: DoorGroup): (OutcomeLine | null)[] {
  return group.doors.map((door, index) => {
    const plan = group.plans[index];
    return plan === undefined
      ? null
      : { heading: d.ifKept(short(door.plugin)), text: outcome(d, group, plan, door) };
  });
}

/**
 * Where the kept door leads once the others are gone, and whether the door
 * there leads back: its own way, or the one it takes over.
 */
function outcome(d: DoorTexts, group: DoorGroup, plan: DoorMerge, kept: StackedDoor): string {
  const taken = plan.changes.find(
    (change) =>
      change.type === "teleport" &&
      (change.from === undefined || change.from === null) &&
      sameObject(change.door, plan.keep),
  );
  const destination =
    kept.leadsTo ??
    (taken === undefined
      ? null
      : (group.doors.find(
          (door) =>
            door.leadsTo?.door !== undefined &&
            door.leadsTo.door !== null &&
            sameObject(door.leadsTo.door, taken.to),
        )?.leadsTo ?? null));
  if (destination === null) {
    return d.outcomeOpensOnly;
  }
  const there = destination.door ?? null;
  const back =
    (kept.leadsBack && taken === undefined) ||
    plan.changes.some(
      (change) =>
        change.type === "teleport" &&
        sameObject(change.to, plan.keep) &&
        there !== null &&
        sameObject(change.door, there),
    );
  return back
    ? d.outcomeLeadsBack(placeName(destination.location))
    : d.outcomeLeads(placeName(destination.location));
}
