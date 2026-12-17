// Tests of the test places of the check list and of what was not fine
// (package 23), with a made-up patch.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  type CheckRow,
  stateOfRow,
  withCheck,
  withoutCheck,
  withTakenBack,
} from "../src/game-check.ts";
import {
  isTestKey,
  latestMark,
  notFineDecisions,
  notFinePlaces,
  TEST_PLACES,
  testKey,
  testOfKey,
  testRow,
  testRows,
  testsAt,
} from "../src/game-check-tests.ts";
import { testPlaceTexts } from "../src/game-check-tests-texts.ts";
import type { BookPatch } from "../src/generated/patch-book";

const patch = (checks?: BookPatch["checks"]): BookPatch => ({
  id: "p",
  name: "Roads",
  decisions: {},
  checks,
});

const patchRow = (key: string, decisions: string[]): CheckRow => ({
  key,
  place: { type: "exterior", world: "Tamriel", x: 1, y: 2 },
  label: "Tamriel 1, 2",
  command: "cow Tamriel 1 2",
  changes: [{ kind: "hidden", count: 1 }],
  decisions,
  signature: "hidden:1",
});

test("the test places have a console command each and a fixed order", () => {
  assert.deepEqual(
    testRows().map((row) => [row.key, row.command]),
    [
      ["test:solitude-harbour", "cow Tamriel -16 22"],
      ["test:rift-retreat", "cow Tamriel 19 -18"],
      ["test:windhelm-palace", "coc WindhelmPalaceOfTheKings"],
      ["test:raven-rock", "cow DLC2SolstheimWorld 5 8"],
      ["test:honningbrew", "coc HonningbrewMeadery"],
    ],
  );
  assert.deepEqual(
    testRows("harbour").map((row) => row.key),
    ["test:solitude-harbour", "test:rift-retreat", "test:windhelm-palace"],
  );
});

test("every test place has a name and a thing to look for in every language", () => {
  for (const lang of ["en", "de"] as const) {
    for (const each of TEST_PLACES) {
      assert.ok(testPlaceTexts[lang].name[each.id], `${lang} name ${each.id}`);
      assert.ok(testPlaceTexts[lang].look[each.id], `${lang} look ${each.id}`);
    }
  }
});

test("test keys are told from the patch's own place keys", () => {
  assert.equal(isTestKey(testKey("rift-retreat")), true);
  assert.equal(isTestKey("Tamriel|19,-18"), false);
  assert.equal(testOfKey("test:rift-retreat")?.id, "rift-retreat");
  assert.equal(testOfKey("Tamriel|19,-18"), undefined);
  assert.deepEqual(
    testsAt("Tamriel|19,-18").map((each) => each.id),
    ["rift-retreat"],
  );
});

test("a result of a test place is kept like any place's and never goes stale", () => {
  const row = testRow(TEST_PLACES[0] ?? (undefined as never));
  const marked = withCheck(patch(), row, false, " the boat floats ", 5);
  const state = stateOfRow(row, marked);
  assert.equal(state.status, "notFine");
  assert.equal(state.status === "notFine" ? state.check.note : "", "the boat floats");
  assert.equal(stateOfRow(row, withoutCheck(marked, row.key)).status, "open");
});

test("not fine places are those whose result says so, latest first, with the note", () => {
  const rift = testRow(TEST_PLACES[1] ?? (undefined as never));
  const mine = patchRow("Tamriel|1,2", ["f1"]);
  const other = patchRow("Tamriel|3,4", ["f2"]);
  const withResults = patch({
    [rift.key]: { fine: false, at: 20, changes: "test", note: "stuck at the wall" },
    [mine.key]: { fine: false, at: 10, changes: mine.signature },
    [other.key]: { fine: true, at: 30, changes: other.signature },
  });
  const found = notFinePlaces([mine, other, rift], withResults);
  assert.deepEqual(
    found.map((each) => [each.key, each.at, each.note, each.test]),
    [
      ["test:rift-retreat", 20, "stuck at the wall", "rift-retreat"],
      ["Tamriel|1,2", 10, undefined, undefined],
    ],
  );
});

test("a test place at a place the patch changed carries that place's decisions", () => {
  const mine: CheckRow = {
    ...patchRow("Tamriel|-16,22", ["f9"]),
    place: { type: "exterior", world: "Tamriel", x: -16, y: 22 },
  };
  const harbour = testRow(TEST_PLACES[0] ?? (undefined as never));
  const bad = patch({ [harbour.key]: { fine: false, at: 5, changes: "test", note: "flickers" } });
  const found = notFinePlaces([mine, harbour], bad);
  assert.deepEqual(found[0]?.decisions, ["f9"]);
  assert.deepEqual([...notFineDecisions(found).keys()], ["f9"]);
  assert.deepEqual(notFinePlaces([harbour], bad)[0]?.decisions, []);
});

test("a result from before the patch changed there does not count as not fine", () => {
  const mine = patchRow("Tamriel|1,2", ["f1"]);
  const old = patch({ [mine.key]: { fine: false, at: 10, changes: "hidden:3" } });
  assert.deepEqual(notFinePlaces([mine], old), []);
});

test("marking fine again, looking anew or taking the changes back ends it", () => {
  const mine = patchRow("Tamriel|1,2", ["f1"]);
  const bad = withCheck(patch(), mine, false, "", 1);
  assert.equal(notFinePlaces([mine], bad).length, 1);
  assert.equal(notFinePlaces([mine], withCheck(bad, mine, true, "", 2)).length, 0);
  assert.equal(notFinePlaces([mine], withoutCheck(bad, mine.key)).length, 0);
  assert.equal(notFinePlaces([mine], withTakenBack(bad, mine)).length, 0);
});

test("the decisions at not fine places carry the latest day and note", () => {
  const found = notFineDecisions([
    { key: "a", label: "A", at: 5, note: "old", decisions: ["f1", "f2"] },
    { key: "b", label: "B", at: 9, decisions: ["f1"] },
  ]);
  assert.deepEqual(found.get("f1"), { at: 9 });
  assert.deepEqual(found.get("f2"), { at: 5, note: "old" });
  assert.deepEqual(latestMark(found, ["f2", "f1", "zz"]), { at: 9 });
  assert.equal(latestMark(found, ["zz"]), null);
});
