// Navmesh automation (package 2G, ADR 0119): after each scan, in the
// background as the check of the paths between mods, every place where
// paths are broken or missing gets a proposal. Where a repair is safe (the
// earlier version taken back, paths grafted, doors attached again) it is
// that. Where there is none, the generator is asked: a conflict region
// laid anew (through `region-regeneration.ts`, the relay check) or paths built for things a mod placed without any. A generated
// result carries its quality tier and how many new meshes it makes.
//
// What Automatic does with it follows the tier and nothing else: *good* is
// taken, *okay* is asked about, *experimental* is never taken. Repair all
// safe ticks the good ones in advance.

import { useSyncExternalStore } from "react";
import type { Api } from "./api";
import type { PathBuild, PathBuildCheck } from "./generated/path-build-check";
import type { PathConflict, RenderedReport, UnlaidPaths } from "./generated/rendered-report";
import type { PathRepairOffer, SafePathRepairs } from "./generated/safe-path-repairs";
import type { PatchChoices } from "./patch";
import { LISTED_BUILDS, pathBuildKey } from "./path-builds.ts";
import {
  openOffers,
  pathChecksOf,
  repairAllSafe,
  tickedInAdvance,
  withOffers,
} from "./path-repairs.ts";
import type { Tier } from "./paths-unlaid-texts";
import { type RegionProposal, regionRegeneration } from "./region-regeneration.ts";

export type { Tier };

/** What Automatic does with a proposal. */
export type Takes = "take" | "ask" | "never";

/** One proposal for one place. */
export interface NavmeshProposal {
  /** What kind of repair it is. */
  kind: PathRepairOffer["kind"] | "regenerate";
  /** The place, for people. */
  place: string;
  /** The tier of a generated result; null for a repair that takes back what was there. */
  tier: Tier | null;
  /** How many navigation meshes it makes new. */
  newMeshes: number;
  /** How many proofs of its reach rest on old paths the repair put back; 0 where none. */
  leansOnOld?: number;
  /** What was done about corners where the new paths met others at a point only; absent where there were none. */
  joints?: PathBuildCheck["joints"];
  /** What Automatic does with it. */
  takes: Takes;
  /** The places characters no longer reach with it, by name. */
  lost: string[];
  /** The offer that keeps it, as the list of the page ticks it. */
  offer: PathRepairOffer;
  /** The findings of the place; the proposal is left where all of them are set aside. */
  findings: string[];
}

/** The tier a check rates; null where the check was refused or the generator rated nothing. */
export function tierOf(check: PathBuildCheck | RegionProposal | null | undefined): Tier | null {
  if (check === null || check === undefined) {
    return null;
  }
  if ("refusal" in check && check.refusal != null) {
    return null;
  }
  if ("refused" in check && check.refused === true) {
    return null;
  }
  return check.quality?.tier ?? null;
}

/**
 * What Automatic does with a generated result of `tier`: *good* is taken,
 * *okay* is asked about, *experimental* and unrated never. A result that
 * loses places characters reach today is at most asked about.
 */
export function takesFor(tier: Tier | null, lost: number): Takes {
  if (tier === "experimental" || tier === null) {
    return "never";
  }
  if (tier === "good" && lost === 0) {
    return "take";
  }
  return "ask";
}

/** The build a place without paths asks for. */
export function buildOfPlace(place: UnlaidPaths): PathBuild {
  return { location: place.location, plugin: place.plugin, objects: place.objects };
}

/** The place of a mesh between mods, as the rows name it. */
const nameOf = (conflict: PathConflict) => conflict.place;

/** The offer for a generated result: safe only where its tier is good and nothing is lost. */
function generatedOffer(
  key: string,
  value: string,
  place: { navmesh: string; place: string; location: PathConflict["location"] },
  writes: string[],
  takes: Takes,
): PathRepairOffer {
  return {
    kind: "build",
    places: [place],
    safety: takes === "take" ? { type: "safe" } : { type: "look-first" },
    restores: [],
    stillLost: [],
    writes,
    decision: { key, value },
  };
}

