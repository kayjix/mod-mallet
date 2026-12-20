import assert from "node:assert/strict";
import { test } from "node:test";
import { settlePick, sideActions } from "../src/duel-actions.ts";

const duel = {
  resolutions: [
    { side: 0, action: { type: "file-overrides", files: ["a.nif", "b.nif"] } },
    { side: 0, action: { type: "other" } },
    { side: 1, action: { type: "file-overrides", files: ["c.nif"] } },
  ],
} as never;

test("files a choice decided are kept out and counted", () => {
  const found = sideActions(duel, 0, new Set(["a.nif"]));
  assert.equal(found.kept, 1);
  assert.equal(found.unknown, 0);
  assert.equal(found.actions.length, 2);
});

test("where the choices could not be read no file override is sent and each is counted", () => {
  const found = sideActions(duel, 0, null);
  assert.equal(found.unknown, 1);
  assert.equal(found.kept, 0);
  // The action that is no file override still goes.
  assert.equal(found.actions.length, 1);
  assert.equal(sideActions(duel, 1, null).actions.length, 0);
});

test("a pick that failed is not recorded as decided and can be made again", async () => {
  const log: string[] = [];
  const record = {
    setChoices: () => log.push("choices"),
    decide: () => log.push("decide"),
    onDecided: () => log.push("told"),
  };
  const choices = {};
  const failed = await settlePick(async () => ({ hidden: 2, choices, failed: 1 }), record);
  assert.equal(failed.failed, 1);
  assert.deepEqual(log, ["choices", "told"]);
  log.length = 0;
  await settlePick(async () => ({ hidden: 0, choices, failed: 0 }), record);
  assert.deepEqual(log, ["told", "decide"]);
  log.length = 0;
  await assert.rejects(
    settlePick(async () => {
      throw new Error("down");
    }, record),
  );
  assert.deepEqual(log, [], "a rejected pick records nothing");
});
