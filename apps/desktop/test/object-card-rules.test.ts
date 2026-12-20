// The rules of the card for hiding (3d-interaction book): a changed object of
// the game is not left without a way to hide it.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { SpotPart } from "../src/generated/rendered-report";
import { hideKindOf } from "../src/object-card-rules.ts";

function part(over: Partial<SpotPart>): SpotPart {
  return {
    object: { plugin: "Skyrim.esm", localId: 0x1234 },
    plugin: "Made Up Mod.esp",
    name: "Planter",
    hideable: true,
    ...over,
  } as SpotPart;
}

test("a mod's own part goes with its side", () => {
  const own = part({ object: { plugin: "Made Up Mod.esp", localId: 0x800 } });
  assert.equal(hideKindOf(own), "with-side");
});

test("a changed object of the game is hidden on its own, not left without a button", () => {
  assert.equal(hideKindOf(part({})), "on-its-own");
});

test("a part the scan marks not hideable is hidden on its own after the ties, not withheld", () => {
  const large = part({ hideable: false, object: { plugin: "Made Up Mod.esp", localId: 0x800 } });
  assert.equal(hideKindOf(large), "on-its-own");
});
