import assert from "node:assert/strict";
import { test } from "node:test";
import { glossaryTexts } from "../src/ui/glossary-texts.ts";

test("every word of the glossary is explained in both languages", () => {
  const words = Object.keys(glossaryTexts.en).sort();
  assert.deepEqual(words, ["duel", "passage", "patch", "spot", "winner"]);
  assert.deepEqual(Object.keys(glossaryTexts.de).sort(), words);
  for (const lang of ["en", "de"] as const) {
    for (const word of words) {
      const text = glossaryTexts[lang][word as keyof typeof glossaryTexts.en];
      assert.ok(text.length > 20, `${lang} ${word}`);
    }
  }
});
