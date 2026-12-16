// Tests of the health score (ADR 0045) and of its agreement with the task
// page, with made-up findings of made-up mods.

import assert from "node:assert/strict";
import { test } from "node:test";
import { stepOf } from "../src/arrange.ts";
import type { MapSpot, RenderedFinding, RenderedReport } from "../src/generated/rendered-report";
import { collisionSpots, healthOf, saturate, weightOf } from "../src/health.ts";
import { categoryOf, isCrashRisk } from "../src/task-plan.ts";

type Severity = RenderedFinding["finding"]["severity"];
type Confidence = RenderedFinding["finding"]["confidence"];

let serial = 0;

/** A finding of `kind`, with whatever else a test needs. */
function finding(
  kind: string,
  {
    severity = "warning",
    confidence = "likely",
    args = {},
    direct = false,
  }: {
    severity?: Severity;
    confidence?: Confidence;
    args?: Record<string, string | number>;
    direct?: boolean;
  } = {},
): RenderedFinding {
  serial += 1;
  return {
    actions: direct
      ? [
          {
            action: { type: "disable-mod", mod: { source: "vortex", id: "m", name: "M" } },
            label: "Switch off",
            description: "",
            guide: [],
          } as unknown as RenderedFinding["actions"][number],
        ]
      : [],
    confidenceLabel: "",
    explanation: "",
    finding: {
      id: `${kind}:${serial}`,
      kind,
      severity,
      confidence,
      args,
      subject: { type: "file", path: `data/${serial}.esp` },
      provider: { source: "vortex", id: "m", name: "M" },
    } as RenderedFinding["finding"],
    headline: kind,
    remedy: "",
    severityLabel: "",
    summary: "",
    title: `Title of ${kind}`,
  };
}

/** A report that holds only these findings, without collisions or a patch. */
function reportOf(...findings: RenderedFinding[]): RenderedReport {
  return { findings, map: { spots: [] }, duels: [] } as unknown as RenderedReport;
}

const none = new Set<string>();

test("a setup without findings is a perfect one", () => {
  const health = healthOf(reportOf(), none, {});
  assert.equal(health.score, 100);
  assert.equal(health.verdict, "good");
  assert.deepEqual(health.reasons, []);
  assert.equal(health.incomplete, false);
});

test("a missing master alone makes crashes likely, whatever the number", () => {
  const health = healthOf(
    reportOf(finding("plugins.master-missing", { severity: "error", confidence: "certain" })),
    none,
    {},
  );
  assert.equal(health.verdict, "crashes");
  assert.equal(health.reasons[0]?.impact, "crash");
  // 30 points of 60 at most: 100 × (1 − 0.6 × (1 − e^−0.5)) is about 76.
  assert.equal(health.score, Math.round(100 - saturate(30, 60)));
});

test("the crash logs' summary is a note: no crash risk, no points", () => {
  const recent = finding("crashes.recent", { severity: "info", confidence: "certain" });
  assert.deepEqual(weightOf(recent), { impact: "note", points: 0 });
  const health = healthOf(reportOf(recent), none, {});
  assert.equal(health.score, 100);
  assert.equal(health.verdict, "good");
});

test("a crash inside a mod's program file is a crash risk", () => {
  const inDll = finding("crashes.in-dll", { severity: "warning", confidence: "likely" });
  assert.deepEqual(weightOf(inDll), { impact: "crash", points: 25, severe: true });
  assert.equal(healthOf(reportOf(inDll), none, {}).verdict, "crashes");
});

test("a mod only near a crash is a guess: never a crash risk, never decides the verdict", () => {
  const near = finding("crashes.mod-involved", { severity: "warning", confidence: "hint" });
  assert.equal(weightOf(near).impact, "quality");
  assert.notEqual(weightOf(near).severe, true);
  const health = healthOf(reportOf(near), none, {});
  assert.equal(health.verdict, "good");
  assert.ok(health.score >= 98);
});

test("skinned meshes of another game are a note, like the task page lists them", () => {
  const skinned = finding("meshes.made-for-other-game", {
    severity: "info",
    confidence: "hint",
    args: { skinned: 4, count: 9 },
  });
  const plain = finding("meshes.made-for-other-game", {
    severity: "info",
    confidence: "hint",
    args: { skinned: 0, count: 9 },
  });
  assert.deepEqual(weightOf(skinned), { impact: "note", points: 0 });
  assert.deepEqual(weightOf(plain), { impact: "note", points: 0 });
  const health = healthOf(reportOf(skinned, plain), none, {});
  assert.equal(health.score, 100);
  assert.equal(health.verdict, "good");
});

