// The forecast on the overview: how far the health score would get with one
// click on "Fix my Skyrim", and how far with the user's own help (package 10b).
//
// Nothing here finds or changes anything. It reads the report, the decisions
// and the rules the Automatic run follows (`automatic-plan.ts`,
// `take-suggestions.ts`'s suggestion rule, `path-repairs.ts`'s ticked
// offers) and works out which findings and spots one click would settle,
// which a human could still settle, and which nobody can. The three states
// are scored by `healthOf`, so the forecast and the score tell one story.
// The numbers are a promise with an "about": they are rounded to 5, and a
// run compares its real score with them afterwards.

import { isCollision, isFileDuel, stepOf } from "./arrange.ts";
import { type AutoScope, duelsPlan, findingsPlan, stepsOfScope } from "./automatic-plan.ts";
import type { MapSpot, RenderedReport } from "./generated/rendered-report";
import type { PathRepairOffer } from "./generated/safe-path-repairs";
import { healthOf, type Reason, reportSpots, weightOf } from "./health.ts";
import { type PatchChoices, spotKey } from "./patch.ts";
import { tickedInAdvance } from "./path-repairs.ts";
import { findingsOf, isBroken } from "./paths-between.ts";
import type { Cluster } from "./review-clusters";
import { placeSuggestion } from "./take-suggestions.ts";

/** What one sort of problem looks like in the three states, for the rows of the ladder. */
export interface ForecastRow {
  key: string;
  kind: Reason["kind"];
  /** The kind's title, in player words; empty for places. */
  title: string;
  /** How many there are now, and what they take off. */
  now: { count: number; points: number };
  /** The same after one click. */
  after: { count: number; points: number };
}

/** What the forecast counts, for the words that explain it. */
export interface ForecastCounts {
  /** Findings, files, places and paths one click settles. */
  click: { findings: number; duels: number; places: number; paths: number };
  /** Findings and places that stay for the user's own work. */
  yours: { findings: number; places: number };
  /** Findings nobody can settle here. */
  stubborn: number;
}

/** The forecast of a setup. */
export interface Forecast {
  /** The score now, as it is. */
  now: number;
  /** The score after one click, about: rounded to 5 and never below now. */
  oneClick: number;
  /** The score with the user's help on top, about. */
  withHelp: number;
  /** The sorts of problems that take points off, the heaviest first. */
  rows: ForecastRow[];
  counts: ForecastCounts;
  /** The exact scores behind the rounded ones, for tests and for the run's comparison. */
  exact: { oneClick: number; withHelp: number };
}

/** Forecasts are rounded to this step: a promise says "about". */
const STEP = 5;

/** A score as a forecast gives it: rounded to 5, within 0 to 100. */
export function aboutScore(score: number): number {
  return Math.max(0, Math.min(100, Math.round(score / STEP) * STEP));
}

/** What a forecast is made from. */
export interface ForecastInput {
  report: RenderedReport;
  ignored: Set<string>;
  choices: PatchChoices;
  /** The sides picked in the duels about files, by duel. */
  decisions: Record<string, number>;
  /**
   * The repairs of paths the background check offered; none while it is not
   * done, then no path is counted as settled by the click.
   */
  pathOffers?: readonly PathRepairOffer[] | null;
  /**
   * The places of the report in clusters, as the run reads them (handed in
   * because they are made by code that needs the window; none counts no
   * place as settled by the click).
   */
  clusters?: readonly Cluster[];
  /**
   * What the click is limited to: a tile of the overview asks for one sort of
   * problem only. The forecast then counts only what such a run settles;
   * without it, everything "Fix my Skyrim" settles.
   */
  scope?: AutoScope;
}

/** How many spots of a cluster are open. */
const openIn = (cluster: Cluster): number =>
  cluster.spots.filter(({ item }) => item.state === "open").length;

/** A spot's identity, as `collisionSpots` keeps it. */
function identityOf(spot: MapSpot): string {
  return spotKey(spot) ?? `${spot.finding}|${spot.console}|${spot.objects}`;
}

/** The report without these spots. */
function withoutSpots(report: RenderedReport, gone: ReadonlySet<string>): RenderedReport {
  return {
    ...report,
    map: { ...report.map, spots: report.map.spots.filter((spot) => !gone.has(identityOf(spot))) },
  };
}

/** The ids of the findings about paths no repair can bring back: nobody can settle them here. */
function unrepairablePaths(report: RenderedReport): Set<string> {
  const repairable = new Set<string>();
  const broken = new Set<string>();
  for (const conflict of report.pathConflicts ?? []) {
    if (!isBroken(conflict)) {
      continue;
    }
    for (const id of findingsOf(conflict)) {
      broken.add(id);
      if (conflict.repairable) {
        repairable.add(id);
      }
    }
  }
  return new Set([...broken].filter((id) => !repairable.has(id)));
}

