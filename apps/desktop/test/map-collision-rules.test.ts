// The rules a passage and a spot keep (docs/src/features/map-collisions.md,
// "Rules a passage and a spot keep"), one test group per rule, with a made-up
// passage of three spots: a watchtower two mods build, where the town mod
// also put a rib on the tower that the game draws from afar.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { decidedOf } from "../src/decisions.ts";
import { keptVersion, passageFacts } from "../src/passage-choices.ts";
import {
  chooseObject,
  chooseSpotHiding,
  decisionAt,
  hiddenKeysOf,
  matchKey,
  type PatchChoices,
  resolvedAt,
  spotKey,
} from "../src/patch.ts";

const HOUSE = "House Mod.esp";
const TOWN = "Town Mod.esp";

const part = (plugin: string, localId: number, name: string, hideable = true) => ({
  object: { plugin, localId },
  plugin,
  name,
  hideable,
  suggested: false,
});

const wall = part(HOUSE, 1, "Wall");
const beam = part(HOUSE, 2, "Beam");
const post = part(HOUSE, 3, "Post");
const townWall = part(TOWN, 11, "Wall");
const rib = part(TOWN, 12, "Rib");
const cart = part(TOWN, 13, "Cart");
const bowl = part(TOWN, 14, "Bowl", false);

const spotAt = (parts: ReturnType<typeof part>[]) => ({
  finding: "collision-tower",
  parts,
  location: { type: "exterior", world: "Tamriel", x: 0, y: 0 },
  position: [0, 0, 0],
});
// The wall meets the town mod's wall, the beam its rib, the post its cart and bowl.
const wallSpot = spotAt([wall, townWall]);
const ribSpot = spotAt([beam, rib]);
const cartSpot = spotAt([post, cart, bowl]);
const all = [wallSpot, ribSpot, cartSpot];
// biome-ignore lint/suspicious/noExplicitAny: made-up spots carry only what the code reads.
const spots = new Map<string, any[]>([["collision-tower", all]]);
const keyOf = (spot: (typeof all)[number]) => spotKey(spot as never) as string;
const keys = all.map(keyOf);

const passage = {
  plugins: [HOUSE, TOWN] as [string, string],
  parts: [
    [wall, beam, post],
    [townWall, rib, cart, bowl],
  ],
  min: [-100, -100, 0],
  max: [100, 100, 300],
};
const cluster = {
  plugins: passage.plugins,
  spots: keys.map((key) => ({ key })),
  passage: { passage: passage as never },
};
const ties = new Map([
  [
    matchKey(rib.object),
    {
      object: rib.object,
      verdict: "careful" as const,
      reasons: [{ kind: "visible-when-distant" as const }],
    },
  ],
]);
const facts = passageFacts(passage as never, ties);

/** Keeping the house mod's version, as the window does it. */
const keepHouse = (choices: PatchChoices = {}) =>
  keptVersion({
    choices,
    spots,
    cluster,
    segments: null,
    area: null,
    side: 0,
    facts,
  });

const hidden = (choices: PatchChoices) => hiddenKeysOf(spots, choices);
const readAt = (choices: PatchChoices, spot: (typeof all)[number]) =>
  resolvedAt(choices, spot.finding, keyOf(spot), spot.parts as never);
const decidedAll = (choices: PatchChoices) =>
  decidedOf(
    all.map((spot) => ({ spot: spot as never, finding: spot.finding })),
    choices,
    passage as never,
  );

test("R1 keeping a side of a passage decides every spot of it, also those holding a part that stays", () => {
  const kept = keepHouse();
  for (const spot of all) {
    assert.equal(
      readAt(kept.choices, spot),
      TOWN,
      "every spot reads as decided against the town mod",
    );
  }
  // The rib the game draws from afar is no reason to leave its spot open.
  assert.equal(readAt(kept.choices, ribSpot), TOWN);
  assert.deepEqual(decidedAll(kept.choices), { type: "hidden", plugin: TOWN });
});