test("what the score calls a crash risk is exactly what the task page lists as one", () => {
  const kinds: [string, Severity, Confidence, Record<string, number>][] = [
    ["plugins.master-missing", "error", "certain", {}],
    ["plugins.needs-cleaning", "warning", "certain", { navmeshes: 3 }],
    ["plugins.needs-cleaning", "warning", "certain", { navmeshes: 0 }],
    ["crashes.recent", "info", "certain", {}],
    ["crashes.in-dll", "warning", "likely", {}],
    ["crashes.mod-involved", "warning", "hint", {}],
    ["meshes.made-for-other-game", "info", "hint", { skinned: 2 }],
    ["meshes.made-for-other-game", "info", "hint", { skinned: 0 }],
    ["crash.something", "info", "certain", {}],
    ["crash.something", "error", "hint", {}],
    ["navmeshes.door-cut-off", "warning", "likely", {}],
    ["mods.collides-widely", "info", "hint", {}],
  ];
  for (const direct of [false, true]) {
    for (const [kind, severity, confidence, args] of kinds) {
      const found = finding(kind, { severity, confidence, args, direct });
      const impact = weightOf(found).impact;
      assert.equal(
        isCrashRisk(found, none, (rendered) => weightOf(rendered).impact),
        impact === "crash",
        `${kind} (${severity}, ${confidence}, direct ${direct}) is ${impact}`,
      );
      // Only things to do can crash the game.
      if (impact === "crash") {
        assert.ok(["one-click", "decide", "yourself"].includes(categoryOf(found, none) ?? ""));
      }
    }
  }
});

test("the version findings have weights and steps of their own", () => {
  const plugin = ["wrong-game", "needs-newer-game", "before-anniversary", "needs-newer-extender"];
  for (const name of plugin) {
    const found = finding(`versions.plugin-${name}`, { severity: "error", confidence: "certain" });
    assert.deepEqual(weightOf(found), { impact: "broken", points: 12 }, name);
    assert.equal(stepOf(found, none), "update", name);
  }
  for (const name of ["extender-lacks-game", "address-library-lacks-game"]) {
    const found = finding(`versions.${name}`, { severity: "error", confidence: "certain" });
    assert.deepEqual(weightOf(found), { impact: "broken", points: 20 }, name);
    assert.equal(stepOf(found, none), "update", name);
  }
  const missing = finding("versions.address-library-missing", {
    severity: "error",
    confidence: "certain",
  });
  assert.deepEqual(weightOf(missing), { impact: "broken", points: 20 });
  assert.equal(stepOf(missing, none), "install");
  // A switch-off button makes it one click, as for every kind.
  const withButton = finding("versions.plugin-wrong-game", {
    severity: "error",
    confidence: "certain",
    direct: true,
  });
  assert.equal(stepOf(withButton, none), "one-click");
  // The two guesses stay recommendations.
  for (const kind of ["versions.master-updated", "versions.loot-warning"]) {
    const guess = finding(kind, { severity: "warning", confidence: "hint" });
    assert.equal(stepOf(guess, none), "advice", kind);
    assert.equal(weightOf(guess).impact, "quality", kind);
  }
});

test("broken plugins make the game playable but poor, not crashing", () => {
  const health = healthOf(
    reportOf(finding("versions.plugin-wrong-game", { severity: "error", confidence: "certain" })),
    none,
    {},
  );
  assert.equal(health.verdict, "suffers");
  assert.ok(health.score >= 80 && health.score < 100);
});

test("findings of one kind count their mean times the square root of their number", () => {
  const one = healthOf(reportOf(finding("meshes.retexture-bypassed")), none, {});
  const four = healthOf(
    reportOf(...Array.from({ length: 4 }, () => finding("meshes.retexture-bypassed"))),
    none,
    {},
  );
  // 3 × 0.8 = 2.4 points once, 2.4 × 2 = 4.8 points for four.
  assert.equal(one.score, Math.round(100 - saturate(2.4, 15)));
  assert.equal(four.score, Math.round(100 - saturate(4.8, 15)));
  assert.equal(four.reasons[0]?.count, 4);
});

test("findings set aside and the whole-mod suggestions do not count", () => {
  const aside = finding("plugins.master-missing", { severity: "error" });
  const advice = finding("mods.collides-widely", { severity: "info", confidence: "hint" });
  const health = healthOf(reportOf(aside, advice), new Set([aside.finding.id]), {});
  assert.equal(health.score, 100);
  assert.equal(health.verdict, "good");
  assert.equal(health.setAside, 1);
  assert.equal(health.advice, 1);
});

test("a scan that could not read everything says so and costs nothing", () => {
  const health = healthOf(reportOf(finding("setup.file-unreadable")), none, {});
  assert.equal(health.incomplete, true);
  assert.equal(health.score, 100);
});