/** The kinds of findings the rules of the run handle on their own pages. */
function isHandledElsewhere(kind: string): boolean {
  return (
    kind.startsWith("versions.") ||
    kind.startsWith("crashes.") ||
    kind === "extender.plugin-incompatible" ||
    kind === "plugins.master-missing" ||
    kind.startsWith("installer.") ||
    kind.startsWith("mods.") ||
    kind.startsWith("objects.") ||
    kind.startsWith("doors.") ||
    kind.startsWith("navmeshes.") ||
    kind === "patch.hides-walkway"
  );
}

/**
 * The forecast: what one click on "Fix my Skyrim" settles (the safe requests
 * of the clean-up, the duels the run decides, the places with a clear
 * suggestion, the repairs of paths ticked in advance), what a person could
 * settle on top, and what stays.
 */
export function forecastOf(input: ForecastInput): Forecast {
  const { report, ignored, choices, decisions } = input;
  const steps = stepsOfScope(input.scope ?? "all");
  const now = healthOf(report, ignored, choices);

  // One click: the clean-up and the files, as the run plans them.
  const settled = new Set<string>();
  const click = { findings: 0, duels: 0, places: 0, paths: 0 };
  const requests = steps.has("cleanup") ? findingsPlan(report.findings, ignored).requests : [];
  for (const request of requests) {
    if (request.finding !== null && !settled.has(request.finding)) {
      settled.add(request.finding);
      click.findings += 1;
    }
  }
  const byId = new Map(report.findings.map((rendered) => [rendered.finding.id, rendered]));
  const picks = steps.has("files")
    ? duelsPlan(report.duels.filter(isFileDuel), decisions, byId).picks
    : [];
  for (const pick of picks) {
    for (const id of pick.duel.findings) {
      settled.add(id);
    }
    click.duels += 1;
  }

  // The paths: a finding is settled once every broken mesh it belongs to has a ticked repair.
  const offered = new Set(
    (steps.has("paths") ? (input.pathOffers ?? []) : [])
      .filter(tickedInAdvance)
      .flatMap((offer) => offer.places.map((place) => place.navmesh.toLowerCase())),
  );
  if (offered.size > 0) {
    const meshesOf = new Map<string, string[]>();
    for (const conflict of report.pathConflicts ?? []) {
      if (isBroken(conflict)) {
        for (const id of findingsOf(conflict)) {
          meshesOf.set(id, [...(meshesOf.get(id) ?? []), conflict.navmesh.toLowerCase()]);
        }
      }
    }
    for (const [id, meshes] of meshesOf) {
      if (!ignored.has(id) && meshes.every((mesh) => offered.has(mesh))) {
        settled.add(id);
        click.paths += 1;
      }
    }
  }

  // The places: the open ones of a cluster whose side is clearly to keep, and
  // everything already decided, which the patch of the run brings into the game.
  const spots = reportSpots(report, ignored, choices);
  const gone = new Set<string>();
  for (const item of spots) {
    if (item.state === "waiting" && steps.has("patch")) {
      gone.add(identityOf(item.spot));
    }
  }
  const clusters = steps.has("places")
    ? (input.clusters ?? []).filter((cluster) => openIn(cluster) > 0)
    : [];
  for (const cluster of clusters) {
    if (
      placeSuggestion(
        { plugins: cluster.plugins, spots: cluster.spots, passage: cluster.passage },
        undefined,
      ) === null
    ) {
      continue;
    }
    click.places += 1;
    for (const { item } of cluster.spots) {
      if (item.state === "open") {
        gone.add(identityOf(item.spot));
      }
    }
  }

  const oneClick = healthOf(withoutSpots(report, gone), new Set([...ignored, ...settled]), choices);

  // With the user's help: every finding and spot a person can settle. What
  // nobody can settle here stays: paths no repair brings back, and findings
  // about a mod's own flaw that offer no action and no page.
  const stuckPaths = unrepairablePaths(report);
  const stubborn = new Set<string>();
  for (const rendered of report.findings) {
    const { id, kind } = rendered.finding;
    if (ignored.has(id) || settled.has(id) || isCollision(rendered)) {
      continue;
    }
    const step = stepOf(rendered, ignored);
    const impact = weightOf(rendered).impact;
    if (step === null || step === "advice" || step === "notes" || step === "ignored") {
      continue;
    }
    if (impact !== "crash" && impact !== "broken" && impact !== "quality") {
      continue;
    }
    if (stuckPaths.has(id) || (!isHandledElsewhere(kind) && rendered.actions.length === 0)) {
      stubborn.add(id);
    }
  }
  const everything = new Set<string>();
  for (const spot of report.map.spots) {
    everything.add(identityOf(spot));
  }
  const helped = healthOf(
    withoutSpots(report, everything),
    new Set(
      report.findings.map((rendered) => rendered.finding.id).filter((id) => !stubborn.has(id)),
    ),
    choices,
  );

  const exactOne = Math.max(oneClick.score, now.score);
  const exactHelp = Math.max(helped.score, exactOne);
  // A sort of problem takes off in proportion to the square root of how many
  // of it there are (`healthOf`), so what is left of it takes off that much
  // of what it takes now: the rows then only ever get lighter.
  const rowOf = (reason: Reason): ForecastRow => {
    const left = oneClick.reasons.find((each) => each.key === reason.key);
    const count = left?.count ?? 0;
    return {
      key: reason.key,
      kind: reason.kind,
      title: reason.title,
      now: { count: reason.count, points: reason.points },
      after: {
        count,
        points: reason.points * Math.sqrt(Math.min(1, count / Math.max(1, reason.count))),
      },
    };
  };
  const yoursSpots = oneClick.spots.open + oneClick.spots.waiting;
  const yoursFindings = report.findings.filter(
    (rendered) =>
      !ignored.has(rendered.finding.id) &&
      !settled.has(rendered.finding.id) &&
      !stubborn.has(rendered.finding.id) &&
      !isCollision(rendered) &&
      ["one-click", "install", "update", "choose", "check", "scan"].includes(
        stepOf(rendered, ignored) ?? "",
      ) &&
      weightOf(rendered).impact !== "note",
  ).length;
  return {
    now: now.score,
    oneClick: Math.max(now.score, aboutScore(exactOne)),
    withHelp: Math.max(now.score, aboutScore(exactHelp), aboutScore(exactOne)),
    rows: now.reasons.map(rowOf),
    counts: {
      click,
      yours: { findings: yoursFindings, places: yoursSpots },
      stubborn: stubborn.size,
    },
    exact: { oneClick: exactOne, withHelp: exactHelp },
  };
}

