import assert from "node:assert/strict";
import { test } from "node:test";
import { stepLabel } from "../src/step-label.ts";

test("a step is said in centimetres below a metre and in metres from there, German with a comma", () => {
  assert.equal(stepLabel(7), "10 cm");
  assert.equal(stepLabel(35), "50 cm");
  assert.equal(stepLabel(70), "1 m");
  assert.equal(stepLabel(350), "5 m");
  // About 1.5 m: a decimal place, whose sign the language decides.
  assert.equal(stepLabel(105, "en"), "1.5 m");
  assert.equal(stepLabel(105, "de"), "1,5 m");
  assert.equal(stepLabel(70, "de"), "1 m");
});
