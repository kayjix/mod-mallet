// Tests how the module lines up what a run found: four groups, the ones
// "Accept all good ones" takes, and how far a run is.

import assert from "node:assert/strict";
import { test } from "node:test";
import { freshMemory, withSilence } from "../src/mal-paths.ts";
import { withWorldChoice } from "../src/world-choice.ts";
import {
  firstGroup,
  fractionOf,
  goodOnes,
  groupPlaces,
  isRunning,
  needsQuestion,
  secondsAsWords,
} from "../src/world-groups.ts";
import { field, inn, place, stables } from "./support/world-fixtures.ts";

const places = [
  place(stables, "tamriel|42,-23", "repairable"),
  place(field, "tamriel|8,-3", "repairable"),
  place(inn, "cell:oldtowninn", "intentional"),
];

test("places are grouped, each group in the order the run gave", () => {
  const groups = groupPlaces([...places, place(field, "x", "unrepairable")]);
  assert.equal(groups.repairable.length, 2);
  assert.equal(groups.intentional.length, 1);
  assert.equal(groups["not-judged"].length, 0);
  assert.equal(groups.unrepairable.length, 1);
  assert.equal(firstGroup(groups), "repairable");
  assert.equal(
    firstGroup(groupPlaces([places[2] ?? places[0]].filter((each) => each !== undefined))),
    "intentional",
  );
});

test("accept all good ones takes the repairable places not yet kept", () => {
  assert.equal(goodOnes(places, {}, freshMemory()).length, 2);
  const kept = withWorldChoice({}, stables, {
    location: stables,
    fingerprint: "f1",
    steps: [{ type: "dissolve" }],
  });
  assert.deepEqual(
    goodOnes(places, kept, freshMemory()).map((each) => each.key),
    ["tamriel|8,-3"],
  );
});

test("accept all good ones leaves the places Mal was told to stay away from", () => {
  const memory = withSilence(freshMemory(), "tamriel|8,-3", "f1");
  assert.deepEqual(
    goodOnes(places, {}, memory).map((each) => each.key),
    ["tamriel|42,-23"],
  );
});

test("a place without a fingerprint is looked at first, not accepted at once", () => {
  assert.deepEqual(goodOnes([place(stables, "k", "repairable", "")], {}, freshMemory()), []);
});

test("progress is a fraction of what was looked at and running covers the phases", () => {
  const progress = { phase: "looking", paused: false, done: 30, total: 120, found: 0 } as const;
  assert.equal(fractionOf(progress), 0.25);
  assert.equal(fractionOf({ ...progress, total: 0 }), 0);
  assert.equal(isRunning(progress), true);
  assert.equal(isRunning({ ...progress, phase: "finished" }), false);
  assert.equal(isRunning({ ...progress, phase: "idle" }), false);
});

test("the time is said in rounded seconds, then in minutes rounded up", () => {
  const words = { seconds: (n: number) => `${n} s`, minutes: (n: number) => `${n} min` };
  assert.equal(secondsAsWords(12, words), "10 s");
  assert.equal(secondsAsWords(1, words), "5 s");
  assert.equal(secondsAsWords(100, words), "2 min");
  assert.equal(secondsAsWords(121, words), "3 min");
});

test("the whole world and a very long run ask first", () => {
  assert.equal(needsQuestion(null, true), true);
  assert.equal(needsQuestion({ cells: 1, threads: 2, seconds: 2000, known: true }, false), true);
  assert.equal(needsQuestion({ cells: 1, threads: 2, seconds: 20, known: true }, false), false);
});
