// Tests of the journal of automatic runs (ADR 0116): one run's decisions
// and requests taken back with one button, leaving what the user changed
// since.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { PatchBook, StepRun } from "../src/generated/patch-book";
import {
  decisionsDiff,
  KEPT_RUNS,
  ruleChanges,
  undoDecisions,
  undoRequests,
  undoRules,
  untickedDiff,
  withRun,
} from "../src/run-journal.ts";

const before = { "spot:a": "Roads.esp", "spot:b": null, "object:c|1": "C.esp" };
const after = { "spot:a": "City.esp", "spot:b": null, "spot:new": "Roads.esp", "duel:x": "0" };

function book(decisions: Record<string, string | null>): PatchBook {
  return { active: "p", patches: [{ id: "p", name: "P", decisions, unticked: [] }] };
}

function run(): StepRun {
  return {
    id: "r1",
    at: 1,
    patch: "p",
    decisions: decisionsDiff(before, after),
    requests: [
      { action: { type: "sort-plugins" }, status: "applied" },
      {
        action: { type: "disable-plugins", plugins: ["Old.esp"] },
        undo: { type: "enable-plugins", plugins: ["Old.esp"] },
        status: "applied",
      },
      {
        action: { type: "load-after", plugin: "F.esp", after: "C.esp" },
        undo: { type: "remove-load-after", plugin: "F.esp", after: "C.esp" },
        status: "no-answer",
      },
    ],
    undone: false,
  };
}

test("a run keeps every key it set, changed or took out", () => {
  assert.deepEqual(decisionsDiff(before, after), [
    { key: "duel:x", had: false, before: null, after: "0", removed: false },
    { key: "object:c|1", had: true, before: "C.esp", after: null, removed: true },
    { key: "spot:a", had: true, before: "Roads.esp", after: "City.esp", removed: false },
    { key: "spot:new", had: false, before: null, after: "Roads.esp", removed: false },
  ]);
});

test("undoing a run brings the decisions back as they were", () => {
  const { book: undone, kept } = undoDecisions(withRun(book(after), run()), run());
  assert.equal(kept, 0);
  assert.deepEqual(undone.patches[0]?.decisions, before);
  assert.equal(undone.runs?.[0]?.undone, true);
});

test("what the user changed after the run stays as the user made it", () => {
  const since = { ...after, "spot:a": "Other.esp", "object:c|1": "Mine.esp" };
  const { book: undone, kept } = undoDecisions(book(since), run());
  assert.equal(kept, 2);
  assert.equal(undone.patches[0]?.decisions["spot:a"], "Other.esp");
  assert.equal(undone.patches[0]?.decisions["object:c|1"], "Mine.esp");
  assert.equal(undone.patches[0]?.decisions["spot:new"], undefined);
});

test("requests are taken back the last first, those not carried out left out", () => {
  assert.deepEqual(undoRequests(run()), {
    actions: [{ type: "enable-plugins", plugins: ["Old.esp"] }],
    without: 1,
  });
});

test("the book keeps the last runs only", () => {
  let kept = book({});
  for (let at = 0; at < KEPT_RUNS + 3; at += 1) {
    kept = withRun(kept, { ...run(), id: `r${at}` });
  }
  assert.equal(kept.runs?.length, KEPT_RUNS);
  assert.equal(kept.runs?.[0]?.id, "r3");
});

const rule = (prefer: string | null) => ({
  id: "a|b|inside",
  mods: ["A", "B"] as [string, string],
  prefer,
  area: "inside",
});

test("a run's pair rules go with the run, an older rule comes back", () => {
  const older = { ...book({}), pairRules: [rule("A")] };
  const changes = ruleChanges(older, [rule("B")]);
  const ruled = { ...older, pairRules: [rule("B")] };
  const { book: back, kept } = undoRules(ruled, { ...run(), rules: changes });
  assert.equal(kept, 0);
  assert.equal(back.pairRules?.[0]?.prefer, "A");

  const fresh = ruleChanges(book({}), [rule("B")]);
  const { book: gone } = undoRules(ruled, { ...run(), rules: fresh });
  assert.equal(gone.pairRules, undefined);
});

test("a rule the user changed after the run is left", () => {
  const changes = ruleChanges(book({}), [rule("B")]);
  const since = { ...book({}), pairRules: [rule("A")] };
  const { book: back, kept } = undoRules(since, { ...run(), rules: changes });
  assert.equal(kept, 1);
  assert.equal(back.pairRules?.[0]?.prefer, "A");
});

test("undoing a run ticks again what it unticked and unticks what it ticked", () => {
  const was: PatchBook = {
    active: "p",
    patches: [
      { id: "p", name: "P", decisions: {}, unticked: ["spot:a"] },
      { id: "q", name: "Q", decisions: {}, unticked: [] },
    ],
  };
  const now: PatchBook = {
    active: "p",
    patches: [
      { id: "p", name: "P", decisions: {}, unticked: [] },
      { id: "q", name: "Q", decisions: {}, unticked: ["spot:b"] },
    ],
  };
  const changes = untickedDiff(was, now);
  assert.deepEqual(changes, [
    { patch: "p", added: [], removed: ["spot:a"] },
    { patch: "q", added: ["spot:b"], removed: [] },
  ]);
  const { book: undone } = undoDecisions(now, { ...run(), unticked: changes });
  assert.deepEqual(undone.patches[0]?.unticked, ["spot:a"]);
  assert.deepEqual(undone.patches[1]?.unticked, []);
});
