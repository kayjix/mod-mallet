// How loud the suggestion about a mod that collides widely is (ADR 0043):
// pure, so that a script can test the boundaries.

import type { RenderedFinding } from "./generated/rendered-report";

/** How the suggestion is put. */
export type WideTone = "remove" | "bulk" | "keep";

/** The kind of the suggestion. */
export const COLLIDES_WIDELY = "mods.collides-widely";

export const numberOf = (rendered: RenderedFinding, name: string) => {
  const value = rendered.finding.args[name];
  return typeof value === "number" ? value : 0;
};

/**
 * How loud the suggestion is: a mod with rooms of its own is kept; one at
 * least half of whose places are clear is decided in bulk; the rest are
 * candidates to remove.
 */
export function toneOf(rendered: RenderedFinding): WideTone {
  if (numberOf(rendered, "interiors") > 0) {
    return "keep";
  }
  const places = numberOf(rendered, "count");
  return places > 0 && 2 * numberOf(rendered, "clearCount") >= places ? "bulk" : "remove";
}

/** The suggestions about mods that collide widely, the loud ones first. */
export function wideFindings(findings: RenderedFinding[], ignored: Set<string>): RenderedFinding[] {
  const rank: Record<WideTone, number> = { remove: 0, bulk: 1, keep: 2 };
  return findings
    .filter(
      (rendered) => rendered.finding.kind === COLLIDES_WIDELY && !ignored.has(rendered.finding.id),
    )
    .sort(
      (a, b) => rank[toneOf(a)] - rank[toneOf(b)] || numberOf(b, "count") - numberOf(a, "count"),
    );
}
