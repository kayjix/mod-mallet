// The shape of what Mod Mallet kept of the measured places.

import type { StageSegment } from "./segments";

/** What was kept, if it has the shape of a list of places with their sections; else null. */
export function parseMeasured(text: string): [string, StageSegment[]][] | null {
  const found: unknown = JSON.parse(text);
  if (!Array.isArray(found)) {
    return null;
  }
  const ok = found.every(
    (entry: unknown) =>
      Array.isArray(entry) &&
      entry.length === 2 &&
      typeof entry[0] === "string" &&
      Array.isArray(entry[1]),
  );
  return ok ? (found as [string, StageSegment[]][]) : null;
}
