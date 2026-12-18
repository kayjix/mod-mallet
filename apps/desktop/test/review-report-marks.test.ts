import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { reportMark, spotPlaceKey } from "../src/review-report-marks.ts";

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
