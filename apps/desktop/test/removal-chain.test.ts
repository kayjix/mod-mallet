// Tests of what removing a mod left behind, as the task page groups it and
// as the Mods page previews it, with made-up mods and plugins.

import assert from "node:assert/strict";
import { test } from "node:test";
import { buildGraph, chainOf, focusOf, pluginsOfMod, strandedBy } from "../src/dependencies.ts";
import type {
  Action,
  LoadedPlugin,
  ModInfo,
  RenderedAction,
  RenderedFinding,
} from "../src/generated/rendered-report";
import { actionKey, removalGroups, requestsToRun, withOutcome } from "../src/removal-chain.ts";

let serial = 0;

const hub = { source: "vortex", id: "hub", name: "Lighting Hub" };
const patches = { source: "vortex", id: "patches", name: "Town Patches" };
const college = { source: "vortex", id: "college", name: "Immersive College" };

const reinstallHub: Action = {
  type: "reinstall-mod",
  mod: hub,
  untick: [
    {
      page: 1,
      pages: 2,
      step: "Patches",
      group: "Mods",
      option: "College",
      index: 0,
      description: "",
    },
  ],
};

function rendered(action: Action): RenderedAction {
  return {
    action,
    label: `${action.type}`,
    description: "",
    guide: [],
    leaveOut:
      action.type === "reinstall-mod"
        ? (action.untick ?? []).map((tick) => ({ tick, pageLabel: "Page 1 of 2" }))
        : [],
  } as RenderedAction;
}

function finding(
  kind: string,
  args: Record<string, string | number>,
  actions: Action[],
): RenderedFinding {
  serial += 1;
  return {
    actions: actions.map(rendered),
    confidenceLabel: "",
    explanation: "",
    finding: {
      id: `${kind}:${serial}`,
      kind,
      severity: "error",
      confidence: "certain",
      args,
      subject: { type: "file", path: `data/${serial}.esp` },
    } as RenderedFinding["finding"],
    headline: "",
    remedy: "",
    severityLabel: "",
    summary: "",
    title: "",
  };
}

const none = new Set<string>();

test("what a removed mod left behind is one group, one step per mod, reinstalls first", () => {
  const enable: Action = { type: "enable-mod", mod: college };
  const findings = [
    finding(
      "plugins.master-missing",
      { plugin: "Town - College patch.esp", wayOut: "plugin", gone: "Immersive College" },
      [{ type: "disable-plugins", plugins: ["Town - College patch.esp"] }, enable],
    ),
    finding(
      "plugins.master-missing",
      { plugin: "Hub - College patch.esp", wayOut: "reinstall", gone: "Immersive College" },
      [reinstallHub, enable, { type: "disable-mod", mod: hub }],
    ),
    finding(
      "installer.options-no-longer-fit",
      { mod: "Lighting Hub", plugins: "Hub - College patch.esp", gone: "Immersive College" },
      [{ ...reinstallHub }],
    ),
    finding("plugins.master-missing", { plugin: "Other.esp", wayOut: "plugin", gone: "" }, [
      { type: "disable-plugins", plugins: ["Other.esp"] },
    ]),
  ];
  const groups = removalGroups(findings, none);
  assert.equal(groups.length, 1);
  const [group] = groups;
  assert.equal(group?.gone, "Immersive College");
  assert.equal(group?.plugins, 2);
  assert.deepEqual(
    group?.steps.map((step) => [step.way, step.plugins, step.findings.length]),
    [
      ["reinstall", ["Hub - College patch.esp"], 2],
      ["plugin", ["Town - College patch.esp"], 1],
    ],
  );
  assert.deepEqual(group?.steps[0]?.options, ["Patches › Mods › College"]);
  assert.deepEqual(group?.back?.action, enable);

  // A finding set aside is not part of it.
  const aside = new Set([findings[0]?.finding.id ?? ""]);
  assert.equal(removalGroups(findings, aside)[0]?.steps.length, 1);
});

test("taking every step merges the plugins to switch off into one request", () => {
  const findings = ["A.esp", "B.esp", "a.esp"].map((plugin) =>
    finding("plugins.master-missing", { plugin, wayOut: "plugin", gone: "Gone" }, [
      { type: "disable-plugins", plugins: [plugin, "Shared.esp"] },
    ]),
  );
  findings.push(
    finding("plugins.master-missing", { plugin: "C.esp", wayOut: "patch-mod", gone: "Gone" }, [
      { type: "disable-mod", mod: patches },
    ]),
  );
  const [group] = removalGroups(findings, none);
  assert.ok(group !== undefined);
  assert.deepEqual(
    requestsToRun(group).map(({ action }) => action),
    [
      { type: "disable-mod", mod: patches },
      { type: "disable-plugins", plugins: ["A.esp", "Shared.esp", "B.esp"] },
    ],
  );
});

