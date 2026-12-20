import assert from "node:assert/strict";
import { test } from "node:test";
import { createRunStore, mayStartRun } from "../src/run-state.ts";

test("the run state is kept and announced to every reader", () => {
  const store = createRunStore<{ n: number }>();
  let heard = 0;
  const off = store.subscribe(() => {
    heard += 1;
  });
  store.setRunning(true);
  store.setProgress({ n: 1 });
  assert.equal(heard, 2);
  assert.deepEqual(store.get(), { progress: { n: 1 }, running: true, undone: null });
  off();
  store.setUndone("x");
  assert.equal(heard, 2);
  assert.equal(store.get().undone, "x");
});

test("a click does not start a run while one goes on", () => {
  const store = createRunStore<{ n: number }>();
  assert.equal(mayStartRun(store.get()), true);
  store.setRunning(true);
  assert.equal(mayStartRun(store.get()), false);
  store.setRunning(false);
  assert.equal(mayStartRun(store.get()), true);
});
