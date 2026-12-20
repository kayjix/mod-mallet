// The sentence after the ranking decided the open pairs, with made-up numbers.

import assert from "node:assert/strict";
import { test } from "node:test";
import { texts } from "../src/i18n.ts";

test("the German sentence says 1 object in the singular", () => {
  assert.match(texts.de.rankingDone(2, 1, 0), /1 Objekt kommt in den Patch\./);
  assert.match(texts.de.rankingDone(2, 3, 0), /3 Objekte kommen in den Patch\./);
  assert.doesNotMatch(texts.de.rankingDone(2, 0, 0), /Patch/);
});

test("the English sentence says 1 object in the singular", () => {
  assert.match(texts.en.rankingDone(2, 1, 0), /1 object goes into the patch\./);
  assert.match(texts.en.rankingDone(2, 3, 0), /3 objects go into the patch\./);
});
