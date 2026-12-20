// Repair all safe (the page of paths and Step by step's automatic mode):
// every broken place between mods checked in full in the background after
// each scan, as the page checks one place, and the repairs that can be made
// safely, ready to tick and keep as patch choices. The engine's
// `safe_path_repairs` does the checking; this keeps its answer for the
// scan and turns ticked offers into choices. The offers have an open
// shape (kind, places, safety, what they restore, the choice that keeps
// them), so other kinds of repair of paths can join the same list.

import { useSyncExternalStore } from "react";
import type { Api } from "./api";
import type { PathConflict, RenderedReport } from "./generated/rendered-report";
import type { PathFixCheck, PathRepairOffer, SafePathRepairs } from "./generated/safe-path-repairs";
import type { PathProof } from "./generated/written-patch";
import type { PatchChoices } from "./patch";

/** Where the background check of a scan stands. */
export interface PathChecks {
  status: "idle" | "working" | "done" | "failed";
  /** What it found, once done. */
  result: SafePathRepairs | null;
}

const IDLE: PathChecks = { status: "idle", result: null };

/** The scan checked last, what its check found, and who listens. */
const store: {
  report: RenderedReport | null;
  state: PathChecks;
  /** The check under way or done, for those who wait for it. */
  pending: Promise<SafePathRepairs> | null;
  listeners: Set<() => void>;
} = { report: null, state: IDLE, pending: null, listeners: new Set() };

function publish(report: RenderedReport, state: PathChecks): void {
  if (store.report !== report) {
    return;
  }
  store.state = state;
  for (const listener of store.listeners) {
    listener();
  }
}

/** The broken places of a report the engine checks. */
function brokenOf(report: RenderedReport): PathConflict[] {
  return (report.pathConflicts ?? []).filter((conflict) => conflict.state?.type === "broken");
}

/**
 * Starts the full check of every broken place of `report` in the
 * background, once per scan. Not where no broken place may be repairable
 * (the scan found none, as in games Mod Mallet writes no plugins for).
 */
export function checkPathsInBackground(api: Api, report: RenderedReport): void {
  if (store.report === report) {
    return;
  }
  store.report = report;
  const broken = brokenOf(report);
  if (!broken.some((conflict) => conflict.repairable)) {
    const none = { checks: [], offers: [] };
    store.pending = Promise.resolve(none);
    publish(report, { status: "done", result: none });
    return;
  }
  publish(report, { status: "working", result: null });
  const pending = api.safePathRepairs(broken);
  store.pending = pending;
  pending
    .then((result) => publish(report, { status: "done", result }))
    .catch(() => publish(report, { status: "failed", result: null }));
}

function subscribe(listener: () => void): () => void {
  store.listeners.add(listener);
  return () => store.listeners.delete(listener);
}

/** Where the background check of `report` stands. */
export function usePathChecks(report: RenderedReport | null): PathChecks {
  const snapshot = () => (report !== null && store.report === report ? store.state : IDLE);
  return useSyncExternalStore(subscribe, snapshot, snapshot);
}

/** The full check of `navmesh` the background check made, if it did. */
export function checkOf(checks: PathChecks, navmesh: string): PathFixCheck | undefined {
  return checks.result?.checks.find(
    (check) => check.navmesh.toLowerCase() === navmesh.toLowerCase(),
  );
}

/**
 * Whether an offer is ticked in advance: checked, proved, and no other
 * offer writes its paths. Paths the generator builds (ADR 0118, 0119) are
 * offered as safe only where their quality tier is *good* and nothing is
 * lost (`navmesh-automation.ts`); every other build is looked at first.
 */
export function tickedInAdvance(offer: PathRepairOffer): boolean {
  return offer.safety.type === "safe";
}

/** The check of the broken places of `report` under way or done, for those who build on it; null for another scan. */
export function pathChecksOf(report: RenderedReport): Promise<SafePathRepairs> | null {
  return store.report === report ? store.pending : null;
}

/** The offers for places nobody decided yet. */
export function openOffers(offers: PathRepairOffer[], choices: PatchChoices): PathRepairOffer[] {
  return offers.filter((offer) => choices[offer.decision.key] == null);
}

/** The choices with every offer of `offers` kept. */
export function withOffers(choices: PatchChoices, offers: PathRepairOffer[]): PatchChoices {
  const next = { ...choices };
  for (const offer of offers) {
    next[offer.decision.key] = offer.decision.value;
  }
  return next;
}

/**
 * **Repair all safe**, for Step by step's automatic mode: the full check of
 * every broken place of `report` (the one the background check made, or a
 * new one), and `choices` with every safe repair of a place nobody decided
 * yet kept, as the page's list ticks them in advance. Returns the new
 * choices and the offers kept; the caller keeps the choices in the patch
 * being edited. Nothing reaches the game until the patch is written and
 * installed.
 */
export async function repairAllSafe(
  api: Api,
  report: RenderedReport,
  choices: PatchChoices,
): Promise<{ choices: PatchChoices; kept: PathRepairOffer[] }> {
  checkPathsInBackground(api, report);
  let found: SafePathRepairs | null = null;
  if (store.report === report && store.pending !== null && store.state.status !== "failed") {
    try {
      found = await store.pending;
    } catch {
      found = null;
    }
  }
  if (found === null) {
    found = await api.safePathRepairs(brokenOf(report));
  }
  const kept = openOffers(found.offers, choices).filter(tickedInAdvance);
  return { choices: withOffers(choices, kept), kept };
}

/** What reading the last written patch back showed, by mesh, while the window is open. */
const proofs = new Map<string, PathProof>();
const proofListeners = new Set<() => void>();
let proofVersion = 0;

/** Keeps what reading a written patch's plugin of paths back showed. */
export function rememberProofs(found: PathProof[]): void {
  for (const proof of found) {
    proofs.set(proof.navmesh.toLowerCase(), proof);
  }
  proofVersion += 1;
  for (const listener of proofListeners) {
    listener();
  }
}

/** What reading the written patch back showed for `navmesh`, if it was written in this window. */
export function useProof(navmesh: string): PathProof | undefined {
  useSyncExternalStore(
    (listener) => {
      proofListeners.add(listener);
      return () => proofListeners.delete(listener);
    },
    () => proofVersion,
    () => proofVersion,
  );
  return proofs.get(navmesh.toLowerCase());
}

/** Whether the read-back could compare the places characters walk to; a proof from before the field says yes. */
export function reachChecked(proof: PathProof): boolean {
  return proof.reachChecked !== false;
}

/** Whether a read-back proves its repair: written as planned, the places compared, something lost reached again, nothing lost. */
export function isProven(proof: PathProof): boolean {
  return (
    proof.written &&
    proof.asPlanned &&
    reachChecked(proof) &&
    proof.restored.length > 0 &&
    proof.newlyLost === 0
  );
}
