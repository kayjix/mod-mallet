// Tests of the forecast on the overview (package 10b), with made-up findings
// of made-up mods: what one click settles, what a person could settle, what
// stays, and that the numbers are rounded and never promise less than now.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  aboutScore,
  forecastMiss,
  forecastOf,
  forecastOfRun,
  promisesMore,
  rememberForecast,
  storedForecast,
} from "../src/forecast.ts";
import type { MapSpot, RenderedFinding, RenderedReport } from "../src/generated/rendered-report";
import type { PathRepairOffer } from "../src/generated/safe-path-repairs";
import { healthOf, reportSpots } from "../src/health.ts";
import { spotKey } from "../src/patch.ts";
import type { Cluster } from "../src/review-clusters";

let serial = 0;

/** A finding of `kind`; with `plugin` it carries the request to switch that plugin off. */
function finding(
  kind: string,
  { plugin, severity = "warning" }: { plugin?: string; severity?: "warning" | "error" } = {},
): RenderedFinding {
  serial += 1;
  const actions =
    plugin === undefined
      ? []
      : [
          {
            action: { type: "disable-plugins", plugins: [plugin] },
            label: "",
            description: "",
            guide: [],
          },
        ];
  return {
    actions,
    confidenceLabel: "",
    explanation: "",
    finding: {
      id: `${kind}:${serial}`,
      kind,
      severity,
      confidence: "certain",
      args: {},
      actions: actions.map((each) => each.action),
      subject: { type: "file", path: `data/${serial}.esp` },
      provider: { source: "vortex", id: "m", name: "M" },
    },
    headline: kind,
    remedy: "",
    severityLabel: "",
    summary: "",
    title: `Title of ${kind}`,
  } as unknown as RenderedFinding;
}

function spot(n: number, findingId: string): MapSpot {
  return {
    console: `coc ${n}`,
    finding: findingId,
    kind: "overlap",
    location: { type: "exterior", world: "Tamriel", x: n, y: 0 },
    objects: 2,
    parts: [],
  } as unknown as MapSpot;
}

function reportOf(findings: RenderedFinding[], spots: number = 0): RenderedReport {
  const collision = finding("objects.placed-twice");
  return {
    findings: [...findings, ...(spots > 0 ? [collision] : [])],
    map: {
      spots: Array.from({ length: spots }, (_, at) => spot(at, collision.finding.id)),
      passages: [],
      worlds: [],
    },
    duels: [],
    pathConflicts: [],
  } as unknown as RenderedReport;
}

const input = (report: RenderedReport) => ({
  report,
  ignored: new Set<string>(),
  choices: {},
  decisions: {},
});

test("a clean setup promises nothing", () => {
  const forecast = forecastOf(input(reportOf([])));
  assert.equal(forecast.now, 100);
  assert.equal(forecast.oneClick, 100);
  assert.equal(forecast.withHelp, 100);
  assert.equal(promisesMore(forecast), false);
});

test("one click settles what the run takes: a switched-off mod's plugin", () => {
  const report = reportOf([
    finding("plugins.switched-off-but-loaded", { plugin: "a.esp" }),
    finding("plugins.switched-off-but-loaded", { plugin: "b.esp" }),
    finding("plugins.requirement-missing"),
  ]);
  const forecast = forecastOf(input(report));
  assert.equal(forecast.counts.click.findings, 2);
  assert.ok(forecast.oneClick > forecast.now);
  assert.equal(forecast.oneClick % 5, 0);
  assert.ok(forecast.withHelp >= forecast.oneClick);
  assert.equal(forecast.counts.stubborn, 1);
});

test("what nobody can settle stays, so a person's help does not reach 100", () => {
  const report = reportOf([
    finding("plugins.needs-cleaning", { severity: "warning" }),
    finding("plugins.switched-off-but-loaded", { plugin: "a.esp" }),
  ]);
  const forecast = forecastOf(input(report));
  assert.equal(forecast.counts.stubborn, 1);
  assert.ok(forecast.exact.withHelp < 100);
  assert.ok(forecast.withHelp <= 100);
});

test("a person can settle every place; one click alone leaves those without a clear side", () => {
  const forecast = forecastOf(input(reportOf([], 4)));
  assert.ok(forecast.now < 100);
  assert.equal(forecast.exact.oneClick, forecast.now);
  assert.equal(forecast.exact.withHelp, 100);
  assert.equal(forecast.counts.yours.places, 4);
});

