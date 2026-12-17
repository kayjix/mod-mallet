// The page of the place file without a place: a short line, a button that
// opens the search, and a tip that adds what the visible words do not say.

import assert from "node:assert/strict";
import { test } from "node:test";
import { placeFileTexts } from "../src/place-file-texts.ts";

for (const language of ["en", "de"] as const) {
  test(`the prompt without a place is short and its tip adds the shortcut (${language})`, () => {
    const p = placeFileTexts[language];
    // One short sentence, and a button naming what it does.
    assert.ok(p.pickShort.length < 60);
    assert.equal((p.pickShort.match(/[.!?]/g) ?? []).length, 1);
    assert.ok(p.pickSearch.length > 0);
    // The tip does not say the visible line again; it says what the page is and gives the shortcut.
    assert.ok(!p.pick.includes(p.pickShort));
    assert.ok(/Ctrl\+K|Strg\+K/.test(p.pick));
  });
}
