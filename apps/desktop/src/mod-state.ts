// What is open about one mod, and the tabs of its side panel (ADR 0121,
// package 7.11): findings, collisions, what is overridden, dependencies and
// the trouble report. Which tabs a mod has, how many each holds and which
// one opens first, apart from any screen.

import type {
  ModInfo,
  ModTrouble,
  RenderedDuel,
  RenderedFinding,
} from "./generated/rendered-report";
import type { CollisionSpot } from "./health";
import type { WorkKind } from "./map-places";

/** The collisions of a mod with one other mod. */
export interface Collided {
  other: string;
  spots: CollisionSpot[];
  open: number;
  kinds: Record<WorkKind, number>;
}

/** What is open about one mod. */
export interface ModState {
  info: ModInfo;
  problems: RenderedFinding[];
  advice: RenderedFinding[];
  overridden: RenderedFinding[];
  duels: RenderedDuel[];
  collisions: Collided[];
  openSpots: number;
  crash: boolean;
  /** The mod is switched off, but its plugin still loaded, or files of it left (ADR 0073). */
  stillLoaded?: RenderedFinding;
  /** What it does to the rest of the setup; none where the scan has nothing to report. */
  trouble?: ModTrouble;
}

/** The parts of a mod's side panel, in the order of its tabs. */
export const MOD_TABS = [
  "findings",
  "collisions",
  "overridden",
  "dependencies",
  "trouble",
] as const;
export type ModTab = (typeof MOD_TABS)[number];

/** One tab: how many it holds, and whether it holds nothing. */
export interface ModTabInfo {
  id: ModTab;
  /** How many things; null for a tab that is a picture or a report rather than a list. */
  count: number | null;
  empty: boolean;
}

/** The topics of a duel that say what of a mod wins or loses; the objects of the two plugins are the collisions' business. */
export function duelTopicIndexes(duel: RenderedDuel): number[] {
  return duel.duel.topics.flatMap((topic, index) =>
    topic.topic === "objects" || topic.topic === "contained" ? [] : [index],
  );
}

/** How many lines the overridden tab lists. */
export function overriddenCount(state: ModState): number {
  return (
    state.overridden.length +
    state.duels.reduce((sum, duel) => sum + duelTopicIndexes(duel).length, 0)
  );
}

/** How many findings and recommendations the findings tab lists, without those said above the tabs. */
export function findingsCount(state: ModState, leads: ReadonlySet<RenderedFinding>): number {
  return [...state.problems, ...state.advice].filter((each) => !leads.has(each)).length;
}

/**
 * The tabs a mod's panel has. The findings, collisions and overridden tabs
 * are always there; dependencies only where the load order is known, and
 * the trouble report only where the scan has one for the mod. `leads` are
 * the findings the panel says above its tabs, which no tab counts again.
 */
export function tabsOf(
  state: ModState,
  leads: ReadonlySet<RenderedFinding>,
  has: { dependencies: boolean },
): ModTabInfo[] {
  const findings = findingsCount(state, leads);
  const spots = state.collisions.reduce((sum, collided) => sum + collided.spots.length, 0);
  const overridden = overriddenCount(state);
  const tabs: ModTabInfo[] = [
    { id: "findings", count: findings, empty: findings === 0 },
    { id: "collisions", count: spots, empty: spots === 0 },
    { id: "overridden", count: overridden, empty: overridden === 0 },
  ];
  if (has.dependencies) {
    tabs.push({ id: "dependencies", count: null, empty: false });
  }
  if (state.trouble !== undefined) {
    tabs.push({ id: "trouble", count: null, empty: false });
  }
  return tabs;
}

/**
 * The tab that opens first: the trouble report where the mod makes
 * notable or severe trouble, else the first tab that holds something, else
 * the findings.
 */
export function firstTab(tabs: readonly ModTabInfo[], state: ModState): ModTab {
  const grade = state.trouble?.grade;
  if ((grade === "notable" || grade === "severe") && tabs.some((tab) => tab.id === "trouble")) {
    return "trouble";
  }
  return tabs.find((tab) => !tab.empty && tab.id !== "dependencies")?.id ?? "findings";
}