/** The proposal for one place without paths, from the check of its build; null where it was refused. */
export function buildProposal(
  place: UnlaidPaths,
  check: PathBuildCheck | null | undefined,
): NavmeshProposal {
  const build = buildOfPlace(place);
  const tier = tierOf(check);
  const lost = check?.lost ?? [];
  const takes = takesFor(tier, lost.length);
  return {
    kind: "build",
    place: place.place,
    tier,
    newMeshes: check?.newMeshes ?? 0,
    leansOnOld: check?.quality?.leansOnOld ?? 0,
    joints: check?.joints,
    takes,
    lost,
    offer: generatedOffer(
      pathBuildKey(build),
      JSON.stringify(build),
      { navmesh: "", place: place.place, location: place.location },
      check?.navmeshes ?? [],
      takes,
    ),
    findings: [place.finding],
  };
}

/** The proposal for a regenerated conflict region. */
export function regionProposal(
  conflict: PathConflict,
  found: RegionProposal,
  findings: string[] = conflict.findings ?? [conflict.finding],
): NavmeshProposal {
  const tier = tierOf(found);
  const takes = takesFor(tier, found.lost.length);
  return {
    kind: "regenerate",
    place: nameOf(conflict),
    tier,
    newMeshes: found.newMeshes,
    leansOnOld: found.quality?.leansOnOld ?? 0,
    joints: found.joints,
    takes,
    lost: found.lost,
    offer: generatedOffer(
      found.decision.key,
      found.decision.value,
      { navmesh: conflict.navmesh, place: conflict.place, location: conflict.location },
      found.writes,
      takes,
    ),
    findings,
  };
}

/** The proposal of a repair that the engine's check found: safe is taken, anything else is left. */
export function repairProposal(offer: PathRepairOffer, place: string): NavmeshProposal {
  return {
    kind: offer.kind,
    place,
    tier: null,
    newMeshes: 0,
    takes: tickedInAdvance(offer) ? "take" : "never",
    lost: [],
    offer,
    findings: [],
  };
}

/** Every broken place of `report` that can be checked. */
function brokenOf(report: RenderedReport): PathConflict[] {
  return (report.pathConflicts ?? []).filter((conflict) => conflict.state?.type === "broken");
}

/** Who wants to hear how far the check of the places has come. */
const checkListeners = new Set<(done: number, total: number) => void>();

/** Calls `listener` with `done` of `total` places while they are checked for proposals; returns the function that stops it. */
export function onProposalsProgress(listener: (done: number, total: number) => void): () => void {
  checkListeners.add(listener);
  return () => {
    checkListeners.delete(listener);
  };
}

function tellChecked(done: number, total: number): void {
  for (const listener of checkListeners) {
    listener(done, total);
  }
}

/**
 * The proposals for a scan: the safe repairs found, a regeneration for each
 * broken place that has none (where something regenerates), and a build
 * for the largest places without paths. `found` is the check of the paths
 * between mods; null where it failed.
 */
export async function proposalsFor(
  api: Api,
  report: RenderedReport,
  found: SafePathRepairs | null,
  ignored: ReadonlySet<string> = new Set(),
): Promise<NavmeshProposal[]> {
  const proposals: NavmeshProposal[] = [];
  const placeOf = (navmesh: string) =>
    (report.pathConflicts ?? []).find((known) => known.navmesh === navmesh)?.place ?? navmesh;
  const covered = new Set<string>();
  for (const offer of found?.offers ?? []) {
    proposals.push(repairProposal(offer, placeOf(offer.places[0]?.navmesh ?? "")));
    if (tickedInAdvance(offer)) {
      for (const written of offer.writes) {
        covered.add(written.toLowerCase());
      }
    }
  }
  const places = (report.unlaidPaths ?? [])
    .filter((place) => !ignored.has(place.finding))
    .map((place) => ({ place, area: place.blockedSquareMetres + place.groundSquareMetres }))
    .sort((a, b) => b.area - a.area || a.place.place.localeCompare(b.place.place))
    .slice(0, LISTED_BUILDS);
  const regenerator = regionRegeneration.current;
  let checked = 0;
  let toCheck = places.length;
  if (regenerator !== undefined) {
    // One region per place: the broken meshes of a cell are laid anew together.
    const byPlace = new Map<string, PathConflict[]>();
    for (const conflict of brokenOf(report)) {
      const findings = conflict.findings ?? [conflict.finding];
      if (covered.has(conflict.navmesh.toLowerCase()) || findings.every((id) => ignored.has(id))) {
        continue;
      }
      const key = JSON.stringify(conflict.location).toLowerCase();
      byPlace.set(key, [...(byPlace.get(key) ?? []), conflict]);
    }
    toCheck += byPlace.size;
    for (const conflicts of byPlace.values()) {
      tellChecked(checked, toCheck);
      checked += 1;
      const first = conflicts[0];
      if (first === undefined) {
        continue;
      }
      const region = await regenerator.regenerate(api, conflicts).catch(() => null);
      if (region !== null && region.refused !== true) {
        const findings = conflicts.flatMap((conflict) => conflict.findings ?? [conflict.finding]);
        proposals.push(regionProposal(first, region, [...new Set(findings)]));
      }
    }
  }
  for (const { place } of places) {
    tellChecked(checked, toCheck);
    checked += 1;
    const check = await api.pathBuild(buildOfPlace(place)).catch(() => null);
    if (check?.refusal == null) {
      proposals.push(buildProposal(place, check));
    }
  }
  return proposals;
}

