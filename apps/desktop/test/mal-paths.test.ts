// Tests what Mal remembers per game: on or off, "Not here any more" for
// good, rungs turned down only for the place as it reads, and the quiet
// line when a silent place changed.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  acceptanceStale,
  changedSince,
  counts,
  freshMemory,
  isAccepted,
  isSilent,
  mayLook,
  mayPropose,
  parseMemory,
  rejectedOf,
  withAcceptance,
  withEnabled,
  withoutRejections,
  withoutSilence,
  withRejected,
  withSilence,
} from "../src/mal-paths.ts";

test("Mal begins on and remembers nothing", () => {
  const memory = freshMemory();
  assert.equal(memory.enabled, true);
  assert.equal(mayPropose(memory, "tamriel|42,-23"), true);
  assert.deepEqual(counts(memory), { silent: 0, rejected: 0 });
});

test("switched off, Mal proposes nowhere", () => {
  assert.equal(mayPropose(withEnabled(freshMemory(), false), "tamriel|42,-23"), false);
});

test("not here any more: Mal stays silent there, and only there", () => {
  const memory = withSilence(freshMemory(), "tamriel|42,-23", "f1");
  assert.equal(isSilent(memory, "tamriel|42,-23"), true);
  assert.equal(mayPropose(memory, "tamriel|42,-23"), false);
  assert.equal(mayPropose(memory, "tamriel|8,-3"), true);
});

test("a silent place that changed says so quietly, and Mal stays silent", () => {
  const memory = withSilence(freshMemory(), "k", "f1");
  assert.equal(changedSince(memory, "k", "f1"), false);
  assert.equal(changedSince(memory, "k", "f2"), true);
  assert.equal(mayPropose(memory, "k"), false);
  assert.equal(changedSince(freshMemory(), "k", "f2"), false);
});

test("the silence can be taken back and the place starts clean", () => {
  const memory = withoutSilence(withSilence(freshMemory(), "k", "f1"), "k");
  assert.equal(isSilent(memory, "k"), false);
  assert.equal(mayPropose(memory, "k"), true);
});

test("a rung turned down is remembered once and only for the place as it reads", () => {
  let memory = withRejected(freshMemory(), "k", "f1", "dissolve");
  memory = withRejected(memory, "k", "f1", "dissolve");
  assert.deepEqual(rejectedOf(memory, "k", "f1"), ["dissolve"]);
  // The place changed: nothing turned down before counts.
  assert.deepEqual(rejectedOf(memory, "k", "f2"), []);
  memory = withRejected(memory, "k", "f2", "graft:a:b");
  assert.deepEqual(rejectedOf(memory, "k", "f2"), ["graft:a:b"]);
  assert.deepEqual(rejectedOf(memory, "other", "f1"), []);
});

test("accepting a place keeps Mal from proposing there again", () => {
  const memory = withAcceptance(freshMemory(), "k", "f1");
  assert.equal(isAccepted(memory, "k"), true);
  assert.equal(mayPropose(memory, "k"), false);
  assert.equal(changedSince(memory, "k", "f9"), true);
});

test("forgetting what was turned down leaves the silences", () => {
  let memory = withSilence(freshMemory(), "a", "f1");
  memory = withRejected(memory, "a", "f1", "dissolve");
  memory = withRejected(memory, "b", "f1", "dissolve");
  assert.deepEqual(counts(memory), { silent: 1, rejected: 2 });
  const forgotten = withoutRejections(memory);
  assert.deepEqual(counts(forgotten), { silent: 1, rejected: 0 });
  assert.equal(isSilent(forgotten, "a"), true);
});

test("damaged kept text is Mal before anything was said", () => {
  assert.deepEqual(parseMemory("{nope"), freshMemory());
  assert.deepEqual(parseMemory(null), freshMemory());
  const kept = parseMemory(
    JSON.stringify({
      enabled: false,
      places: { k: { state: "silent", fingerprint: "f", rejected: ["a", 3] } },
    }),
  );
  assert.equal(kept.enabled, false);
  assert.deepEqual(kept.places.k?.rejected, ["a"]);
});

test("an acceptance stands while the patch keeps the choice for the same place", () => {
  const memory = withAcceptance(freshMemory(), "tamriel|1,2", "f1");
  assert.equal(acceptanceStale(memory, "tamriel|1,2", "f1", "f1"), false);
  assert.equal(acceptanceStale(memory, "tamriel|1,2", "f1", null), false);
});

test("an acceptance is stale when the choice was taken back or the place changed", () => {
  const memory = withAcceptance(freshMemory(), "tamriel|1,2", "f1");
  assert.equal(acceptanceStale(memory, "tamriel|1,2", null, "f1"), true);
  assert.equal(acceptanceStale(memory, "tamriel|1,2", "f1", "f2"), true);
  assert.equal(acceptanceStale(freshMemory(), "tamriel|1,2", null, null), false);
});

test("Mal may look at a place unless it is off or told to stay away", () => {
  const silent = withSilence(freshMemory(), "a", "f");
  assert.equal(mayLook(freshMemory(), "a"), true);
  assert.equal(mayLook(silent, "a"), false);
  assert.equal(mayLook(withEnabled(freshMemory(), false), "a"), false);
  assert.equal(mayLook(withAcceptance(freshMemory(), "a", "f"), "a"), true);
});
