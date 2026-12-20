// Decisions about paths between mods (ADR 0093): "Repair" or "Leave" for
// one navigation mesh, kept among the patch's choices as
// `pathfix:<navmesh>`. "Leave" is the word `leave`; a repair is the JSON of
// what the patch's plugin of paths carries. Pure, so that the tests and
// every page read them alike.

import type { PathFixChoice } from "./generated/loaded-patch";
import type { LostPlace, PathConflict, RenderedReport } from "./generated/rendered-report";
import { CELL } from "./map-places.ts";
import type { PatchChoices } from "./patch";
import { isRelayKept } from "./path-builds.ts";
import { isPathLocation } from "./path-location.ts";
import { lostArea, relayBuild } from "./paths-relay.ts";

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
      isPathLocation(parsed.location) &&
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

/**
 * Whether the place of a mesh is laid anew and kept in the patch: a region
 * laid anew repairs the place as well as a decision on the mesh does, and
 * the Paths list says "Laid anew" for it.
 */
export function isLaidAnew(conflict: PathConflict, choices: PatchChoices): boolean {
  return isRelayKept(choices, relayBuild(lostArea(conflict.location, lostOf(conflict))));
}

/**
 * The meshes between mods of the report that need attention (ADR 0097):
 * broken ones nobody decided yet, that are not laid anew in the patch and
 * nobody set aside. Changed paths that still work are not among them. Every
 * count of open paths (Mal, the sidebar, the overview) reads this, so that
 * it agrees with the status chips of the Paths list.
 */
export function openPathConflicts(
  report: RenderedReport,
  choices: PatchChoices,
  setAside: ReadonlySet<string>,
): PathConflict[] {
  return (report.pathConflicts ?? []).filter(
    (conflict) =>
      isBroken(conflict) &&
      !isSetAside(conflict, setAside) &&
      pathDecisionOf(choices, conflict.navmesh) === undefined &&
      !isLaidAnew(conflict, choices),
  );
}

/**
 * The findings a mesh belongs to, its own first: where something is lost,
 * one per loser that loses something there, else one per loser. A report
 * from before names only its own.
 */
export function findingsOf(conflict: Pick<PathConflict, "finding" | "findings">): string[] {
  const all = conflict.findings ?? [];
  return all.length > 0 ? all : [conflict.finding];
}

/** Whether a mesh is set aside: every finding it belongs to is. */
export function isSetAside(
  conflict: Pick<PathConflict, "finding" | "findings">,
  setAside: ReadonlySet<string>,
): boolean {
  return findingsOf(conflict).every((finding) => setAside.has(finding));
}

/**
 * Where a finding about paths between mods stands with the decisions on
 * the Paths page: "open" while one of its broken places is undecided,
 * "waiting" once each is decided and a repair is among them (it reaches
 * the game with the patch), "accepted" where each was accepted as it is;
 * null where it has no broken place.
 */
export type PathFindingState = "open" | "waiting" | "accepted";

/** The {@link PathFindingState} of the finding `finding`. */
export function pathFindingState(
  conflicts: readonly PathConflict[] | undefined,
  choices: PatchChoices,
  finding: string,
): PathFindingState | null {
  const meshes = (conflicts ?? []).filter(
    (conflict) => isBroken(conflict) && findingsOf(conflict).includes(finding),
  );
  if (meshes.length === 0) {
    return null;
  }
  let repaired = false;
  for (const conflict of meshes) {
    const decision = pathDecisionOf(choices, conflict.navmesh);
    if (decision === undefined) {
      return "open";
    }
    repaired ||= decision.type === "repair";
  }
  return repaired ? "waiting" : "accepted";
}

/** The plugin a repair brings paths back from, for the mods a patch touches. */
export function pathFixPlugin(value: string | null | undefined): string | null {
  const decision = readPathDecision(value);
  return decision?.type === "repair" ? decision.choice.loser : null;
}

/** What a mesh between mods does to the game (ADR 0097); a report from before says nothing. */
export type PathStateOf = NonNullable<PathConflict["state"]>;