test("the reasons add up to what the score lost, and never to everything", () => {
  const many = [
    finding("plugins.master-missing", { severity: "error" }),
    finding("npcs.face-mismatch"),
    finding("npcs.face-mismatch"),
    finding("meshes.retexture-bypassed"),
    finding("plugins.identical-records", { severity: "info", confidence: "certain" }),
  ];
  const health = healthOf(reportOf(...many), none, {});
  const lost = health.reasons.reduce((sum, reason) => sum + reason.points, 0);
  // The reasons below half a point are not listed, so a little may be missing.
  assert.ok(Math.abs(100 - health.score - lost) < 1.5, `${health.score} and ${lost}`);
  assert.ok(health.score > 0);
  assert.deepEqual(
    health.reasons.map(({ points }) => points),
    [...health.reasons.map(({ points }) => points)].sort((a, b) => b - a),
  );
});

test("a score never reaches zero, however much is wrong", () => {
  const crowd = Array.from({ length: 400 }, () =>
    finding("plugins.master-missing", { severity: "error" }),
  );
  const health = healthOf(reportOf(...crowd), none, {});
  assert.ok(health.score > 0 && health.score <= 41);
  assert.equal(health.verdict, "crashes");
});

test("saturation: close to the raw points while small, never over the cap", () => {
  assert.ok(Math.abs(saturate(1, 60) - 1) < 0.02);
  assert.ok(saturate(10_000, 60) <= 60);
  assert.ok(saturate(200, 60) < saturate(400, 60));
  assert.equal(saturate(5, 0), 0);
});

test("an unknown kind counts by its severity and confidence", () => {
  assert.deepEqual(weightOf(finding("x.error", { severity: "error" })), {
    impact: "broken",
    points: 10,
  });
  assert.deepEqual(weightOf(finding("x.warning", { severity: "warning" })), {
    impact: "quality",
    points: 3,
  });
  assert.deepEqual(weightOf(finding("x.guess", { severity: "warning", confidence: "hint" })), {
    impact: "quality",
    points: 2,
  });
  assert.deepEqual(weightOf(finding("x.note", { severity: "info" })), {
    impact: "note",
    points: 0,
  });
});

test("paths decided on their page count half until the patch, and not at all once accepted", () => {
  const broken = finding("navmeshes.paths-broken");
  const report = {
    ...reportOf(broken),
    pathConflicts: [
      {
        navmesh: "skyrim.esm:000a01",
        place: "Tamriel 1,1",
        location: { type: "exterior", world: "Tamriel", x: 1, y: 1 },
        winner: "Later.esp",
        losers: ["Earlier.esp"],
        doorsCutOff: 0,
        finding: broken.finding.id,
        state: { type: "broken", loser: "Earlier.esp", lost: [] },
      },
    ],
  } as unknown as RenderedReport;
  const open = healthOf(report, none, {});
  const waiting = healthOf(report, none, {
    "pathfix:skyrim.esm:000a01": JSON.stringify({
      navmesh: "skyrim.esm:000a01",
      location: { type: "exterior", world: "Tamriel", x: 1, y: 1 },
      loser: "Earlier.esp",
    }),
  });
  const accepted = healthOf(report, none, { "pathfix:skyrim.esm:000a01": "leave" });
  assert.ok(open.score < waiting.score, `${open.score} < ${waiting.score}`);
  assert.ok(waiting.score < 100);
  assert.equal(accepted.score, 100);
  assert.equal(accepted.verdict, "good");
});

test("a guess the task page lists as a recommendation takes nothing off the score", () => {
  const guess = finding("x.guess", { severity: "warning", confidence: "hint" });
  assert.equal(stepOf(guess, none), "advice");
  const health = healthOf(reportOf(guess), none, {});
  assert.equal(health.score, 100);
  assert.equal(health.advice, 1);
  assert.deepEqual(health.reasons, []);
});

test("a spot decided in a way that hides nothing is not left waiting for a patch", () => {
  const collision = finding("objects.overlapping");
  const part = (plugin: string, hideable: boolean) => ({
    hideable,
    name: "Wall",
    object: { plugin, id: 1 },
    plugin,
    suggested: false,
  });
  const spot = {
    finding: collision.finding.id,
    console: "coc x",
    objects: 2,
    parts: [part("A.esp", false), part("B.esp", true)],
  } as unknown as MapSpot;
  // A.esp's side is chosen, but nothing of A.esp may be hidden.
  const stands = collisionSpots([collision], [spot], new Set(), none, {
    [collision.finding.id]: "A.esp",
  });
  assert.equal(stands.length, 1);
  assert.equal(stands[0]?.state, "kept");
});
