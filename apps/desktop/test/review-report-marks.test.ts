import assert from "node:assert/strict";
import { describe, test } from "node:test";
import {
  laterDay,
  laterMark,
  reportChecked,
  reportMark,
  spotPlaceKey,
} from "../src/review-report-marks.ts";

const at42 = spotPlaceKey({ type: "exterior", world: "Tamriel", x: 4, y: 2 });
const entry = (key: string, at: number, extra: object = {}) => ({
  key,
  label: key,
  at,
  decisions: [],
  ...extra,
});

describe("the not-fine mark of a report row", () => {
  test("names a place as the check list does", () => {
    assert.equal(at42, "Tamriel|4,2");
    assert.equal(spotPlaceKey({ type: "interior", cell: "Inn" }), "cell:Inn");
  });
  test("a place that was not fine gets the mark, whatever key its decision has", () => {
    const mark = reportMark([entry("Tamriel|4,2", 5, { note: "floats" })], [at42], true);
    assert.deepEqual(mark, { at: 5, note: "floats" });
  });
  test("another place gets none", () => {
    assert.equal(reportMark([entry("Tamriel|5,2", 5)], [at42], true), null);
  });
  test("a place the patch does not change gets none", () => {
    assert.equal(reportMark([entry("Tamriel|4,2", 5)], [at42], false), null);
  });
  test("the latest of several marks counts, for any spot of the place", () => {
    const marks = [entry("Tamriel|4,2", 5), entry("Tamriel|5,2", 9), entry("Tamriel|6,2", 7)];
    assert.deepEqual(reportMark(marks, [at42, "Tamriel|5,2"], true), { at: 9 });
  });
  test("a test place stands at the place it names", () => {
    const test = entry("test:solitude-harbour", 3, { test: "solitude-harbour" });
    assert.deepEqual(reportMark([test], ["Tamriel|-16,22"], true), { at: 3 });
    assert.equal(reportMark([test], [at42], true), null);
  });
});

describe("the fine tick of a place", () => {
  const days = new Map([
    ["Tamriel|4,2", 100],
    ["Tamriel|5,2", 300],
  ]);
  test("a place checked fine as a whole shows the tick whatever key its decision has", () => {
    assert.equal(reportChecked(days, [at42], true), 100);
  });
  test("another place, or a place the patch leaves alone, shows none", () => {
    assert.equal(reportChecked(days, ["Tamriel|9,9"], true), null);
    assert.equal(reportChecked(days, [at42], false), null);
    assert.equal(reportChecked(days, [], true), null);
  });
  test("the latest day of the spots' places counts", () => {
    assert.equal(reportChecked(days, [at42, "Tamriel|5,2"], true), 300);
  });
  test("the later of the key's day and the place's day wins", () => {
    assert.equal(laterDay(null, null), null);
    assert.equal(laterDay(100, null), 100);
    assert.equal(laterDay(null, 7), 7);
    assert.equal(laterDay(100, 7), 100);
  });
});

describe("the later of two not-fine marks", () => {
  test("the newer wins, a tie goes to the second, a missing one yields the other", () => {
    const old = { at: 1, id: "old" };
    const newer = { at: 2, id: "new" };
    assert.equal(laterMark(old, newer), newer);
    assert.equal(laterMark(newer, old), newer);
    assert.equal(laterMark(old, { at: 1, id: "tie" })?.id, "tie");
    assert.equal(laterMark(old, null), old);
    assert.equal(laterMark(null, old), old);
    assert.equal(laterMark(null, null), null);
  });
});
