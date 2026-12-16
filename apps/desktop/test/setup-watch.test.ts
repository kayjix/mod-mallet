import assert from "node:assert/strict";
import { test } from "node:test";
import type { WatchPoll } from "../src/generated/watch-poll.ts";
import { findingChanges, stepFor } from "../src/setup-watch.ts";

const due = (plan: Extract<WatchPoll, { type: "due" }>["plan"]): WatchPoll => ({
  type: "due",
  plan,
  changed: ["deployment"],
});

test("nothing happens while the setup is still changing or when nothing changed", () => {
  assert.deepEqual(stepFor({ type: "idle" }, "auto"), { kind: "nothing" });
  assert.deepEqual(stepFor({ type: "settling" }, "auto"), { kind: "nothing" });
});

test("automatic reads what the engine named, a whole scan only when it says so", () => {
  assert.deepEqual(stepFor(due({ type: "targeted", parts: ["manager"] }), "auto"), {
    kind: "recheck",
    parts: ["manager"],
  });
  assert.deepEqual(stepFor(due({ type: "full" }), "auto"), { kind: "scan" });
  assert.deepEqual(stepFor(due({ type: "nothing" }), "auto"), { kind: "nothing" });
});

test("asking only nudges, and off does nothing", () => {
  assert.deepEqual(stepFor(due({ type: "full" }), "ask"), { kind: "nudge" });
  assert.deepEqual(stepFor(due({ type: "targeted", parts: ["patches"] }), "ask"), {
    kind: "nudge",
  });
  assert.deepEqual(stepFor(due({ type: "full" }), "off"), { kind: "nothing" });
});

test("a re-check tells which findings are new and which are gone", () => {
  const changes = findingChanges(["a", "b", "c"], ["b", "c", "d", "e"]);
  assert.deepEqual([...changes.added].sort(), ["d", "e"]);
  assert.deepEqual([...changes.gone], ["a"]);
  const same = findingChanges(["a"], ["a"]);
  assert.equal(same.added.size + same.gone.size, 0);
});