/** Whether a forecast promises something worth a click: at least one step of the rounding. */
export function promisesMore(forecast: Forecast): boolean {
  return forecast.oneClick - forecast.now >= STEP;
}

/** What a run compared with its forecast: how far off the real score was. */
export function forecastMiss(forecast: { oneClick: number }, real: number): number {
  return Math.round(real) - forecast.oneClick;
}

const KEY = "mod-mallet.forecast";

/** What is kept of a forecast when a run starts. */
export interface StoredForecast {
  /** When the run started, seconds since 1970. */
  at: number;
  /** The id of the run it was made for; empty for one kept before runs had it. */
  runId: string;
  now: number;
  oneClick: number;
  withHelp: number;
}

/** Keeps the forecast of the run that starts now, per game. */
export function rememberForecast(
  game: string,
  forecast: Forecast,
  at: number,
  runId: string,
): void {
  try {
    const kept: StoredForecast = {
      at,
      runId,
      now: forecast.now,
      oneClick: forecast.oneClick,
      withHelp: forecast.withHelp,
    };
    window.localStorage.setItem(`${KEY}.${game}`, JSON.stringify(kept));
  } catch {
    // Only a convenience: the run's report then shows no forecast.
  }
}

/** The forecast kept for the last run of a game, if there is one. */
export function storedForecast(game: string): StoredForecast | null {
  try {
    const text = window.localStorage.getItem(`${KEY}.${game}`);
    const value: unknown = text === null ? null : JSON.parse(text);
    if (
      typeof value === "object" &&
      value !== null &&
      "oneClick" in value &&
      typeof value.oneClick === "number" &&
      "now" in value &&
      typeof value.now === "number" &&
      "withHelp" in value &&
      typeof value.withHelp === "number" &&
      "at" in value &&
      typeof value.at === "number"
    ) {
      return {
        at: value.at,
        runId: "runId" in value && typeof value.runId === "string" ? value.runId : "",
        now: value.now,
        oneClick: value.oneClick,
        withHelp: value.withHelp,
      };
    }
  } catch {
    // Unreadable: no forecast.
  }
  return null;
}

/** The kept forecast, if it was made for exactly this run (by id, not by time). */
export function forecastOfRun(
  kept: StoredForecast | null,
  runId: string | null | undefined,
): StoredForecast | null {
  return kept !== null && runId != null && kept.runId !== "" && kept.runId === runId ? kept : null;
}
