// Decisions about paths between mods (ADR 0093): "Repair" or "Leave" for
// one navigation mesh, kept among the patch's choices as
// `pathfix:<navmesh>`. "Leave" is the word `leave`; a repair is the JSON of
// what the patch's plugin of paths carries. Pure, so that the tests and
// every page read them alike.

import type { PathFixChoice } from "./generated/loaded-patch";
import type { PathConflict, RenderedReport } from "./generated/rendered-report";
import type { PatchChoices } from "./patch";

/** The prefix of the choices about meshes between mods. */
export const PATHFIX = "pathfix:";

/** The value of a choice that leaves a mesh as the game has it. */
export const LEAVE = "leave";

/** What is decided for one mesh. */
export type PathDecision = { type: "repair"; choice: PathFixChoice } | { type: "leave" };

/** The key of the choice about `navmesh`. */
export function pathFixKey(navmesh: string): string {
  return `${PATHFIX}${navmesh.toLowerCase()}`;
}

/** Reads a choice's value; null for one that is neither. */
export function readPathDecision(value: string | null | undefined): PathDecision | null {
  if (value === LEAVE) {
    return { type: "leave" };
  }
  if (typeof value !== "string") {
    return null;
  }
  try {
    const parsed: unknown = JSON.parse(value);
    if (
      typeof parsed === "object" &&
      parsed !== null &&
      "navmesh" in parsed &&
      "loser" in parsed &&
      "location" in parsed &&
      typeof parsed.navmesh === "string" &&
      typeof parsed.loser === "string"
    ) {
      return { type: "repair", choice: parsed as PathFixChoice };
    }
  } catch {
    // Not JSON: not a decision this window made.
  }
  return null;
}

/** What is decided for `navmesh`; undefined if nothing is. */
export function pathDecisionOf(choices: PatchChoices, navmesh: string): PathDecision | undefined {
  return readPathDecision(choices[pathFixKey(navmesh)]) ?? undefined;
}

/** The choices with `decision` for `navmesh`, or without any with null. */
export function withPathDecision(
  choices: PatchChoices,
  navmesh: string,
  decision: PathDecision | null,
): PatchChoices {
  const next = { ...choices };
  const key = pathFixKey(navmesh);
  if (decision === null) {
    delete next[key];
  } else {
    next[key] = decision.type === "leave" ? LEAVE : JSON.stringify(decision.choice);
  }
  return next;
}

/** The repairs between mods the choices ask for, for the patch's plugin of paths. */
export function pathFixesOf(choices: PatchChoices): PathFixChoice[] {
  const found: PathFixChoice[] = [];
  for (const [key, value] of Object.entries(choices)) {
    if (!key.startsWith(PATHFIX)) {
      continue;
    }
    const decision = readPathDecision(value);
    if (decision?.type === "repair") {
      found.push(decision.choice);
    }
  }
  return found.sort((a, b) => a.navmesh.localeCompare(b.navmesh));
}

/** The meshes between mods of the report, and how many of them nobody decided yet. */
export function openPathConflicts(
  report: RenderedReport,
  choices: PatchChoices,
  setAside: ReadonlySet<string>,
): PathConflict[] {
  return (report.pathConflicts ?? []).filter(
    (conflict) =>
      !setAside.has(conflict.finding) && pathDecisionOf(choices, conflict.navmesh) === undefined,
  );
}

/** The plugin a repair brings paths back from, for the mods a patch touches. */
export function pathFixPlugin(value: string | null | undefined): string | null {
  const decision = readPathDecision(value);
  return decision?.type === "repair" ? decision.choice.loser : null;
}
