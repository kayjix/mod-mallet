// Tests of what Step by step's automatic mode takes on its own (ADR 0116)
// and what it leaves, with made-up findings and duels.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  AUTO_STEPS,
  duelsPlan,
  findingsPlan,
  stepsOfScope,
  undoOf,
} from "../src/automatic-plan.ts";
import { bytePicks } from "../src/automatic-technical.ts";
import type { Action, RenderedDuel, RenderedFinding } from "../src/generated/rendered-report";

function finding(
  id: string,
  kind: string,
  actions: Action[] = [],
  severity = "warning",
): RenderedFinding {
  return {
    finding: { id, kind, severity, confidence: "certain", actions, subject: {}, args: {} },
    headline: `${kind} ${id}`,
    actions: [],
  } as unknown as RenderedFinding;
}

const mod = (name: string) => ({ source: "vortex", id: name, name });

test("what the user already did, or the game already does, is carried out", () => {
  const { requests, left } = findingsPlan(
    [
      finding("a", "plugins.switched-off-but-loaded", [{ type: "deploy" }]),
      finding("b", "plugins.switched-off-but-loaded", [
        { type: "disable-plugins", plugins: ["Old.esp"] },
      ]),
      finding("c", "plugins.switched-off-but-loaded", [
        { type: "disable-plugins", plugins: ["Old.esp", "Old - Patch.esp"] },
      ]),
      finding("d", "plugins.game-rewrote-load-order", [
        { type: "enable-mod", mod: mod("Forge") },
        { type: "disable-plugins", plugins: ["Forge Patch.esp"] },
      ]),
    ],
    new Set(),
  );
  assert.deepEqual(
    requests.map((request) => [request.finding, request.action.type, request.undo?.type ?? null]),
    [
      ["a", "deploy", null],
      ["b", "disable-plugins", "enable-plugins"],
      ["d", "disable-plugins", "enable-plugins"],
    ],
  );
  // Others build on the plugin: the user decides.
  assert.deepEqual(
    left.map((item) => [item.id, item.why]),
    [["c", "several-plugins"]],
  );
});

test("installers, whole mods, versions and crashes are left, with why", () => {
  const { requests, left } = findingsPlan(
    [
      finding("v", "versions.extender-lacks-game", [], "error"),
      finding("x", "crashes.in-dll", [], "error"),
      finding("i", "installer.options-now-recommended", [
        { type: "reinstall-mod", mod: mod("Hub") } as Action,
      ]),
      finding("m", "mods.collides-widely", [{ type: "disable-mod", mod: mod("Big") }]),
      finding("o", "objects.overlapping"),
      finding("n", "plugins.loot-note", [], "info"),
      finding("s", "plugins.loot-warning"),
    ],
    new Set(["s"]),
  );
  assert.deepEqual(requests, []);
  assert.deepEqual(
    left.map((item) => [item.id, item.why, item.step]),
    [
      ["v", "blocker", "blockers"],
      ["x", "blocker", "blockers"],
      ["i", "installer", "installers"],
      ["m", "whole-mod", "mods"],
    ],
  );
});

test("every request but a sort and a deployment has its way back", () => {
  const overrides: Action = {
    type: "file-overrides",
    files: ["textures/a.dds"],
    leave_out: [mod("A")],
    provide: [mod("B")],
  };
  assert.deepEqual(undoOf(overrides), {
    type: "file-overrides",
    files: ["textures/a.dds"],
    leave_out: [mod("B")],
    provide: [mod("A")],
  });
  assert.deepEqual(undoOf({ type: "load-after", plugin: "Faces.esp", after: "College.esp" }), {
    type: "remove-load-after",
    plugin: "Faces.esp",
    after: "College.esp",
  });
  assert.deepEqual(undoOf({ type: "load-last", plugins: ["P - Mod Mallet Paths.esp"] }), {
    type: "stop-load-last",
    plugins: ["P - Mod Mallet Paths.esp"],
  });
  assert.equal(undoOf({ type: "sort-plugins" }), null);
  assert.equal(undoOf({ type: "deploy" }), null);
});

function duel(
  id: string,
  topics: string[],
  suggestion: { reason: string; side: number } | null,
  findings: string[] = [],
): RenderedDuel {
  return {
    duel: {
      id,
      findings,
      resolutions: [],
      sides: [
        { name: "College", plugins: ["College.esp"] },
        { name: "Faces", plugins: ["Faces.esp"] },
      ],
      suggestion,
      topics: topics.map((topic) => ({ topic, count: 1 })),
    },
    topicLabels: [],
  } as unknown as RenderedDuel;
}

