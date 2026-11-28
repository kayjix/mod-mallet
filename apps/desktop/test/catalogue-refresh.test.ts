// Tests of reading a thing's versions again after a choice: Vortex deploys
// after it answers, so the first reading may still show the old state.

import assert from "node:assert/strict";
import { test } from "node:test";
import { refreshAfterChoice } from "../src/catalogue-refresh.ts";

const noWait = () => Promise.resolve();

test("the versions are read again until the choice shows", async () => {
  // The game shows the chosen version from the third reading on.
  const readings = ["old", "old", "new", "new"];
  let read = 0;
  const shown: string[] = [];
  await refreshAfterChoice(
    async () => readings[read++] ?? "new",
    (found) => shown.push(found),
    (found) => found === "new",
    () => true,
    noWait,
    [0, 1, 2, 3, 4],
  );
  assert.deepEqual(shown, ["old", "old", "new"]);
});

test("it gives up after the last wait, skips failed readings and stops when nobody looks", async () => {
  const shown: string[] = [];
  let calls = 0;
  await refreshAfterChoice(
    async () => {
      calls += 1;
      if (calls === 1) {
        throw new Error("busy");
      }
      return "old";
    },
    (found) => shown.push(found),
    () => false,
    () => true,
    noWait,
    [0, 1, 2],
  );
  assert.deepEqual(shown, ["old", "old"]);

  let live = true;
  const later: string[] = [];
  await refreshAfterChoice(
    async () => {
      live = false;
      return "old";
    },
    (found) => later.push(found),
    () => false,
    () => live,
    noWait,
    [0, 1],
  );
  assert.deepEqual(later, []);
});
