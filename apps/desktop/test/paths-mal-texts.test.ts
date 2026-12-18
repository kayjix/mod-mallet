// Tests Mal's answers on the Paths page: the same ones in both languages,
// none of the old wording, and what was answered before still reads.

import assert from "node:assert/strict";
import { test } from "node:test";
import { parseMemory } from "../src/mal-paths.ts";
import { pathsMalTexts } from "../src/paths-mal-words.ts";

test("the answers read as decided, in English and German", () => {
  const en = pathsMalTexts.en;
  const de = pathsMalTexts.de;
  assert.deepEqual(
    [en.show, en.hide, en.accept, en.another, en.notHere],
    ["Show me", "Hide", "Do it", "Another way", "Don't ask here again"],
  );
  assert.deepEqual(
    [de.show, de.hide, de.accept, de.another, de.notHere],
    ["Zeig mal", "Ausblenden", "Mach das", "Anders lösen", "Hier nicht mehr fragen"],
  );
  for (const t of [en, de]) {
    assert.ok(t.acceptHint.length > 0 && t.anotherHint.length > 0 && t.notHereHint.length > 0);
  }
});

test("answers given under the old names still read", () => {
  const kept = parseMemory(
    JSON.stringify({
      enabled: true,
      places: {
        a: { state: "silent", fingerprint: "f", rejected: ["dissolve"] },
        b: { state: "accepted", fingerprint: "g", rejected: [] },
      },
    }),
  );
  assert.equal(kept.places.a?.state, "silent");
  assert.deepEqual(kept.places.a?.rejected, ["dissolve"]);
  assert.equal(kept.places.b?.state, "accepted");
});
