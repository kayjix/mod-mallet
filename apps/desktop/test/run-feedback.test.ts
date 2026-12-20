import assert from "node:assert/strict";
import { test } from "node:test";
import {
  advance,
  ELAPSED_AFTER_MS,
  elapsedLabel,
  fractionOf,
  phaseLine,
  phaseOf,
  phaseOfPatch,
} from "../src/run-feedback.ts";
import { runFeedbackTexts } from "../src/run-feedback-texts.ts";

const en = runFeedbackTexts.en;
const de = runFeedbackTexts.de;

test("R1 a phase with a count says how far it is, one without says only what it does", () => {
  assert.equal(phaseLine(phaseOf("paths", 0, 23, 74), en), "Checking paths: 23 of 74");
  assert.equal(phaseLine(phaseOf("paths", 0, 23, 74), de), "Wege werden geprüft: 23 von 74");
  assert.equal(phaseLine(phaseOf("patch-moves", 0), en), "Writing the plugins");
  // A count never runs past its total.
  assert.equal(
    phaseLine(phaseOf("patch-read-back", 0, 50, 43), en),
    "Reading back the paths: 43 of 43",
  );
});

test("R1 the engine's phases of the patch have a line each, in both languages", () => {
  const phases = ["moves", "paths", "read-back", "archive", "asking", "installing"] as const;
  for (const phase of phases) {
    const key = phaseOfPatch({ phase, done: 0, of: 0 });
    assert.ok(en.label[key].length > 0);
    assert.ok(de.label[key].length > 0);
  }
  assert.equal(
    en.label[phaseOfPatch({ phase: "asking", done: 0, of: 0 })],
    "Asking Vortex to install",
  );
  assert.equal(
    en.label[phaseOfPatch({ phase: "installing", done: 0, of: 0 })],
    "Vortex installs the patch",
  );
});

test("R1 every phase is worded in both languages", () => {
  assert.deepEqual(Object.keys(en.label).sort(), Object.keys(de.label).sort());
  for (const label of [...Object.values(en.label), ...Object.values(de.label)]) {
    assert.notEqual(label, "");
  }
});

test("R1 a bar shows only where a count is known", () => {
  assert.equal(fractionOf({ done: 0, of: 0 }), null);
  assert.equal(fractionOf({ done: 3, of: 12 }), 0.25);
  assert.equal(fractionOf({ done: 20, of: 12 }), 1);
});

test("R1 the elapsed time shows only after ten seconds", () => {
  assert.equal(ELAPSED_AFTER_MS, 10_000);
  assert.equal(elapsedLabel(1_000, 10_999, en), null);
  assert.equal(elapsedLabel(1_000, 11_000, en), "10 s");
  assert.equal(elapsedLabel(0, 65_000, en), "1 min 05 s");
  assert.equal(elapsedLabel(0, 3_725_000, de), "62 Min. 05 s");
});

test("R1 a count moves on inside its phase, a new phase begins its own clock", () => {
  const first = phaseOf("paths", 1_000, 1, 10);
  const next = advance(first, "paths", 5_000, 4, 10);
  assert.equal(next.since, 1_000);
  assert.equal(next.done, 4);
  const other = advance(next, "patch-moves", 9_000);
  assert.equal(other.since, 9_000);
  assert.equal(other.of, 0);
  assert.equal(advance(null, "ready", 7_000).since, 7_000);
});
