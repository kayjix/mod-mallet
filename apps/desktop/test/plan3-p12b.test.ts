// Tests of what a view could not read or make: the collecting of gaps and the
// words of the quiet chips; made-up names only.

import assert from "node:assert/strict";
import { test } from "node:test";
import { bookAfterInstall } from "../src/automatic-steps.ts";
import type { PatchBook, PatchWritten } from "../src/generated/patch-book.ts";
import { incompleteTexts } from "../src/incomplete-texts.ts";
import { gapCount, NO_GAPS, withGap } from "../src/view-gaps.ts";

test("gaps are collected once and a gap that adds nothing keeps the same object", () => {
  let gaps = withGap(NO_GAPS, { kind: "unreadable", names: ["a.esp", "b.esp"] });
  assert.equal(gapCount(gaps), 2);
  assert.equal(withGap(gaps, { kind: "unreadable", names: ["a.esp"] }), gaps);
  assert.equal(withGap(gaps, { kind: "unreadable", names: undefined }), gaps);
  gaps = withGap(gaps, { kind: "failed", layer: "land" });
  assert.equal(withGap(gaps, { kind: "failed", layer: "land" }), gaps);
  assert.equal(gapCount(gaps), 3);
});

test("the chip texts exist in both languages and count", () => {
  for (const lang of ["en", "de"] as const) {
    const say = incompleteTexts[lang];
    assert.match(say.unreadable(3), /3/);
    assert.match(say.buildsFailed(2), /2/);
    assert.match(say.movesNotFound(1), /1/);
    assert.match(say.standingLeftOut(5), /5/);
    assert.match(say.viewFailed(2), /2/);
    assert.ok(say.unreadableInfo(["a.esp"]).includes("a.esp"));
    assert.ok(say.viewFailedInfo([say.layers.land]).includes(say.layers.land));
  }
});

test("a long list of unreadable names says how many more", () => {
  const names = Array.from({ length: 12 }, (_, at) => `p${at}.esp`);
  assert.match(incompleteTexts.en.unreadableInfo(names), /and 4 more/);
  assert.match(incompleteTexts.de.unreadableInfo(names), /und 4 weitere/);
});

test("a patch install the mod manager is deploying counts as taken", () => {
  const book = {
    active: "p",
    patches: [{ id: "p", name: "Patch", decisions: {}, unticked: [] }],
  } as unknown as PatchBook;
  const written = { at: 1, mods: [] } as unknown as PatchWritten;
  assert.notEqual(bookAfterInstall(book, "p", written, "deploying"), null);
  assert.equal(bookAfterInstall(book, "p", written, "by-hand"), null);
});
