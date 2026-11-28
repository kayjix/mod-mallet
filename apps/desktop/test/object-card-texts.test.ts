// The short lines of an object's card (ADR 0105): each says something in
// both languages, and the distance only where there is one.

import assert from "node:assert/strict";
import { test } from "node:test";
import { actionPlaceTexts } from "../src/action-places-texts.ts";

for (const lang of ["en", "de"] as const) {
  const short = actionPlaceTexts[lang].reachShort;

  test(`${lang}: every state of reach has a short line`, () => {
    for (const line of [
      short.reached,
      short.reachedMoved,
      short.cutOff,
      short.cutOffMoved,
      short.unknown,
      short.checking,
    ]) {
      assert.ok(line.length > 0);
      // A line is a phrase, not a paragraph.
      assert.ok(line.length <= 40, line);
    }
  });

  test(`${lang}: the short line of a path out of reach names the distance when it is known`, () => {
    assert.ok(short.off(12, false).includes("12"));
    assert.ok(short.off(12, true).includes("12"));
    assert.ok(!/\d/.test(short.off(null, false)));
    assert.notEqual(short.off(null, false), short.off(null, true));
    assert.ok(short.off(120, true).length <= 50);
  });
}