test("duels are decided where the mod was built on the other, or for faces alone", () => {
  const faceRule = finding("face-1", "npcs.face-mismatch", [
    { type: "load-after", plugin: "Faces.esp", after: "College.esp" },
  ]);
  const byId = new Map([[faceRule.finding.id, faceRule]]);
  const { picks, left } = duelsPlan(
    [
      duel("built", ["textures"], { reason: "built-on", side: 0 }),
      duel("specialist", ["textures"], { reason: "specialist", side: 1 }),
      duel("faces", ["faces"], null, ["face-1"]),
      duel("mixed", ["faces", "textures"], null, ["face-1"]),
      duel("done", ["textures"], { reason: "built-on", side: 1 }),
      duel("menus", ["files"], { reason: "technical-files", side: 1 }),
    ],
    { done: 1 },
    byId,
  );
  assert.deepEqual(
    picks.map((pick) => [pick.duel.id, pick.side, pick.why]),
    [
      ["built", 0, "built-on"],
      ["faces", 1, "face"],
      ["menus", 1, "technical-files"],
    ],
  );
  assert.deepEqual(
    left.map((item) => item.id),
    ["specialist", "mixed"],
  );
});

test("bytes settle duels of identical files and of the DLL that fits the game", async () => {
  const mod = (id: string) => ({ source: "vortex", id, name: id });
  const withFiles = (id: string, paths: string[]): RenderedDuel => {
    const made = duel(id, ["files"], null);
    made.duel.files = paths.map((path) => ({ path, topic: "files" }));
    made.duel.topics = [{ topic: "files", count: paths.length, winning: 1 }];
    made.duel.sides = [
      { name: "A", mod: mod("a") },
      { name: "B", mod: mod("b") },
    ];
    return made;
  };
  const same = withFiles("same", ["scripts/a.pex"]);
  const dll = withFiles("dll", ["skse/plugins/x.dll"]);
  const differ = withFiles("differ", ["scripts/b.pex"]);
  const left = ["same", "dll", "differ", "taste-pic"].map((id) => ({
    id,
    label: id,
    why: "taste" as const,
    step: "files" as const,
  }));
  const version = (provider: string, extra: object) => ({
    archive: null,
    provider: mod(provider),
    size: 1,
    staged: false,
    ...extra,
  });
  const compare = async (paths: string[]) =>
    paths.map((path) => ({
      path,
      versions:
        path === "scripts/a.pex"
          ? [version("a", {}), version("b", { sameAs: 0 })]
          : path.endsWith(".dll")
            ? [version("a", { fitsGame: false }), version("b", { fitsGame: true })]
            : [version("a", {}), version("b", {})],
    }));
  const { picks, left: rest } = await bytePicks(
    compare as never,
    [same, dll, differ, withFiles("taste-pic", ["textures/a.dds"])],
    left,
  );
  assert.deepEqual(
    picks.map((pick) => [pick.duel.id, pick.side, pick.why]),
    [
      ["same", 1, "identical-files"],
      ["dll", 1, "technical-files"],
    ],
  );
  assert.deepEqual(
    rest.map((item) => item.id),
    ["differ", "taste-pic"],
  );
});

test("a run limited to one sort goes through only the steps that sort needs", () => {
  assert.equal(stepsOfScope("all").size, AUTO_STEPS.length);
  // Every limited run starts with the ready check and ends with the check.
  for (const scope of ["cleanup", "files", "places", "paths", "patch"] as const) {
    const steps = stepsOfScope(scope);
    assert.ok(steps.has("ready") && steps.has("check"));
    assert.ok(steps.size < AUTO_STEPS.length);
  }
  // What decides places or paths must write the patch; the clean-up does not.
  assert.ok(stepsOfScope("places").has("patch"));
  assert.ok(stepsOfScope("paths").has("patch"));
  assert.ok(stepsOfScope("files").has("patch"));
  assert.equal(stepsOfScope("cleanup").has("patch"), false);
  assert.equal(stepsOfScope("patch").has("places"), false);
});

test("a refused door merge is listed for the places' step, not dropped", () => {
  const { requests, left } = findingsPlan([finding("d", "doors.merge-refused")], new Set());
  assert.deepEqual(requests, []);
  assert.deepEqual(
    left.map((item) => [item.id, item.why, item.step]),
    [["d", "merge-refused", "places"]],
  );
});
