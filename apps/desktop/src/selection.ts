// Picking several objects in the 3D views and moving them together
// (ADR 0094). Pure: what a click does to the selection, where the middle of
// a group is, where a point of the screen meets the ground, and what a move
// of a group does, in numbers the texts put in words. The views and the
// move mode (`move-mode.tsx`) draw and ask; nothing here touches them.

import { holds, type PlacedBox } from "./boxes.ts";

/** How a click picks: alone, adding to what is picked, or one object in or out. */
export type PickHow = "only" | "add" | "toggle";

/**
 * How a click with these keys held picks, the same as in the part lists
 * (ADR 0080): Ctrl (or ⌘) takes one object in or out. Shift adds; in a
 * list it adds the rows between, in 3D, where objects have no order, it
 * adds what the magic wand takes along with the object clicked.
 */
export function pickHowOf(keys: {
  shiftKey: boolean;
  ctrlKey: boolean;
  metaKey: boolean;
}): PickHow {
  if (keys.ctrlKey || keys.metaKey) {
    return "toggle";
  }
  return keys.shiftKey ? "add" : "only";
}

/**
 * One step of making a selection, kept so that the selection can be made
 * anew when the magic wand's level changes: the wand's take of an object
 * alone or added, one object added, or one object taken out.
 */
export interface PickStep<T> {
  object: T;
  how: "wand" | "wand-add" | "one" | "drop";
}

/**
 * The steps after a click on `clicked` (null: on nothing) with `how`,
 * given the steps so far and what is picked now. A plain click starts
 * anew; a click on nothing clears unless it adds or toggles.
 */
export function pickStep<T>(
  steps: readonly PickStep<T>[],
  selection: readonly T[],
  clicked: T | null,
  how: PickHow,
  keyOf: (object: T) => string,
): PickStep<T>[] {
  if (clicked === null) {
    return how === "only" ? [] : [...steps];
  }
  if (how === "only") {
    return [{ object: clicked, how: "wand" }];
  }
  if (how === "add") {
    return [...steps, { object: clicked, how: steps.length === 0 ? "wand" : "wand-add" }];
  }
  const key = keyOf(clicked);
  const inside = selection.some((object) => keyOf(object) === key);
  return [...steps, { object: clicked, how: inside ? "drop" : "one" }];
}

/**
 * The selection the steps make, each object once and in the order taken:
 * `take` is what the magic wand takes along with an object at its level
 * now, the object first.
 */
export function selectionOf<T>(
  steps: readonly PickStep<T>[],
  take: (object: T) => readonly T[],
  keyOf: (object: T) => string,
): T[] {
  const picked = new Map<string, T>();
  for (const step of steps) {
    if (step.how === "wand") {
      picked.clear();
    }
    if (step.how === "drop") {
      picked.delete(keyOf(step.object));
      continue;
    }
    const taken = step.how === "one" ? [step.object] : take(step.object);
    for (const object of taken) {
      const key = keyOf(object);
      if (!picked.has(key)) {
        picked.set(key, object);
      }
    }
  }
  return [...picked.values()];
}

/**
 * The object whose card the view shows: the one clicked last while it is
 * still picked, else the last one picked; none for an empty selection.
 */
export function cardObjectOf<T>(
  steps: readonly PickStep<T>[],
  selection: readonly T[],
  keyOf: (object: T) => string,
): T | null {
  const keys = new Set(selection.map(keyOf));
  for (let index = steps.length - 1; index >= 0; index--) {
    const step = steps[index];
    if (step !== undefined && step.how !== "drop" && keys.has(keyOf(step.object))) {
      return selection.find((object) => keyOf(object) === keyOf(step.object)) ?? null;
    }
  }
  return selection[selection.length - 1] ?? null;
}

/** How far around a moved object's box what has nothing to draw goes along, in game units (about 90 cm). */
export const COMPANION_MARGIN = 64;

/**
 * What goes along with a group that cannot be picked because it has
 * nothing to draw, such as the fire and smoke in a brazier or a marker
 * where characters sit: those of `candidates` standing inside the box of
 * one of the group's objects, or within {@link COMPANION_MARGIN} of it.
 * Without them a moved brazier would leave its fire burning in the air.
 * The boxes are where the group stands now (`boxOf`), and so is each
 * candidate: where its move so far (`offsetOf`) puts it, so that what went
 * along with one move goes along with the next (ADR 0103).
 */
