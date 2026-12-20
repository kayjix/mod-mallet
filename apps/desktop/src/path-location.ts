// Where a mesh or an edit lies, read from a stored choice. A stored value
// can be old or damaged, so the place is checked before it is trusted: one
// reader for fixes, builds and edits.

import type { PathLocation } from "./generated/world-module";

/** Whether `value` is a place of paths: an exterior cell with a world and two whole numbers, or an interior with a cell name. */
export function isPathLocation(value: unknown): value is PathLocation {
  if (typeof value !== "object" || value === null || !("type" in value)) {
    return false;
  }
  if (value.type === "exterior") {
    return (
      "world" in value &&
      typeof value.world === "string" &&
      "x" in value &&
      Number.isInteger(value.x) &&
      "y" in value &&
      Number.isInteger(value.y)
    );
  }
  return value.type === "interior" && "cell" in value && typeof value.cell === "string";
}