/** Where the background work of a scan stands. */
export interface NavmeshProposals {
  status: "idle" | "working" | "done" | "failed";
  proposals: NavmeshProposal[];
}

const IDLE: NavmeshProposals = { status: "idle", proposals: [] };

const store: {
  report: RenderedReport | null;
  state: NavmeshProposals;
  pending: Promise<NavmeshProposal[]> | null;
  listeners: Set<() => void>;
} = { report: null, state: IDLE, pending: null, listeners: new Set() };

function publish(report: RenderedReport, state: NavmeshProposals): void {
  if (store.report !== report) {
    return;
  }
  store.state = state;
  for (const listener of store.listeners) {
    listener();
  }
}

/**
 * Starts the proposals of `report` in the background, once per scan, after
 * the check of the paths between mods that they build on.
 */
export function proposeInBackground(
  api: Api,
  report: RenderedReport,
  ignored: ReadonlySet<string> = new Set(),
): Promise<NavmeshProposal[]> {
  if (store.report === report && store.pending !== null) {
    return store.pending.then((all) => withoutIgnored(all, ignored));
  }
  store.report = report;
  publish(report, { status: "working", proposals: [] });
  const pending = (async () => {
    const found = await (pathChecksOf(report) ?? Promise.resolve(null)).catch(() => null);
    return proposalsFor(api, report, found, ignored);
  })();
  store.pending = pending;
  pending
    .then((proposals) => publish(report, { status: "done", proposals }))
    .catch(() => publish(report, { status: "failed", proposals: [] }));
  return pending.then((all) => withoutIgnored(all, ignored)).catch(() => []);
}

/** The proposals of places that are not all set aside; the cache holds every one. */
export function withoutIgnored(
  proposals: readonly NavmeshProposal[],
  ignored: ReadonlySet<string>,
): NavmeshProposal[] {
  return proposals.filter(
    (each) => each.findings.length === 0 || each.findings.some((id) => !ignored.has(id)),
  );
}

/** The proposals of `report` as far as they are known. */
export function useNavmeshProposals(report: RenderedReport | null): NavmeshProposals {
  const snapshot = () => (report !== null && store.report === report ? store.state : IDLE);
  return useSyncExternalStore(
    (listener) => {
      store.listeners.add(listener);
      return () => store.listeners.delete(listener);
    },
    snapshot,
    snapshot,
  );
}

/** The generated proposals still undecided, of the kind Automatic acts on. */
export function undecidedOf(
  proposals: readonly NavmeshProposal[],
  choices: PatchChoices,
  takes: Takes,
): NavmeshProposal[] {
  const undecided = new Set(
    openOffers(
      proposals.map((each) => each.offer),
      choices,
    ).map((offer) => offer.decision.key),
  );
  return proposals.filter(
    (each) =>
      (each.kind === "build" || each.kind === "regenerate") &&
      each.takes === takes &&
      undecided.has(each.offer.decision.key),
  );
}

/**
 * *Repair all safe* for Step by step's automatic mode: the safe repairs
 * between mods as before, and the generated results rated *good*. The
 * caller keeps the choices in the patch; nothing reaches the game until the
 * patch is written and installed.
 */
export async function repairAllSafeAndGood(
  api: Api,
  report: RenderedReport,
  choices: PatchChoices,
  ignored: ReadonlySet<string> = new Set(),
): Promise<{ choices: PatchChoices; kept: PathRepairOffer[] }> {
  const repaired = await repairAllSafe(api, report, choices);
  const proposals = await proposeInBackground(api, report, ignored);
  const good = undecidedOf(proposals, repaired.choices, "take").map((each) => each.offer);
  return { choices: withOffers(repaired.choices, good), kept: [...repaired.kept, ...good] };
}