test("the forecast never promises less than the score now, and rows name the heaviest", () => {
  const report = reportOf([
    finding("plugins.requirement-missing"),
    finding("plugins.requirement-missing"),
    finding("plugins.generated-outdated"),
    finding("meshes.texture-missing"),
    finding("plugins.loot-warning"),
  ]);
  const forecast = forecastOf(input(report));
  assert.equal(forecast.now, healthOf(report, new Set(), {}).score);
  assert.ok(forecast.oneClick >= forecast.now);
  assert.ok(forecast.rows.length >= 3);
  for (let at = 1; at < forecast.rows.length; at += 1) {
    assert.ok((forecast.rows[at - 1]?.now.points ?? 0) >= (forecast.rows[at]?.now.points ?? 0));
  }
  for (const row of forecast.rows) {
    assert.ok(row.after.points <= row.now.points + 1e-9);
  }
});

test("scores are rounded to five, and the miss is read against the promise", () => {
  assert.equal(aboutScore(62), 60);
  assert.equal(aboutScore(63), 65);
  assert.equal(aboutScore(99), 100);
  assert.equal(aboutScore(-3), 0);
  assert.equal(forecastMiss({ oneClick: 70 }, 71.4), 1);
  assert.equal(forecastMiss({ oneClick: 70 }, 64), -6);
});

/** A spot of the same model placed twice by two mods; `suggestedBy` is the plugin whose copy the scan would hide. */
function duplicateSpot(n: number, findingId: string, suggestedBy: string | null): MapSpot {
  const part = (plugin: string) => ({
    hideable: true,
    name: "Rock",
    object: { localId: n, plugin },
    plugin,
    suggested: plugin === suggestedBy,
  });
  return {
    console: `coc ${n}`,
    finding: findingId,
    kind: "duplicate",
    location: { type: "exterior", world: "Tamriel", x: n, y: 0 },
    objects: 2,
    parts: [part("a.esp"), part("b.esp")],
    position: [n * 10, 0, 0],
  } as unknown as MapSpot;
}

function reportWithDuplicates(suggestedBy: string | null, count = 3): RenderedReport {
  const collision = finding("objects.placed-twice");
  return {
    findings: [collision],
    map: {
      spots: Array.from({ length: count }, (_, at) =>
        duplicateSpot(at, collision.finding.id, suggestedBy),
      ),
      passages: [],
      worlds: [],
    },
    duels: [],
    pathConflicts: [],
  } as unknown as RenderedReport;
}

/** The one cluster of all spots, as the window would make it (it needs the window, so it is built here). */
function clustersFor(report: RenderedReport): Cluster[] {
  const spots = reportSpots(report, new Set(), {});
  return [
    {
      key: "cluster",
      plugins: ["a.esp", "b.esp"],
      spots: spots.map((item) => ({ item, key: spotKey(item.spot) ?? item.finding })),
      kind: "duplicate",
      centre: [0, 0, 0],
      radius: 0,
    },
  ];
}

test("a cluster with a clear side counts as settled by one click", () => {
  const report = reportWithDuplicates("a.esp");
  const clusters = clustersFor(report);
  assert.equal(clusters.length, 1);
  const forecast = forecastOf({ ...input(report), clusters });
  assert.equal(forecast.counts.click.places, 1);
  assert.ok(forecast.exact.oneClick > forecast.now);
  assert.equal(forecast.counts.yours.places, 0);
});

test("a cluster without a clear side stays the user's, and no clusters settle no place", () => {
  const unclear = reportWithDuplicates(null);
  const forecast = forecastOf({ ...input(unclear), clusters: clustersFor(unclear) });
  assert.equal(forecast.counts.click.places, 0);
  assert.equal(forecast.exact.oneClick, forecast.now);
  assert.equal(forecast.counts.yours.places, 3);

  const clear = reportWithDuplicates("a.esp");
  const without = forecastOf(input(clear));
  assert.equal(without.counts.click.places, 0);
  assert.equal(without.exact.oneClick, without.now);
});

/** A report with findings about broken paths in the given meshes, one finding each. */
function reportWithPaths(meshes: string[]): RenderedReport {
  const found = meshes.map(() => finding("navmeshes.door-cut-off"));
  return {
    findings: found,
    map: { spots: [], passages: [], worlds: [] },
    duels: [],
    pathConflicts: meshes.map((navmesh, at) => ({
      finding: found[at]?.finding.id,
      navmesh,
      doorsCutOff: 1,
      repairable: true,
    })),
  } as unknown as RenderedReport;
}

function offer(navmesh: string, safe: boolean): PathRepairOffer {
  return {
    decision: { key: `pathfix:${navmesh}`, value: "{}" },
    kind: "take-back",
    places: [{ navmesh }],
    restores: [],
    safety: safe ? { type: "safe" } : { type: "shares-mesh", with: "other" },
  } as unknown as PathRepairOffer;
}

test("a path finding is settled once every broken mesh has a ticked repair", () => {
  const report = reportWithPaths(["Mesh.nvm"]);
  const forecast = forecastOf({ ...input(report), pathOffers: [offer("mesh.NVM", true)] });
  assert.equal(forecast.counts.click.paths, 1);
  assert.ok(forecast.exact.oneClick > forecast.now);
});

