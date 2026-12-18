// Tests what Mal remembers per game: on or off, "Not here any more" for
// good, rungs turned down only for the place as it reads, and the quiet
// line when a silent place changed.

import assert from "node:assert/strict";
import { test } from "node:test";
import { nextRung, rungsOf } from "../src/mal-ladder.ts";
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
import { check, stables } from "./support/world-fixtures.ts";

const graft = (loser: string) => ({
  type: "graft" as const,
  navmesh: "Skyrim.esm:0A1B3",
  loser,
});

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

// What is kept for the next start: the text of the browser's storage as
// every version of the window wrote it.
const restart = (memory: ReturnType<typeof freshMemory>) => parseMemory(JSON.stringify(memory));

test("another way is remembered per place, also after a restart", () => {
  const rungs = rungsOf(check(stables, [{ type: "dissolve" }, graft("A.esp"), graft("B.esp")]));
  let memory = freshMemory();
  // The first proposal starts at the gentlest rung.
  assert.equal(nextRung(rungs, rejectedOf(memory, "k", "f1"))?.id, "dissolve");
  memory = withRejected(memory, "k", "f1", "dissolve");
  const after = restart(memory);
  assert.deepEqual(after, memory);
  // The next proposal at that place starts from the next rung, not from the first.
  assert.equal(nextRung(rungs, rejectedOf(after, "k", "f1"))?.id, rungs[1]?.id);
  // Another place is untouched.
  assert.equal(nextRung(rungs, rejectedOf(after, "other", "f1"))?.id, "dissolve");
  // Turned down once more after the restart: it goes on from there.
  const again = withRejected(after, "k", "f1", rungs[1]?.id ?? "");
  assert.equal(nextRung(rungs, rejectedOf(restart(again), "k", "f1"))?.id, rungs[2]?.id);
});

test("what was turned down does not count once the place reads otherwise", () => {
  const rungs = rungsOf(check(stables, [{ type: "dissolve" }, graft("A.esp")]));
  const memory = restart(withRejected(freshMemory(), "k", "f1", "dissolve"));
  assert.equal(nextRung(rungs, rejectedOf(memory, "k", "f2"))?.id, "dissolve");
});

test("not asking again is kept, and the quiet line comes only once the place changed", () => {
  const memory = restart(withSilence(freshMemory(), "k", "f1"));
  assert.equal(isSilent(memory, "k"), true);
  assert.equal(changedSince(memory, "k", "f1"), false);
  assert.equal(changedSince(memory, "k", "f2"), true);
  // Whatever the place reads like now, Mal makes no proposal by itself.
  assert.equal(mayPropose(memory, "k"), false);
  // Taking it back is the only way to be asked again.
  assert.equal(mayPropose(withoutSilence(memory, "k"), "k"), true);
  assert.equal(changedSince(withoutSilence(memory, "k"), "k", "f2"), false);
});

test("a silence set without a fingerprint never claims a change", () => {
  const memory = parseMemory(JSON.stringify({ places: { k: { state: "silent" } } }));
  assert.equal(isSilent(memory, "k"), true);
  assert.equal(changedSince(memory, "k", "f9"), false);
});

test("kept text of older versions of the window still reads", () => {
  // Without the switch, with fields missing, with fields of a later version.
  const old = parseMemory(
    JSON.stringify({
      places: {
        a: { state: "silent", fingerprint: "f" },
        b: { rejected: ["dissolve"] },
        c: { state: "forgotten", fingerprint: 7, rejected: "no", extra: true },
        d: 5,
        e: null,
      },
      later: { anything: 1 },
    }),
  );
  assert.equal(old.enabled, true);
  assert.deepEqual(old.places.a, { state: "silent", fingerprint: "f", rejected: [] });
  assert.deepEqual(old.places.b, { state: null, fingerprint: "", rejected: ["dissolve"] });
  assert.deepEqual(old.places.c, { state: null, fingerprint: "", rejected: [] });
  assert.equal(old.places.d, undefined);
  assert.equal(old.places.e, undefined);
});

test("kept text that is no memory at all is Mal before anything was said", () => {
  for (const text of [
    "",
    "null",
    "[]",
    "3",
    '"x"',
    "true",
    "{",
    '{"places":5}',
    '{"places":null}',
  ]) {
    assert.deepEqual(parseMemory(text), freshMemory(), text);
  }
});
