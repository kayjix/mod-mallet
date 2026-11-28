// Tests of how the task counts agree with the task page's lists, with
// made-up findings and duels.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  countFindings,
  duelsOnTasks,
  isFileDuel,
  isListed,
  NO_DUELS,
  openTaskCount,
} from "../src/arrange.ts";
import type { RenderedDuel, RenderedFinding } from "../src/generated/rendered-report";
import { weightOf } from "../src/health.ts";
import { countCategories, planView } from "../src/task-plan.ts";

let serial = 0;

function finding(kind: string, severity: "error" | "warning" | "info" = "error"): RenderedFinding {
  serial += 1;
  return {
    actions: [],
    confidenceLabel: "",
    explanation: "",
    finding: {
      id: `${kind}:${serial}`,
      kind,
      severity,
      confidence: "certain",
      args: {},
      subject: { type: "file", path: `data/${serial}.esp` },
      provider: { source: "vortex", id: "m", name: "M" },
    } as RenderedFinding["finding"],
    headline: kind,
    remedy: "",
    severityLabel: "",
    summary: "",
    title: kind,
  };
}

function duel(id: string, topic: string, findings: RenderedFinding[]): RenderedDuel {
  return {
    duel: { id, findings: findings.map(({ finding: { id } }) => id), topics: [{ topic }] },
    topicLabels: [],
  } as unknown as RenderedDuel;
}

const none = new Set<string>();
const impactOf = (rendered: RenderedFinding) => weightOf(rendered).impact;

test("a finding that belongs to a duel is not a task of its own", () => {
  const inDuel = finding("plugins.requirement-missing");
  const alone = finding("plugins.requirement-missing");
  const duels = [duel("a|b", "textures", [inDuel])];
  const onTasks = duelsOnTasks(duels, {});

  assert.equal(openTaskCount([inDuel, alone], none, NO_DUELS), 2);
  // The duel itself waits for a side: one thing to do, counted once.
  assert.equal(openTaskCount([inDuel, alone], none, onTasks), 2);
  assert.equal(onTasks.open, 1);
  assert.equal(countFindings([inDuel, alone], none, onTasks).tasks, 2);
});

test("a decided duel is no longer a thing to do", () => {
  const inDuel = finding("plugins.requirement-missing");
  const duels = [duel("a|b", "textures", [inDuel])];
  const onTasks = duelsOnTasks(duels, { "a|b": 0 });
  assert.equal(openTaskCount([inDuel], none, onTasks), 0);
});

test("duels about placed objects are not tasks, but their findings are not listed either", () => {
  const placed = finding("objects.duplicated");
  const duels = [duel("c|d", "objects", [placed])];
  assert.equal(isFileDuel(duels[0] as RenderedDuel), false);
  assert.equal(duelsOnTasks(duels, {}).open, 0);
});

test("the count of everything open equals the numbered parts of its list", () => {
  const listedOne = finding("plugins.requirement-missing");
  const listedTwo = finding("npcs.face-mismatch", "warning");
  const inDuel = [
    finding("npcs.face-mismatch", "warning"),
    finding("meshes.retexture-bypassed", "warning"),
  ];
  const aside = finding("plugins.master-missing");
  const note = finding("assets.loose-over-archive", "info");
  const findings = [listedOne, listedTwo, ...inDuel, aside, note];
  const ignored = new Set([aside.finding.id]);
  const duels = [duel("a|b", "textures", inDuel), duel("c|d", "meshes", [])];
  const onTasks = duelsOnTasks(duels, { "c|d": 1 });

  const listed = findings.filter((rendered) => isListed(rendered, ignored, onTasks));
  const parts = planView(listed, ignored, impactOf, "open");
  // The decision part holds the open duels besides its findings.
  const shown = parts.reduce((sum, part) => sum + part.count, 0) + onTasks.open;

  assert.equal(openTaskCount(findings, ignored, onTasks), shown);
  assert.equal(shown, 3);
  const tiles = countCategories(listed, ignored, impactOf);
  assert.equal(tiles["one-click"].count + tiles.decide.count + tiles.yourself.count, 2);
});

test("a count never exceeds its list when every open task is in a duel", () => {
  const inDuel = finding("npcs.face-mismatch", "warning");
  const onTasks = duelsOnTasks([duel("a|b", "faces", [inDuel])], { "a|b": 0 });
  assert.equal(openTaskCount([inDuel], none, onTasks), 0);
  const listed = [inDuel].filter((rendered) => isListed(rendered, none, onTasks));
  assert.deepEqual(planView(listed, none, impactOf, "open"), []);
});
