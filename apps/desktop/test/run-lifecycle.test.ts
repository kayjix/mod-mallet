import assert from "node:assert/strict";
import { test } from "node:test";
import {
  NO_RUN,
  type RunEvent,
  type RunLifecycle,
  reduceRun,
  showsRunningSign,
  stopNeedsConfirm,
  tileClickAction,
} from "../src/run-lifecycle.ts";

const after = (...events: RunEvent[]): RunLifecycle =>
  events.reduce(reduceRun, NO_RUN as RunLifecycle);

test("R2 closing the panel never stops a run that works", () => {
  const closed = after({ type: "begin" }, { type: "close" });
  assert.equal(closed.phase, "running");
  assert.equal(closed.open, false);
  // Also while it is stopping, and with something already written.
  const stopping = after({ type: "begin" }, { type: "wrote" }, { type: "stop" }, { type: "close" });
  assert.equal(stopping.phase, "stopping");
  assert.equal(stopping.wrote, true);
});

test("R2 only an explicit stop ends a run early, after the step it is in", () => {
  const stopping = after({ type: "begin" }, { type: "stop" });
  assert.equal(stopping.phase, "stopping");
  assert.equal(
    after({ type: "begin" }, { type: "stop" }, { type: "end", stopped: true }).phase,
    "stopped",
  );
  assert.equal(after({ type: "begin" }, { type: "end" }).phase, "finished");
  // Nothing to stop when nothing runs.
  assert.equal(after({ type: "stop" }).phase, "idle");
});

test("R2 stopping asks first only where something was already written", () => {
  assert.equal(stopNeedsConfirm(after({ type: "begin" })), false);
  assert.equal(stopNeedsConfirm(after({ type: "begin" }, { type: "wrote" })), true);
  // Already stopping: no second question.
  assert.equal(
    stopNeedsConfirm(after({ type: "begin" }, { type: "wrote" }, { type: "stop" })),
    false,
  );
});

test("R3 a tile or step shows the run that works and asks only where none is", () => {
  assert.equal(tileClickAction("idle", false), "ask");
  for (const phase of ["running", "stopping", "finished", "stopped"] as const) {
    assert.equal(tileClickAction(phase, true), "show");
  }
});

test("R3 a second run never begins beside one that works", () => {
  const working = after({ type: "begin" }, { type: "wrote" });
  assert.equal(reduceRun(working, { type: "begin" }), working);
  // A finished one is replaced by the next.
  const next = reduceRun(after({ type: "begin" }, { type: "end" }), { type: "begin" });
  assert.equal(next.phase, "running");
  assert.equal(next.wrote, false);
});

test("R3 opening the panel on a run that works says it is the same run", () => {
  const reopened = after({ type: "begin" }, { type: "close" }, { type: "open" });
  assert.equal(reopened.open, true);
  assert.equal(reopened.reopened, true);
  assert.equal(reopened.phase, "running");
  // Closing again forgets it.
  assert.equal(reduceRun(reopened, { type: "close" }).reopened, false);
  // A question on a tile is no reopening.
  assert.equal(after({ type: "open" }).reopened, false);
});

test("R2 a finished run shows its result until it is closed", () => {
  const done = after({ type: "begin" }, { type: "end" });
  assert.equal(done.phase, "finished");
  assert.equal(done.open, true);
  assert.equal(reduceRun(done, { type: "forget" }).phase, "idle");
  assert.deepEqual(reduceRun(done, { type: "close" }), NO_RUN);
});

test("R2 the running sign shows while a run works out of sight, and only then", () => {
  const hidden = after({ type: "begin" }, { type: "close" });
  assert.equal(showsRunningSign(hidden, { fromTile: true }, "overview"), true);
  assert.equal(showsRunningSign(hidden, { fromTile: true }, "mods"), true);
  // The panel is on screen over the overview.
  const open = after({ type: "begin" });
  assert.equal(showsRunningSign(open, { fromTile: true }, "overview"), false);
  assert.equal(showsRunningSign(open, { fromTile: true }, "mods"), true);
  // A run of Step by step is on its page.
  assert.equal(showsRunningSign(open, { fromTile: false }, "review"), false);
  assert.equal(showsRunningSign(open, { fromTile: false }, "overview"), true);
  // Nothing works: no sign.
  assert.equal(showsRunningSign(NO_RUN, { fromTile: true }, "mods"), false);
  assert.equal(
    showsRunningSign(after({ type: "begin" }, { type: "end" }), { fromTile: true }, "mods"),
    false,
  );
});

test("R3 a result of Step by step never blocks a tile, a result of a tile is shown", () => {
  assert.equal(tileClickAction("finished", false), "ask");
  assert.equal(tileClickAction("stopped", false), "ask");
  assert.equal(tileClickAction("finished", true), "show");
  assert.equal(tileClickAction("running", false), "show");
});

test("R2 a stop that came in the last step ends as finished, not stopped", () => {
  assert.equal(after({ type: "begin" }, { type: "stop" }, { type: "end" }).phase, "finished");
  assert.equal(
    after({ type: "begin" }, { type: "stop" }, { type: "end", stopped: true }).phase,
    "stopped",
  );
});

test("R3 the store: a Step by step run ends and a tile asks again, an old origin never carries over", async () => {
  const { runPanel } = await import("../src/run-panel.ts");
  const tile = "paths" as never;
  runPanel.begin(false);
  assert.equal(runPanel.get().tile, null);
  runPanel.dispatch({ type: "end" });
  assert.equal(runPanel.get().phase, "finished");
  assert.equal(tileClickAction(runPanel.get().phase, runPanel.get().tile !== null), "ask");
  // A tile asks, runs, finishes and is left open; a later Step by step run is no tile's.
  runPanel.ask(tile);
  assert.equal(runPanel.get().phase, "idle");
  runPanel.begin(true);
  assert.equal(runPanel.get().tile, tile);
  runPanel.dispatch({ type: "end" });
  assert.equal(tileClickAction(runPanel.get().phase, runPanel.get().tile !== null), "show");
  runPanel.begin(false);
  assert.equal(runPanel.get().tile, null);
  assert.equal(runPanel.get().phase, "running");
  runPanel.dispatch({ type: "end" });
  runPanel.dispatch({ type: "forget" });
});
