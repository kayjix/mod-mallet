// Tests of the forecast on the overview (package 10b), with made-up findings
// of made-up mods: what one click settles, what a person could settle, what
// stays, and that the numbers are rounded and never promise less than now.

import assert from "node:assert/strict";
import { test } from "node:test";
import { aboutScore, forecastMiss, forecastOf, promisesMore } from "../src/forecast.ts";
import type { MapSpot, RenderedFinding, RenderedReport } from "../src/generated/rendered-report";
import { healthOf } from "../src/health.ts";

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
  assert.ok(forecast.rows.length <= 3);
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
