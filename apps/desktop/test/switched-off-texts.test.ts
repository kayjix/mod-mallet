import assert from "node:assert/strict";
import { test } from "node:test";
import { switchedOffTexts } from "../src/switched-off-texts.ts";

test("what to do with files left over is worded for one file and for several, in both languages", () => {
  const en = switchedOffTexts.en.moveOut;
  const de = switchedOffTexts.de.moveOut;
  assert.match(en(1), /move it out/);
  assert.match(en(3), /move them out/);
  assert.match(de(1), /verschiebt oder löscht die Datei nicht/);
  assert.match(de(3), /verschiebt oder löscht die Dateien nicht/);
  assert.doesNotMatch(de(3), /die Datei nicht/);
});
