import assert from "node:assert/strict";
import { test } from "node:test";
import { errorText, NO_RUNS, reduceRun, runAction, stateOf } from "../src/action-run.ts";

function sink() {
  const log: string[] = [];
  return {
    log,
    sink: {
      begin: () => log.push("begin"),
      fail: (reason: string) => log.push(`fail:${reason}`),
      end: () => log.push("end"),
    },
  };
}

test("a successful run returns the value and clears busy", async () => {
  const s = sink();
  const result = await runAction(s.sink, async () => 7);
  assert.deepEqual(result, { ok: true, value: 7 });
  assert.deepEqual(s.log, ["begin", "end"]);
});

test("a failing run reports the reason, never throws and clears busy", async () => {
  const s = sink();
  const result = await runAction(s.sink, async () => {
    throw new Error("disk full");
  });
  assert.deepEqual(result, { ok: false });
  assert.deepEqual(s.log, ["begin", "fail:disk full", "end"]);
});

test("a synchronous throw inside the work is a failure too", async () => {
  const s = sink();
  const result = await runAction(s.sink, () => {
    throw "plain";
  });
  assert.deepEqual(result, { ok: false });
  assert.deepEqual(s.log, ["begin", "fail:plain", "end"]);
});

test("errorText reads errors, strings, objects and the unreadable", () => {
  assert.equal(errorText(new Error("a")), "a");
  assert.equal(errorText("b"), "b");
  assert.equal(errorText({ message: "c" }), "c");
  assert.equal(errorText({}), "unknown error");
  assert.equal(errorText(""), "unknown error");
  assert.equal(errorText(42), "42");
});

test("busy lasts until the last of two overlapping runs has ended", () => {
  let count = NO_RUNS;
  count = reduceRun(count, { type: "begin" });
  count = reduceRun(count, { type: "begin" });
  count = reduceRun(count, { type: "end" });
  assert.equal(stateOf(count).busy, true);
  count = reduceRun(count, { type: "end" });
  assert.equal(stateOf(count).busy, false);
});

test("a failure is kept after its run ends and forgotten by the next run or by clear", () => {
  let count = reduceRun(NO_RUNS, { type: "begin" });
  count = reduceRun(count, { type: "fail", reason: "no" });
  count = reduceRun(count, { type: "end" });
  assert.deepEqual(stateOf(count), { busy: false, error: "no" });
  assert.equal(stateOf(reduceRun(count, { type: "begin" })).error, null);
  assert.equal(stateOf(reduceRun(count, { type: "clear" })).error, null);
});

test("an end without a begin never makes the count negative", () => {
  const count = reduceRun(NO_RUNS, { type: "end" });
  assert.equal(count.running, 0);
  assert.equal(stateOf(reduceRun(count, { type: "begin" })).busy, true);
});