export function companionsOf<T extends Placed>(
  group: readonly T[],
  candidates: readonly T[],
  boxOf: (object: T) => PlacedBox | null,
  keyOf: (object: T) => string,
  offsetOf: (object: T) => readonly [number, number, number] | null = () => null,
): T[] {
  const inGroup = new Set(group.map(keyOf));
  const boxes = group.flatMap((object) => {
    const box = boxOf(object);
    return box === null
      ? []
      : [{ ...box, half: box.half.map((half) => half + COMPANION_MARGIN) as PlacedBox["half"] }];
  });
  return candidates.filter((candidate) => {
    if (inGroup.has(keyOf(candidate))) {
      return false;
    }
    const offset = offsetOf(candidate) ?? [0, 0, 0];
    const at = [0, 1, 2].map((axis) => (candidate.position[axis] ?? 0) + (offset[axis] ?? 0)) as [
      number,
      number,
      number,
    ];
    return boxes.some((box) => holds(box, at));
  });
}

/** A placed object as moving a group needs it: where it stands, and how far it is moved already. */
export interface Placed {
  position: readonly number[];
}

/** Where the objects stand, each with its move so far, as `[x, y, z]`; `[0, 0, 0]` for none. */
export function middleOf<T extends Placed>(
  objects: readonly T[],
  offsetOf: (object: T) => readonly [number, number, number] | null,
): [number, number, number] {
  if (objects.length === 0) {
    return [0, 0, 0];
  }
  const sum = [0, 0, 0];
  for (const object of objects) {
    const offset = offsetOf(object) ?? [0, 0, 0];
    for (let axis = 0; axis < 3; axis++) {
      sum[axis] = (sum[axis] ?? 0) + (object.position[axis] ?? 0) + (offset[axis] ?? 0);
    }
  }
  return [
    (sum[0] ?? 0) / objects.length,
    (sum[1] ?? 0) / objects.length,
    (sum[2] ?? 0) / objects.length,
  ];
}