test("repairs that are not ticked in advance, or not offered yet, settle no path", () => {
  const report = reportWithPaths(["Mesh.nvm"]);
  assert.equal(
    forecastOf({ ...input(report), pathOffers: [offer("Mesh.nvm", false)] }).counts.click.paths,
    0,
  );
  assert.equal(forecastOf({ ...input(report), pathOffers: null }).counts.click.paths, 0);
  assert.equal(forecastOf(input(report)).counts.click.paths, 0);
  assert.equal(
    forecastOf({ ...input(report), pathOffers: [offer("Other.nvm", true)] }).counts.click.paths,
    0,
  );
});

test("a finding over two meshes needs a repair for both", () => {
  const shared = finding("navmeshes.door-cut-off");
  const report = {
    findings: [shared],
    map: { spots: [], passages: [], worlds: [] },
    duels: [],
    pathConflicts: ["A.nvm", "B.nvm"].map((navmesh) => ({
      finding: shared.finding.id,
      navmesh,
      doorsCutOff: 1,
      repairable: true,
    })),
  } as unknown as RenderedReport;
  assert.equal(
    forecastOf({ ...input(report), pathOffers: [offer("A.nvm", true)] }).counts.click.paths,
    0,
  );
  assert.equal(
    forecastOf({ ...input(report), pathOffers: [offer("A.nvm", true), offer("B.nvm", true)] })
      .counts.click.paths,
    1,
  );
});

test("a kept forecast belongs to the run with its id, not to the run nearest in time", () => {
  const kept = { at: 100, runId: "run-a", now: 40, oneClick: 70, withHelp: 85 };
  assert.equal(forecastOfRun(kept, "run-a"), kept);
  // A later run whose own forecast is not kept yet must not borrow this one.
  assert.equal(forecastOfRun(kept, "run-b"), null);
  assert.equal(forecastOfRun(kept, undefined), null);
  assert.equal(forecastOfRun(null, "run-a"), null);
  // A forecast kept before runs had ids pairs with no run.
  assert.equal(forecastOfRun({ ...kept, runId: "" }, ""), null);
});

test("the run's id is kept with the forecast and read back", () => {
  const store = new Map<string, string>();
  (globalThis as unknown as { window: unknown }).window = {
    localStorage: {
      getItem: (key: string) => store.get(key) ?? null,
      setItem: (key: string, value: string) => void store.set(key, value),
    },
  };
  try {
    const forecast = forecastOf(input(reportOf([finding("plugins.requirement-missing")])));
    rememberForecast("skyrim", forecast, 123, "run-x");
    const back = storedForecast("skyrim");
    assert.equal(back?.runId, "run-x");
    assert.equal(back?.at, 123);
    assert.equal(back?.oneClick, forecast.oneClick);
    assert.equal(storedForecast("fallout4"), null);
  } finally {
    delete (globalThis as unknown as { window?: unknown }).window;
  }
});

test("a run limited to one sort settles only that sort", () => {
  const report = reportOf([
    finding("plugins.switched-off-but-loaded", { plugin: "a.esp" }),
    finding("plugins.requirement-missing"),
  ]);
  const all = forecastOf(input(report));
  const cleanup = forecastOf({ ...input(report), scope: "cleanup" });
  assert.equal(cleanup.exact.oneClick, all.exact.oneClick);
  assert.equal(cleanup.counts.click.findings, 1);
  // The same click limited to places or paths leaves the clean-up alone.
  for (const scope of ["places", "paths", "files", "patch"] as const) {
    const other = forecastOf({ ...input(report), scope });
    assert.equal(other.counts.click.findings, 0);
    assert.equal(other.exact.oneClick, other.now);
  }
});

test("a run limited to places or paths settles only those", () => {
  const places = reportWithDuplicates("a.esp");
  const clusters = clustersFor(places);
  assert.equal(forecastOf({ ...input(places), clusters, scope: "places" }).counts.click.places, 1);
  for (const scope of ["paths", "cleanup", "files"] as const) {
    const other = forecastOf({ ...input(places), clusters, scope });
    assert.equal(other.counts.click.places, 0);
    assert.equal(other.exact.oneClick, other.now);
  }
  const paths = reportWithPaths(["Mesh.nvm"]);
  const offers = [offer("Mesh.nvm", true)];
  assert.equal(
    forecastOf({ ...input(paths), pathOffers: offers, scope: "paths" }).counts.click.paths,
    1,
  );
  assert.equal(
    forecastOf({ ...input(paths), pathOffers: offers, scope: "places" }).counts.click.paths,
    0,
  );
});
