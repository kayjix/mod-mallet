// Tests of the words of the collisions step (ADR 0080): both languages have
// the same shape, every sentence is made, and the plurals and the account of
// a batch of suggestions read right.

import assert from "node:assert/strict";
import { test } from "node:test";
import { collisionStepTexts, type TakeLeft } from "../src/collision-step-words.ts";

const none: TakeLeft = { none: 0, tied: 0, walked: 0, nothing: 0, doors: 0, unknown: 0, held: 0 };

/** Every string a text yields: itself, or what a function of made-up arguments returns. */
function samples(value: unknown): string[] {
  if (typeof value === "string") {
    return [value];
  }
  if (typeof value === "function") {
    const made = (value as (...args: unknown[]) => unknown)("Mod A", 3, 5, "Mod B", 2, "room");
    return typeof made === "string" ? [made] : [];
  }
  if (typeof value === "object" && value !== null) {
    return Object.values(value).flatMap(samples);
  }
  return [];
}

test("both languages have the same texts", () => {
  const keys = (language: "en" | "de") => Object.keys(collisionStepTexts[language]).sort();
  assert.deepEqual(keys("de"), keys("en"));
  for (const [key, text] of Object.entries(collisionStepTexts.en)) {
    assert.equal(
      typeof collisionStepTexts.de[key as keyof typeof collisionStepTexts.de],
      typeof text,
    );
  }
});

test("no text is empty or has an unfilled blank", () => {
  for (const language of ["en", "de"] as const) {
    // The name of the kind "other" is empty on purpose: the list says nothing there.
    const { kind, ...rest } = collisionStepTexts[language];
    const { other, ...named } = kind;
    assert.equal(other, "");
    for (const text of [...samples(rest), ...samples(named)]) {
      assert.ok(text.trim().length > 0, `${language}: an empty text`);
      assert.ok(!text.includes("undefined") && !text.includes("NaN"), text);
    }
  }
});

test("the account of a batch counts places and says what was left, in both languages", () => {
  const en = collisionStepTexts.en;
  assert.equal(en.takeDone(1, none), "1 place decided as suggested.");
  assert.equal(en.takeDone(3, none, true), "3 places decided as you chose.");
  assert.ok(en.takeDone(2, { ...none, none: 1, doors: 2 }).includes("Left for you: 1 without"));
  assert.ok(en.takeDone(2, { ...none, held: 1 }).includes("in 1 of them"));
  const de = collisionStepTexts.de;
  assert.equal(de.takeDone(1, none), "1 Bereich nach Vorschlag entschieden.");
  assert.ok(de.takeDone(4, { ...none, tied: 2 }).includes("Für dich bleiben: 2,"));
});

test("plurals follow the count", () => {
  assert.equal(collisionStepTexts.en.goingParts(1, "Mod A"), "the 1 Mod A part that goes");
  assert.equal(collisionStepTexts.en.goingParts(4, "Mod A"), "the 4 Mod A parts that go");
  assert.ok(collisionStepTexts.en.takeTiedTitle(1).includes("here"));
  assert.ok(collisionStepTexts.en.takeTiedTitle(3).includes("3 places"));
  assert.ok(collisionStepTexts.de.takeTiedTitle(3).includes("3 Bereichen"));
});