/** The inverse of a 4×4 matrix stored column by column; null where it has none. */
export function inverse(m: ArrayLike<number>): Float64Array | null {
  const a = (index: number) => m[index] ?? 0;
  const out = new Float64Array(16);
  out[0] =
    a(5) * a(10) * a(15) -
    a(5) * a(11) * a(14) -
    a(9) * a(6) * a(15) +
    a(9) * a(7) * a(14) +
    a(13) * a(6) * a(11) -
    a(13) * a(7) * a(10);
  out[4] =
    -a(4) * a(10) * a(15) +
    a(4) * a(11) * a(14) +
    a(8) * a(6) * a(15) -
    a(8) * a(7) * a(14) -
    a(12) * a(6) * a(11) +
    a(12) * a(7) * a(10);
  out[8] =
    a(4) * a(9) * a(15) -
    a(4) * a(11) * a(13) -
    a(8) * a(5) * a(15) +
    a(8) * a(7) * a(13) +
    a(12) * a(5) * a(11) -
    a(12) * a(7) * a(9);
  out[12] =
    -a(4) * a(9) * a(14) +
    a(4) * a(10) * a(13) +
    a(8) * a(5) * a(14) -
    a(8) * a(6) * a(13) -
    a(12) * a(5) * a(10) +
    a(12) * a(6) * a(9);
  out[1] =
    -a(1) * a(10) * a(15) +
    a(1) * a(11) * a(14) +
    a(9) * a(2) * a(15) -
    a(9) * a(3) * a(14) -
    a(13) * a(2) * a(11) +
    a(13) * a(3) * a(10);
  out[5] =
    a(0) * a(10) * a(15) -
    a(0) * a(11) * a(14) -
    a(8) * a(2) * a(15) +
    a(8) * a(3) * a(14) +
    a(12) * a(2) * a(11) -
    a(12) * a(3) * a(10);
  out[9] =
    -a(0) * a(9) * a(15) +
    a(0) * a(11) * a(13) +
    a(8) * a(1) * a(15) -
    a(8) * a(3) * a(13) -
    a(12) * a(1) * a(11) +
    a(12) * a(3) * a(9);
  out[13] =
    a(0) * a(9) * a(14) -
    a(0) * a(10) * a(13) -
    a(8) * a(1) * a(14) +
    a(8) * a(2) * a(13) +
    a(12) * a(1) * a(10) -
    a(12) * a(2) * a(9);
  out[2] =
    a(1) * a(6) * a(15) -
    a(1) * a(7) * a(14) -
    a(5) * a(2) * a(15) +
    a(5) * a(3) * a(14) +
    a(13) * a(2) * a(7) -
    a(13) * a(3) * a(6);
  out[6] =
    -a(0) * a(6) * a(15) +
    a(0) * a(7) * a(14) +
    a(4) * a(2) * a(15) -
    a(4) * a(3) * a(14) -
    a(12) * a(2) * a(7) +
    a(12) * a(3) * a(6);
  out[10] =
    a(0) * a(5) * a(15) -
    a(0) * a(7) * a(13) -
    a(4) * a(1) * a(15) +
    a(4) * a(3) * a(13) +
    a(12) * a(1) * a(7) -
    a(12) * a(3) * a(5);
  out[14] =
    -a(0) * a(5) * a(14) +
    a(0) * a(6) * a(13) +
    a(4) * a(1) * a(14) -
    a(4) * a(2) * a(13) -
    a(12) * a(1) * a(6) +
    a(12) * a(2) * a(5);
  out[3] =
    -a(1) * a(6) * a(11) +
    a(1) * a(7) * a(10) +
    a(5) * a(2) * a(11) -
    a(5) * a(3) * a(10) -
    a(9) * a(2) * a(7) +
    a(9) * a(3) * a(6);
  out[7] =
    a(0) * a(6) * a(11) -
    a(0) * a(7) * a(10) -
    a(4) * a(2) * a(11) +
    a(4) * a(3) * a(10) +
    a(8) * a(2) * a(7) -
    a(8) * a(3) * a(6);
  out[11] =
    -a(0) * a(5) * a(11) +
    a(0) * a(7) * a(9) +
    a(4) * a(1) * a(11) -
    a(4) * a(3) * a(9) -
    a(8) * a(1) * a(7) +
    a(8) * a(3) * a(5);
  out[15] =
    a(0) * a(5) * a(10) -
    a(0) * a(6) * a(9) -
    a(4) * a(1) * a(10) +
    a(4) * a(2) * a(9) +
    a(8) * a(1) * a(6) -
    a(8) * a(2) * a(5);
  const det = a(0) * out[0] + a(1) * out[4] + a(2) * out[8] + a(3) * out[12];
  if (!Number.isFinite(det) || Math.abs(det) < 1e-30) {
    return null;
  }
  for (let index = 0; index < 16; index++) {
    out[index] = (out[index] ?? 0) / det;
  }
  return out;
}

/** A point through a matrix stored column by column, divided by its w. */
export function through(
  m: ArrayLike<number>,
  point: [number, number, number],
): [number, number, number] {
  const [x, y, z] = point;
  const row = (index: number) =>
    (m[index] ?? 0) * x + (m[4 + index] ?? 0) * y + (m[8 + index] ?? 0) * z + (m[12 + index] ?? 0);
  const w = row(3);
  const safe = Math.abs(w) < 1e-12 ? 1e-12 : w;
  return [row(0) / safe, row(1) / safe, row(2) / safe];
}

/**
 * Where a point of the screen meets the level plane at height `height`, in
 * game units. `matrix` takes the view's own units to the screen; the views
 * draw a game unit as `1 / unit` of their own and heights `raise` times
 * higher. `screen` is the point from -1 to 1 across and up. Null where the
 * line of sight runs along the plane or meets it behind the camera.
 */
export function groundAt(
  matrix: ArrayLike<number>,
  screen: [number, number],
  height: number,
  unit: number,
  raise = 1,
): [number, number] | null {
  const back = inverse(matrix);
  if (back === null) {
    return null;
  }
  const near = through(back, [screen[0], screen[1], -1]);
  const far = through(back, [screen[0], screen[1], 1]);
  const plane = (height / unit) * raise;
  const dz = far[2] - near[2];
  if (Math.abs(dz) < 1e-12) {
    return null;
  }
  const t = (plane - near[2]) / dz;
  if (!Number.isFinite(t) || t < 0) {
    return null;
  }
  return [(near[0] + t * (far[0] - near[0])) * unit, (near[1] + t * (far[1] - near[1])) * unit];
}