test("each request of more than fifty plugins answers for the steps it switches off", () => {
  // 60 plugins, one step each: the first request takes 50, the second 10.
  const findings = Array.from({ length: 60 }, (_, place) =>
    finding("plugins.master-missing", { plugin: `P${place}.esp`, wayOut: "plugin", gone: "Gone" }, [
      { type: "disable-plugins", plugins: [`P${place}.esp`] },
    ]),
  );
  const [group] = removalGroups(findings, none);
  assert.ok(group !== undefined);
  const requests = requestsToRun(group);
  assert.deepEqual(
    requests.map(({ keys }) => keys.length),
    [50, 10],
  );
  // The first request fails, the second goes through: only the last ten count as handed on.
  const spoilt = new Set<string>();
  const failed = { outcome: { status: "failed" } };
  const started = { outcome: { status: "started" } };
  let known = withOutcome(new Map(), requests[0]?.keys ?? [], failed, spoilt);
  known = withOutcome(known, requests[1]?.keys ?? [], started, spoilt);
  const statuses = group.steps.map((step) => known.get(step.key)?.outcome.status);
  assert.equal(statuses.filter((status) => status === "failed").length, 50);
  assert.equal(statuses.filter((status) => status === "started").length, 10);
});

test("a step split over two requests is not handed on when one of them failed", () => {
  const spoilt = new Set<string>();
  let known = withOutcome(new Map(), ["split"], { outcome: { status: "no-answer" } }, spoilt);
  known = withOutcome(known, ["split", "other"], { outcome: { status: "started" } }, spoilt);
  assert.equal(known.get("split")?.outcome.status, "no-answer");
  assert.equal(known.get("other")?.outcome.status, "started");
  // A new run starts afresh.
  known = withOutcome(known, ["split"], { outcome: { status: "started" } }, new Set());
  assert.equal(known.get("split")?.outcome.status, "started");
});

test("an installer with patches for two mods that went is the same step in both groups", () => {
  const twice: Action = { ...reinstallHub };
  const findings = ["Immersive College", "Open Cities"].map((gone) =>
    finding("installer.options-no-longer-fit", { mod: "Lighting Hub", plugins: "x.esp", gone }, [
      twice,
    ]),
  );
  const groups = removalGroups(findings, none);
  assert.equal(groups.length, 2);
  // One key: the window keeps one outcome for it, so it is taken once.
  assert.equal(groups[0]?.steps[0]?.key, groups[1]?.steps[0]?.key);
});

test("the same action is the same key whatever the order of its fields", () => {
  assert.equal(
    actionKey({ type: "disable-mod", mod: { source: "vortex", id: "x", name: "X" } }),
    actionKey({ mod: { name: "X", id: "x", source: "vortex" }, type: "disable-mod" } as Action),
  );
});

const mods: ModInfo[] = [hub, patches, college].map(
  (mod) => ({ mod, enabled: true }) as unknown as ModInfo,
);

function loaded(
  name: string,
  masters: string[],
  provider: typeof hub | null,
  option?: string,
): LoadedPlugin {
  return { name, origin: "mod", masters, provider: provider ?? undefined, option } as LoadedPlugin;
}

/** A college mod, a hub patch for it from an installer option, a patch mod only for it, and a town mod with one patch for it. */
const loadOrder = [
  { name: "Skyrim.esm", origin: "game", masters: [] } as LoadedPlugin,
  loaded("College.esp", ["Skyrim.esm"], college),
  loaded("Hub.esp", ["Skyrim.esm"], hub),
  loaded("Hub - College patch.esp", ["Hub.esp", "College.esp"], hub, "Patches › College"),
  loaded("Patch - College.esp", ["College.esp"], patches),
  loaded("Patch - College extra.esp", ["Patch - College.esp"], patches),
  loaded("Town.esp", ["Skyrim.esm"], null),
  loaded("Town - College.esp", ["Town.esp", "College.esp"], null),
];

test("switching a mod off previews the way out of everything it leaves behind", () => {
  const graph = buildGraph(loadOrder, mods);
  const gone = pluginsOfMod(graph, "college");
  assert.deepEqual(
    strandedBy(graph, gone).map((place) => graph.nodes[place]?.name),
    [
      "Hub - College patch.esp",
      "Patch - College.esp",
      "Patch - College extra.esp",
      "Town - College.esp",
    ],
  );
  assert.deepEqual(
    chainOf(graph, gone).map((entry) => [entry.label, entry.way, entry.options]),
    [
      ["Lighting Hub", "reinstall", ["Patches › College"]],
      ["Town Patches", "patch-mod", []],
      ["Town - College", "plugin", []],
    ],
  );
});

test("a focused view goes two steps each way and lists a plugin once", () => {
  const graph = buildGraph(loadOrder, mods);
  const focus = pluginsOfMod(graph, "patches");
  const { needs, neededBy } = focusOf(graph, focus);
  assert.deepEqual(
    needs.groups.map((group) => group.label),
    ["Immersive College"],
  );
  // The game's own plugins are not listed at the second level.
  assert.equal(needs.next.get("mod:college"), undefined);
  assert.deepEqual(neededBy.groups, []);

  const college = focusOf(graph, pluginsOfMod(graph, "college"));
  assert.deepEqual(
    college.neededBy.groups.map((group) => group.label),
    ["Lighting Hub", "Town Patches", "Town - College"],
  );
  // The patch's extra plugin is reached through the patch, at the second level only.
  assert.equal(
    college.neededBy.groups.find((group) => group.label === "Town Patches")?.plugins.length,
    1,
  );
  assert.deepEqual(
    college.neededBy.next.get("mod:patches")?.map((group) => group.label),
    ["Town Patches"],
  );
});
