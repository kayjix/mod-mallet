// The words of the hide button of the magic wand's level, with made-up numbers.

import assert from "node:assert/strict";
import { test } from "node:test";
import { collisionsTexts } from "../src/collisions-texts.ts";

test("a level out of range still says what is hidden", () => {
  for (const lang of ["en", "de"] as const) {
    const say = collisionsTexts[lang].aroundHideHere;
    assert.equal(say(2, 99), say(2, 6));
    assert.equal(say(2, -3), say(2, 0));
    assert.equal(say(2, Number.NaN), say(2, 0));
    assert.doesNotMatch(say(2, 99), /it : |ausblenden : /i);
  }
});
