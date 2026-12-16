// The texts of the wizard, the overview's home and "Next up" come in every
// language with the same shape, and no page of the window is called tasks.

import assert from "node:assert/strict";
import { test } from "node:test";
import { nextUpTexts } from "../src/next-up-texts.ts";
import { overviewHomeTexts } from "../src/overview-home-texts.ts";
import { VIEWS } from "../src/views.ts";
import { wizardTexts } from "../src/wizard-texts.ts";

/** The shape of a text object: its keys, and for a function its arity. */
function shape(value: unknown): unknown {
  if (typeof value === "function") {
    return value.length;
  }
  if (typeof value === "object" && value !== null) {
    return Object.fromEntries(Object.entries(value).map(([key, each]) => [key, shape(each)]));
  }
  return typeof value;
}

test("the wizard's texts have the same shape in English and German", () => {
  assert.deepEqual(shape(wizardTexts.de), shape(wizardTexts.en));
});

test("the overview's home texts have the same shape in English and German", () => {
  assert.deepEqual(shape(overviewHomeTexts.de), shape(overviewHomeTexts.en));
});

test("next up's texts have the same shape in English and German", () => {
  assert.deepEqual(shape(nextUpTexts.de), shape(nextUpTexts.en));
});

test("the wizard's progress lines say how far they are", () => {
  for (const lang of ["en", "de"] as const) {
    const texts = wizardTexts[lang];
    assert.match(texts.takeProgress(3, 12), /3/);
    assert.match(texts.takeProgress(3, 12), /12/);
    assert.match(texts.runProgress(4, 11), /4/);
    assert.match(texts.rulesProgress(1, 2), /2/);
  }
});

test("the tasks page is dissolved: it is no page of the window any more", () => {
  assert.ok(!(VIEWS as readonly string[]).includes("tasks"));
  assert.ok(VIEWS.includes("overview"));
});
