// Edits of the paths by hand (ADR 0098): connect, block, fill and attach a
// door. Each edit is a decision of the patch being edited, kept as
// `pathedit:<id>` with the JSON of the edit, carried into the patch's
// plugin of paths with the other repairs, and undone by taking the
// decision back. Pure, so that the tests and every page read them alike.
//
// How a tool in the 3D view uses this (the UI frame of the paths mode
// calls these; nothing here draws):
//
// 1. Build the tool from what the user picked: `connectEdges`,
//    `connectDoor`, `block`, `fill` or `attachDoor`. Triangles and edges
//    are named as the paths mode names them: the mesh as `plugin:NUMBER`
//    (`AreaNavmesh.navmesh`) and the triangle's number in it; an edge is
//    the triangle's corner `edge` to corner `edge + 1`.
// 2. `newPathEdit(tool, location)` makes the edit, numbered after every
//    edit made before.
// 3. `checkPathEdit(api, edit, choices)` asks the engine what it would do
//    after the patch's earlier edits: the triangles it takes out and lays,
//    the doors it concerns, where characters get to before and after, or
//    why it is refused (`pathEditTexts[lang].refused(check.refused)` says it).
// 4. On the user's word, `withPathEdit(choices, check.edit)`: the edit as
//    the engine found it, its triangles and edges named by their corners
//    too, so that it still finds them once numbers change. Through the
//    decisions snapshot, that is `decisions.editPaths(check.edit)`.
// 5. Undo is `withoutPathEdit(choices, id)` (`decisions.undoPathEdit`).

import type {
  PathEdge,
  PathEdit,
  PathEditCheck,
  PathEditRefusal,
  PathTriangle,
} from "./generated/path-edit-check";
import type { ObjectRef } from "./generated/rendered-report";
import type { PatchChoices } from "./patch";
import { isPathLocation } from "./path-location.ts";

export type { PathEdge, PathEdit, PathEditCheck, PathEditRefusal, PathTriangle };

/** The prefix of the choices that hold an edit of the paths. */
export const PATHEDIT = "pathedit:";

/** What an edit does. */
export type PathTool = PathEdit["tool"];

/** Where an edit is made: the cell, outside with the worldspace. */
export type PathEditLocation = PathEdit["location"];

/** The key of the choice that holds the edit `id`. */
export function pathEditKey(id: string): string {
  return `${PATHEDIT}${id}`;
}

/** The kinds of edit this window knows; a stored one of another kind is not read. */
const PATH_TOOL_TYPES: ReadonlySet<string> = new Set<PathTool["type"]>([
  "connect",
  "block",
  "fill",
  "attach-door",
]);

/** Reads a choice's value as an edit; null for one that is not. */
export function readPathEdit(value: string | null | undefined): PathEdit | null {
  if (typeof value !== "string") {
    return null;
  }
  try {
    const parsed: unknown = JSON.parse(value);
    if (
      typeof parsed === "object" &&
      parsed !== null &&
      "id" in parsed &&
      "order" in parsed &&
      "location" in parsed &&
      isPathLocation(parsed.location) &&
      "tool" in parsed &&
      typeof parsed.id === "string" &&
      typeof parsed.order === "number" &&
      typeof parsed.tool === "object" &&
      parsed.tool !== null &&
      "type" in parsed.tool &&
      typeof parsed.tool.type === "string" &&
      PATH_TOOL_TYPES.has(parsed.tool.type)
    ) {
      return parsed as PathEdit;
    }
  } catch {
    // Not JSON: not a decision this window made.
  }
  return null;
}

/** The edits of the paths among the choices, in the order they were made. */
export function pathEditsOf(choices: PatchChoices): PathEdit[] {
  const found: PathEdit[] = [];
  for (const [key, value] of Object.entries(choices)) {
    if (!key.startsWith(PATHEDIT)) {
      continue;
    }
    const edit = readPathEdit(value);
    if (edit !== null) {
      found.push(edit);
    }
  }
  return found.sort((a, b) => a.order - b.order || a.id.localeCompare(b.id));
}

/** The choices with `edit` kept, replacing an edit with the same id. */
export function withPathEdit(choices: PatchChoices, edit: PathEdit): PatchChoices {
  return { ...choices, [pathEditKey(edit.id)]: JSON.stringify(edit) };
}

/** The choices without the edit `id`: the edit undone. */
export function withoutPathEdit(choices: PatchChoices, id: string): PatchChoices {
  const next = { ...choices };
  delete next[pathEditKey(id)];
  return next;
}

/**
 * A new edit of `tool` at `location`, made after every edit of `choices`.
 * `now` (milliseconds) and `random` name it; they are taken from the clock
 * and `Math.random` unless given, as the tests do.
 */
export function newPathEdit(
  tool: PathTool,
  location: PathEditLocation,
  choices: PatchChoices,
  now: number = Date.now(),
  random: () => number = Math.random,
): PathEdit {
  const last = pathEditsOf(choices).at(-1)?.order ?? 0;
  const order = Math.max(now, last + 1);
  const id = `${order.toString(36)}-${Math.floor(random() * 36 ** 4)
    .toString(36)
    .padStart(4, "0")}`;
  return { id, order, location, tool };
}

/** A triangle as the paths mode names it. */
export function pathTriangle(navmesh: string, triangle: number): PathTriangle {
  return { navmesh, triangle };
}

/** An edge as the paths mode names it: from corner `edge` to the next. */
export function pathEdge(navmesh: string, triangle: number, edge: 0 | 1 | 2): PathEdge {
  return { navmesh, triangle, edge };
}

/** Connect: a strip of triangles from one open edge to another. */
export function connectEdges(from: PathEdge, to: PathEdge): PathTool {
  return { type: "connect", from, to: { type: "edge", edge: to } };
}

/** Connect: a strip from an open edge to a door, through which characters then step. */
export function connectDoor(from: PathEdge, door: ObjectRef): PathTool {
  return { type: "connect", from, to: { type: "door", door } };
}

/** Block: the triangles taken out of the paths. */
export function block(triangles: PathTriangle[]): PathTool {
  return { type: "block", triangles };
}

/** Fill: an outline, three points or more in game units, filled and joined to the paths. */
export function fill(outline: [number, number, number][]): PathTool {
  return { type: "fill", outline: outline.map((point) => point.map(Math.round) as typeof point) };
}

/** Attach a door to a triangle, or to the nearest one with null. */
export function attachDoor(door: ObjectRef, triangle: PathTriangle | null = null): PathTool {
  return { type: "attach-door", door, triangle };
}

/** The part of the engine's API this module asks. */
export interface PathEditApi {
  pathEdit(edit: PathEdit, earlier: PathEdit[]): Promise<PathEditCheck | null>;
}

/**
 * What `edit` would do after the edits of `choices` (those of the patch
 * being edited), or why it is refused; null if the setup cannot be read.
 * An edit kept already counts as earlier only up to itself.
 */
export function checkPathEdit(
  api: PathEditApi,
  edit: PathEdit,
  choices: PatchChoices,
): Promise<PathEditCheck | null> {
  const earlier = pathEditsOf(choices).filter(
    (other) =>
      other.id !== edit.id &&
      (other.order < edit.order || (other.order === edit.order && other.id < edit.id)),
  );
  return api.pathEdit(edit, earlier);
}
