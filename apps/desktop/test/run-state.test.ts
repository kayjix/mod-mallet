import assert from "node:assert/strict";
import { test } from "node:test";
import { createRunStore } from "../src/run-state.ts";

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
