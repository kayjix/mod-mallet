// A spot decided "keep both" whose parts were then hidden by hand reads as
// "custom" on screen (decisionAt undefined), but is still a decision: what
// decides things for the user (Take every suggestion, the open count) must
// leave it alone.

import assert from "node:assert/strict";
import { test } from "node:test";
import { choiceAt, chooseObject, chooseSpot, decisionAt, openSpots } from "../src/patch.ts";

const part = (plugin: string, localId: number, name: string) => ({
  object: { plugin, localId },
  plugin,
  name,
  hideable: true,
  suggested: false,
});
const spot = {
  key: "spot-a",
  parts: [part("A.esp", 1, "One"), part("A.esp", 2, "Two"), part("B.esp", 3, "Three")],
};
const pair = { id: "collision-a-b", mods: ["A.esp", "B.esp"], spots: [spot] };

test("a spot decided Both and then partly hand-hidden is custom, yet not open", () => {
  // biome-ignore lint/suspicious/noExplicitAny: made-up pair carries only what the code reads.
  const pairs = [pair] as any;
  const both = chooseSpot({}, "spot-a", null);
  const custom = chooseObject(both, spot.parts[0]?.object as never, true);
  assert.equal(choiceAt(custom, pair.id, "spot-a", spot.parts as never), null);
  assert.equal(decisionAt(custom, pair.id, "spot-a", spot.parts as never), undefined);
  assert.equal(openSpots(pairs, custom).keys.length, 0);
  assert.equal(openSpots(pairs, {}).keys.length, 1);
});