/**
 * Whether a press on a picked object in the move mode drags the selection.
 * With Shift, Ctrl or ⌘ held it is a click that picks, as everywhere, so
 * that an object the game cannot do without can be taken out of the
 * selection without leaving the move mode.
 */
export const pressDrags = (keys: { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean }) =>
  pickHowOf(keys) === "only";

/**
 * Whether a move being made stays when the clicks change from `before` to
 * `after`: only when the new clicks take objects out (Ctrl+click). A move
 * drafted for some objects is never carried over to others picked
 * afterwards; it is dropped and the new selection starts still. The same
 * clicks made anew (the wand's level, models arriving) keep it.
 */
export function keepsDraft<T>(before: readonly PickStep<T>[], after: readonly PickStep<T>[]) {
  return (
    after.length >= before.length &&
    before.every((step, index) => after[index] === step) &&
    after.slice(before.length).every((step) => step.how === "drop")
  );
}

/** A move of a whole group being made: how far it goes, and how far it turns about its middle. */
export interface GroupDraft {
  /** East, north and up, in whole game units. */
  offset: [number, number, number];
  /** Degrees clockwise seen from above, 0 to 359. */
  degrees: number;
}

/** No move. */
export const STILL: GroupDraft = { offset: [0, 0, 0], degrees: 0 };

/** Whether a draft moves nothing. */
export const isStillDraft = (draft: GroupDraft) =>
  draft.offset.every((value) => value === 0) && draft.degrees % 360 === 0;

/** A draft moved further by `offset` and turned further by `degrees`, in whole units and degrees. */
export function draftBy(
  draft: GroupDraft,
  offset: readonly [number, number, number],
  degrees = 0,
): GroupDraft {
  return {
    offset: [
      Math.round(draft.offset[0] + offset[0]),
      Math.round(draft.offset[1] + offset[1]),
      Math.round(draft.offset[2] + offset[2]),
    ],
    degrees: ((Math.round(draft.degrees + degrees) % 360) + 360) % 360,
  };
}

/** What a move of a group does, to say in one line before it is recorded. */
export interface GroupMoveSummary {
  /** How many objects picked move. */
  count: number;
  /** How many that have nothing to draw go along with them (see {@link companionsOf}). */
  companions: number;
  /** How many of them each mod has, by plugin as named, the most first. */
  byMod: { plugin: string; count: number }[];
  /** How far the group goes along the ground, in game units. */
  along: number;
  /** Which way, as a compass point from "n" clockwise; null where it does not go along the ground. */
  heading: Compass | null;
  /** How far up (negative: down), in game units. */
  up: number;
  /** How far it turns, in degrees: positive clockwise, negative anticlockwise, -179 to 180. */
  turn: number;
}

/** The eight compass points. */
export type Compass = "n" | "ne" | "e" | "se" | "s" | "sw" | "w" | "nw";
const COMPASS: Compass[] = ["n", "ne", "e", "se", "s", "sw", "w", "nw"];

/** What a draft does to `objects`, owned by the mods `ownerOf` names. */
export function summaryOf<T>(
  objects: readonly T[],
  draft: GroupDraft,
  ownerOf: (object: T) => string,
  companions = 0,
): GroupMoveSummary {
  const counts = new Map<string, { plugin: string; count: number }>();
  for (const object of objects) {
    const plugin = ownerOf(object);
    const key = plugin.toLowerCase();
    const found = counts.get(key);
    if (found === undefined) {
      counts.set(key, { plugin, count: 1 });
    } else {
      found.count += 1;
    }
  }
  const [east, north, up] = draft.offset;
  const along = Math.hypot(east, north);
  // Clockwise from north, as a compass reads.
  const bearing = ((Math.atan2(east, north) * 180) / Math.PI + 360) % 360;
  const turn = draft.degrees % 360 > 180 ? (draft.degrees % 360) - 360 : draft.degrees % 360;
  return {
    count: objects.length,
    companions,
    byMod: [...counts.values()].sort(
      (a, b) => b.count - a.count || a.plugin.localeCompare(b.plugin),
    ),
    along,
    heading: along < 0.5 ? null : (COMPASS[Math.round(bearing / 45) % 8] ?? "n"),
    up,
    turn,
  };
}
