// The sample's patch carries results of the check list for the game, so that
// every mark can be seen in the sample data.

import assert from "node:assert/strict";
import { test } from "node:test";
import { activePatch } from "../src/book.ts";
import { sampleBookOf } from "../src/dev/sample-book.ts";

test("the sample's patch has places found fine and places not fine", () => {
  const book = sampleBookOf();
  const patch = activePatch(book);
  assert.ok(patch !== undefined);
  const checks = Object.values(patch.checks ?? {});
  assert.ok(checks.some((check) => check.fine));
  assert.ok(checks.some((check) => !check.fine && (check.note ?? "") !== ""));
});

test("every result of the sample's patch has the changes it was made for", () => {
  const patch = activePatch(sampleBookOf());
  for (const [key, check] of Object.entries(patch?.checks ?? {})) {
    assert.ok((check.changes ?? "") !== "", key);
    assert.ok(key.startsWith("cell:") || key.includes("|"), key);
  }
});
