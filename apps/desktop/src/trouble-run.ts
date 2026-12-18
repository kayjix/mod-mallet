// Carrying out one of the ways out of a troublemaker: trimming
// or letting win. The decisions are the ones *Take suggestions* writes,
// through the same careful function (`takeEverySuggestion`): only what may
// go is hidden, what the game needs or ties in stays, a place where
// characters walk on what would go is left to the user, decisions made by
// hand are kept. Trimming adds the mod's changes to paths at those places,
// taken back through the safe repairs of the Paths page. The caller keeps
// the choices in the patch being edited, as one change with one undo.

import type { Api } from "./api";
import type { RenderedReport } from "./generated/rendered-report";
import type { PathRepairOffer } from "./generated/safe-path-repairs";
import type { PatchChoices } from "./patch";
import { openOffers, tickedInAdvance, withOffers } from "./path-repairs.ts";
import type { Cluster } from "./review-clusters";
import type { StageSegment } from "./segments";
import type { TakeResult } from "./take-suggestions.ts";
import { brokenPathsAt, keepFor, type ModPlace, type Way } from "./trouble.ts";

/** What a way did. */
export interface WayResult {
  /** The choices after it. */
  choices: PatchChoices;
  /** The places decided, and those left open and why. */
  result: TakeResult;
  /** The repairs of paths kept: the mod's changes taken back (trimming only). */
  paths: PathRepairOffer[];
  /**
   * The broken meshes of the mod's paths that no safe repair covers and
   * nobody decided: a deliberate limit, left to the Paths page (trimming
   * only).
   */
  pathsLeft: number;
}

/** The patch choice that holds the repair of the mesh `navmesh`. */
const repairKey = (navmesh: string): string => `pathfix:${navmesh.toLowerCase()}`;

/** How many of the `broken` meshes (once each) have no repair decision in `choices`. */
export function meshesLeft(broken: readonly { navmesh: string }[], choices: PatchChoices): number {
  return new Set(
    broken
      .map((conflict) => repairKey(conflict.navmesh))
      .filter((key) => choices[key] === undefined),
  ).size;
}

/**
 * The offers that take a mod's changes to paths back: of the safe repairs
 * offered for those places, the ones that bring the earlier version back
 * as it is (`take-back`), for places nobody decided yet.
 */
export function takeBackOffers(
  offers: readonly PathRepairOffer[],
  choices: PatchChoices,
): PathRepairOffer[] {
  return openOffers([...offers], choices).filter(
    (offer) => offer.kind === "take-back" && tickedInAdvance(offer),
  );
}

/**
 * Takes the suggestion of every place with the side to keep given, as
 * `takeEverySuggestion` does (handed in, so that this file can be tested
 * without the window).
 */
export type TakeEvery = (
  api: Api,
  input: {
    choices: PatchChoices;
    clusters: readonly Cluster[];
    survey: ReadonlyMap<string, StageSegment[]>;
    worlds: RenderedReport["map"]["worlds"];
    keep: (cluster: Cluster) => 0 | 1 | null;
  },
) => Promise<TakeResult>;

/**
 * Takes `way` at `places` of the mod whose plugins are `plugins`: its
 * decisions in `choices` and, trimming, the repairs of paths. Nothing is
 * installed; the patch's choices change, which one undo takes back.
 */
export async function takeWay(
  api: Api,
  input: {
    way: Way;
    report: RenderedReport;
    plugins: readonly string[];
    places: readonly ModPlace[];
    choices: PatchChoices;
    survey: ReadonlyMap<string, StageSegment[]>;
  },
  takeEvery: TakeEvery,
): Promise<WayResult> {
  const result = await takeEvery(api, {
    choices: input.choices,
    clusters: input.places.map((place) => place.cluster),
    survey: input.survey,
    worlds: input.report.map.worlds,
    keep: keepFor(input.way, input.places),
  });
  let choices = result.choices;
  let paths: PathRepairOffer[] = [];
  let pathsLeft = 0;
  if (input.way === "trim") {
    const broken = brokenPathsAt(input.report, input.plugins, null);
    if (broken.length > 0) {
      const found = await api.safePathRepairs(broken).catch(() => null);
      paths = found === null ? [] : takeBackOffers(found.offers, choices);
      choices = withOffers(choices, paths);
      pathsLeft = meshesLeft(broken, choices);
    }
  }
  return { choices, result, paths, pathsLeft };
}