/** The state of `conflict`, "unchecked" where the report does not say. */
export function pathState(conflict: Pick<PathConflict, "state">): PathStateOf {
  return conflict.state ?? { type: "unchecked" };
}

/**
 * Whether a mesh needs attention: characters demonstrably lose something
 * there, or, where the paths around were not read, a door is cut off.
 * Changed paths that still work need none (ADR 0097).
 */
export function isBroken(conflict: PathConflict): boolean {
  const state = pathState(conflict);
  return state.type === "broken" || (state.type === "unchecked" && conflict.doorsCutOff > 0);
}

/** The places in a mesh characters lose, the doors first; none where nothing is known. */
export function lostOf(conflict: Pick<PathConflict, "state">): LostPlace[] {
  const state = pathState(conflict);
  return state.type === "broken" ? state.lost : [];
}

/** How many lost places of each sort, for one line: doors, seats and beds and work places, spots. */
export interface LostCounts {
  doors: number;
  furniture: number;
  spots: number;
}

/** Counts what is lost by sort. */
export function lostCounts(lost: LostPlace[]): LostCounts {
  const counts: LostCounts = { doors: 0, furniture: 0, spots: 0 };
  for (const place of lost) {
    const kind = place.destination.kind;
    if (kind === "door") {
      counts.doors += 1;
    } else if (kind === "furniture") {
      counts.furniture += 1;
    } else {
      counts.spots += 1;
    }
  }
  return counts;
}

/**
 * Where a mesh lies, for people: outside the nearest place of the map with
 * a name (a city's worldspace shares the coordinates of the land it lies
 * on), inside the cell's internal name spelled out in words. `aside` is the
 * internal place, for those who look it up; null where it says nothing more.
 */
export function readablePlace(
  report: RenderedReport,
  conflict: Pick<PathConflict, "location" | "place" | "state">,
): { name: string; near: boolean; aside: string | null } {
  const location = conflict.location;
  if (location.type === "interior") {
    const name = spellOut(location.cell);
    return { name, near: false, aside: name === location.cell ? null : location.cell };
  }
  const world = report.map.worlds.find(
    (candidate) =>
      candidate.name === location.world || (candidate.children ?? []).includes(location.world),
  );
  const at = lostOf(conflict)[0]?.destination.position ?? [
    (location.x + 0.5) * CELL,
    (location.y + 0.5) * CELL,
    0,
  ];
  let best: { name: string; distance: number } | null = null;
  for (const marker of world?.markers ?? []) {
    if (marker.origin === "removed" || marker.name === "") {
      continue;
    }
    const distance = Math.hypot(marker.position[0] - at[0], marker.position[1] - at[1]);
    if (best === null || distance < best.distance) {
      best = { name: marker.name, distance };
    }
  }
  // Farther than about two cells, a place's name says little.
  if (best === null || best.distance > CELL * 2.5) {
    return { name: spellOut(location.world), near: false, aside: conflict.place };
  }
  return { name: best.name, near: true, aside: conflict.place };
}

/**
 * An internal name in words: "SolitudeBluePalace" as "Solitude Blue
 * Palace", "RiftenRatway01" as "Riften Ratway 01". Words the name runs
 * together stay together.
 */
export function spellOut(internal: string): string {
  return (
    internal
      .replace(/^(DLC\d+|cc[A-Z]+SSE\d+)/u, "")
      .replace(/([a-z])([A-Z])/gu, "$1 $2")
      // Small words run into the one before: "Palaceofthe Kings".
      .replace(/([a-z]{3,})(of)(the)? /gu, (_, word: string, of: string, the?: string) =>
        the === undefined ? `${word} ${of} ` : `${word} ${of} ${the} `,
      )
      .replace(/([A-Za-z])(\d)/gu, "$1 $2")
      .replace(/_/gu, " ")
      .trim() || internal
  );
}

/** A name a player reads, as opposed to an internal one such as "NobleChair01". */
export function isSpokenName(name: string | null | undefined): name is string {
  return typeof name === "string" && /\s/u.test(name.trim());
}