test("R1 the preview of a keep and the keep hide the same parts", () => {
  const kept = keepHouse();
  assert.deepEqual([...kept.hidden].sort(), [...hidden(kept.choices)].sort());
  for (const gone of [townWall, cart]) {
    assert.ok(kept.hidden.has(matchKey(gone.object)), gone.name);
  }
});

test("R2 an object hidden by any means counts for its spots at once", () => {
  // By hand, with the wand, with Hide anyway: all one object choice.
  const byHand = chooseObject({}, cart.object, true);
  assert.equal(
    decisionAt(byHand, "collision-tower", keyOf(cartSpot), cartSpot.parts as never),
    TOWN,
  );
  assert.equal(readAt(byHand, cartSpot), TOWN);
  // A plugin spelt in another case is the same plugin.
  const spelt = { ...wallSpot, parts: [wall, { ...townWall, plugin: "town mod.esp" }] };
  assert.equal(
    resolvedAt(chooseObject({}, townWall.object, true), spelt.finding, null, spelt.parts as never),
    "town mod.esp",
  );
  // Hiding one of two parts of a mod leaves the spot open.
  const two = { ...wallSpot, parts: [wall, townWall, part(TOWN, 15, "Extra")] };
  assert.equal(
    resolvedAt(chooseObject({}, townWall.object, true), two.finding, null, two.parts as never),
    undefined,
  );
});

test("R2 a spot where every part of one mod is hidden by a passage reads the same as one hidden by hand", () => {
  const kept = keepHouse();
  const byHand = chooseObject({}, townWall.object, true);
  assert.equal(readAt(kept.choices, wallSpot), readAt(byHand, wallSpot));
});

test("R3 what the game relies on stays, is not hidden by a spot's choice, and is listed", () => {
  const kept = keepHouse();
  assert.ok(!kept.hidden.has(matchKey(rib.object)), "the rib stays");
  assert.ok(!kept.hidden.has(matchKey(bowl.object)), "what the scan says may not go stays");
  assert.deepEqual(
    kept.stays.map((one) => [matchKey(one.object), one.fate]).sort(),
    [
      [matchKey(bowl.object), "locked"],
      [matchKey(rib.object), "careful"],
    ].sort(),
  );
  // A part left standing is no exception to the decision.
  assert.equal(decidedAll(kept.choices).type, "hidden");
});

test("R3 hiding it anyway, or hiding here, takes the part that stands in", () => {
  const kept = keepHouse();
  const anyway = chooseObject(kept.choices, rib.object, true);
  assert.ok(hidden(anyway).has(matchKey(rib.object)));
  const here = chooseSpotHiding(kept.choices, keyOf(ribSpot), ribSpot.parts as never, TOWN);
  assert.ok(hidden(here).has(matchKey(rib.object)));
});

test("R3 keeping the other side next lets go of what stood for the first", () => {
  const kept = keepHouse();
  const both = keptVersion({
    choices: kept.choices,
    spots,
    cluster,
    segments: null,
    area: null,
    side: null,
    facts,
  });
  assert.equal(hidden(both.choices).size, 0);
});

test("R4 hovering a choice changes no layout: the preview notes are an overlay, never in the flow", () => {
  const css = readFileSync(new URL("../src/collisions.css", import.meta.url), "utf8");
  const rule = /\.passage-preview\s*\{[^}]*\}/.exec(css)?.[0] ?? "";
  assert.match(rule, /position:\s*absolute/);
  assert.match(rule, /pointer-events:\s*none/);
  const view = readFileSync(new URL("../src/passage-view.tsx", import.meta.url), "utf8");
  // The notes of what a hovered choice would do are drawn in that overlay only.
  assert.match(view, /className="passage-preview"/);
  assert.doesNotMatch(
    view,
    /previewed !== null && previewed\.restored\.length > 0 && \(\s*<Notice/,
  );
});
