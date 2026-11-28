// Tests of the texts of the tools every 3D view shares. Run by
// `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { viewToolTexts } from "../src/view-tool-texts.ts";

test("the markings' tooltip names the key as it is bound now", () => {
  for (const texts of Object.values(viewToolTexts)) {
    assert.match(texts.markingsHint("B"), /\bB\b/);
    assert.doesNotMatch(texts.markingsHint("B"), /\bV\b/);
    // Without a key, it names none.
    assert.doesNotMatch(texts.markingsHint(""), /Key|Taste/);
  }
});
