// Tests of the greeting the overview opens with.

import assert from "node:assert/strict";
import { test } from "node:test";
import { greetingOf } from "../src/overview-greeting.ts";

const base = { scanned: true, verdict: "suffers", score: 60, waiting: 12, promises: true } as const;

test("before a scan the greeting invites to look", () => {
  assert.equal(greetingOf({ ...base, scanned: false }).kind, "scan");
});

test("a setup that is likely to crash is said so, whatever else", () => {
  assert.equal(greetingOf({ ...base, verdict: "crashes", waiting: 0, score: 99 }).kind, "crash");
});

test("nothing waiting and a high score is done", () => {
  assert.equal(greetingOf({ ...base, verdict: "good", score: 98, waiting: 0 }).kind, "done");
});

test("a few things left and nothing to gain by a click is almost there, with the count", () => {
  assert.deepEqual(
    greetingOf({ ...base, verdict: "good", score: 90, waiting: 3, promises: false }),
    {
      kind: "almost",
      left: 3,
    },
  );
});

test("otherwise the invitation to repair", () => {
  assert.equal(greetingOf(base).kind, "default");
  assert.equal(greetingOf({ ...base, waiting: 2, promises: true }).kind, "default");
});
