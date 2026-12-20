// The rules a passage and a spot keep (docs/src/features/map-collisions.md,
// "Rules a passage and a spot keep"), one test group per rule, with a made-up
// passage of three spots: a watchtower two mods build, where the town mod
// also put a rib on the tower that the game draws from afar.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { decidedOf, decisionsOf } from "../src/decisions.ts";
import type { MapSpot, RenderedFinding } from "../src/generated/rendered-report";
import { collisionSpots } from "../src/health.ts";
import { keptAsTheGame, keptVersion, passageFacts } from "../src/passage-choices.ts";
import {
  chooseObject,
  chooseSpotHiding,
  decisionAt,
  hiddenKeysOf,
  matchKey,
  type PatchChoices,
  spotKey,
  standingKeysOf,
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
  decisionAt(choices, spot.finding, keyOf(spot), spot.parts as never);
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

test("R5 the preview of a keep and the keep hide the same parts", () => {
  const kept = keepHouse();
  assert.deepEqual([...kept.hidden].sort(), [...hidden(kept.choices)].sort());
  for (const gone of [townWall, cart]) {
    assert.ok(kept.hidden.has(matchKey(gone.object)), gone.name);
  }
});

test("R2 an object hidden by any means counts for its spots at once", () => {
  // By hand, with the wand, with Hide anyway: all one object choice.
  const byHand = chooseObject({}, cart.object, true);
  assert.equal(readAt(byHand, cartSpot), TOWN);
  // A plugin spelt in another case is the same plugin (this read open before).
  const spelt = {
    ...wallSpot,
    parts: [
      wall,
      townWall,
      { ...townWall, plugin: "town mod.esp", object: { plugin: "town mod.esp", localId: 21 } },
    ],
  };
  const both = chooseObject(
    chooseObject({}, townWall.object, true),
    { plugin: "town mod.esp", localId: 21 },
    true,
  );
  assert.equal(decisionAt(both, spelt.finding, null, spelt.parts as never), TOWN);
  // Hiding one of two parts of a mod leaves the spot open.
  const two = { ...wallSpot, parts: [wall, townWall, part(TOWN, 15, "Extra")] };
  assert.equal(
    decisionAt(chooseObject({}, townWall.object, true), two.finding, null, two.parts as never),
    undefined,
  );
});

// The cart of a stable, shaped like the one reported: one mod's cart parts sit
// in several spots, each paired with another mod's object.
const CARTMOD = "Cart Mod.esp";
const stable = {
  first: spotAt([part(CARTMOD, 31, "CartPassengerSTATIC"), part(HOUSE, 41, "Rail")]),
  second: spotAt([part(CARTMOD, 32, "CartFurniturePassenger"), part(HOUSE, 42, "Seat")]),
};
const cartObjects = (choices: PatchChoices) =>
  [stable.first, stable.second].map((spot) =>
    decisionAt(choices, spot.finding, spotKey(spot as never), spot.parts as never),
  );

test("R2 a cart hidden by hand reads decided in each spot whose cart parts are hidden", () => {
  const none = cartObjects({});
  assert.deepEqual(none, [undefined, undefined]);
  const one = chooseObject({}, stable.first.parts[0]?.object as never, true);
  assert.deepEqual(cartObjects(one), [CARTMOD, undefined], "only the spot of the hidden part");
  const both = chooseObject(one, stable.second.parts[0]?.object as never, true);
  assert.deepEqual(cartObjects(both), [CARTMOD, CARTMOD]);
});

test("R2 list, health and the decisions snapshot read a hand-hidden spot alike", () => {
  const byHand = chooseObject({}, cart.object, true);
  const finding = {
    finding: { id: cartSpot.finding, kind: "objects.overlapping" },
  } as unknown as RenderedFinding;
  // biome-ignore lint/suspicious/noExplicitAny: the check reads only what it needs.
  const mapSpot = { ...cartSpot, console: "coc x", objects: 3 } as any as MapSpot;
  const [health] = collisionSpots([finding], [mapSpot], new Set(), new Set(), byHand);
  const list = decisionAt(byHand, cartSpot.finding, keyOf(cartSpot), cartSpot.parts as never);
  const snapshot = decisionsOf({
    choices: byHand,
    spots: new Map([[cartSpot.finding, [mapSpot]]]),
  });
  assert.equal(list, TOWN);
  assert.equal(snapshot.decisionOf(mapSpot), list);
  assert.notEqual(health?.state, "open");
  assert.ok(snapshot.isHidden(cart.object));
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
  assert.ok(!standingKeysOf(anyway).has(matchKey(rib.object)), "the mark of standing is gone");
  const here = chooseSpotHiding(kept.choices, keyOf(ribSpot), ribSpot.parts as never, TOWN);
  assert.ok(hidden(here).has(matchKey(rib.object)));
  assert.ok(!standingKeysOf(here).has(matchKey(rib.object)));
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
  const other = keptVersion({
    choices: kept.choices,
    spots,
    cluster,
    segments: null,
    area: null,
    side: 1,
    facts,
  });
  assert.ok(other.hidden.has(matchKey(beam.object)), "the house mod's beam goes now");
  assert.ok(!other.hidden.has(matchKey(rib.object)), "the rib is the kept side's part now");
  assert.ok(other.hidden.has(matchKey(wall.object)), "the other side is kept now");
  assert.ok(!other.hidden.has(matchKey(townWall.object)));
});

test("R4 hovering a choice changes no layout: the preview notes are an overlay, never in the flow", () => {
  const css = readFileSync(new URL("../src/collisions.css", import.meta.url), "utf8");
  // Layout is checked by source here; measuring the bar in the browser preview is a manual check (book).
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

test("R1 a bridge whose every part of the side given up stands is decided and listed, not left open", () => {
  // Shaped like the reported bridge: parts the game draws from afar, a roof and a cap.
  const span = part(TOWN, 51, "Span");
  const cap = part(TOWN, 52, "WallCap");
  const roof = part(TOWN, 53, "PorchRoof");
  const bridgeSpot = spotAt([part(HOUSE, 61, "Arch"), span, cap]);
  const roofSpot = spotAt([part(HOUSE, 62, "Porch"), roof]);
  const list = [bridgeSpot, roofSpot];
  const map = new Map<string, any[]>([["collision-tower", list]]);
  const bridge = {
    plugins: passage.plugins,
    parts: [list.flatMap((one) => one.parts.filter((x) => x.plugin === HOUSE)), [span, cap, roof]],
    min: [-100, -100, 0],
    max: [100, 100, 300],
  };
  const far = (object: { plugin: string; localId: number }) =>
    [
      matchKey(object),
      {
        object,
        verdict: "careful" as const,
        reasons: [{ kind: "visible-when-distant" as const }],
      },
    ] as const;
  const result = keptVersion({
    choices: {},
    spots: map,
    cluster: {
      plugins: bridge.plugins,
      spots: list.map((one) => ({ key: spotKey(one as never) as string })),
      passage: { passage: bridge as never },
    } as never,
    segments: null,
    area: null,
    side: 0,
    facts: passageFacts(
      bridge as never,
      new Map([far(span.object), far(cap.object), far(roof.object)]),
    ),
  });
  for (const one of list) {
    assert.equal(
      decisionAt(result.choices, one.finding, spotKey(one as never), one.parts as never),
      TOWN,
    );
  }
  assert.equal(result.stays.length, 3, "all three parts are listed as standing");
});

test("R6 an explicit Both followed by hiding one side's parts by hand reads as that side going", () => {
  const both = { [keyOf(wallSpot)]: null } as PatchChoices;
  assert.equal(readAt(both, wallSpot), null, "both kept, nothing hidden: both kept");
  // The user hides the town mod's wall by hand: the list may no longer say "both kept".
  const hand = chooseObject(both, townWall.object, true);
  assert.equal(readAt(hand, wallSpot), TOWN);
  // The same through the one reading every page uses.
  const snapshot = decisionsOf({ choices: hand, spots: spots as never });
  assert.equal(snapshot.decisionOf(wallSpot as never), TOWN);
});

test("R6 an explicit Both with only some of a side's parts hidden reads as custom, not as decided", () => {
  const twoParts = spotAt([wall, townWall, rib]);
  const key = keyOf(twoParts);
  const hand = chooseObject({ [key]: null } as PatchChoices, townWall.object, true);
  // Half of the town mod's parts are hidden: neither both kept nor the town mod gone.
  assert.equal(decisionAt(hand, twoParts.finding, key, twoParts.parts as never), undefined);
  const decided = decidedOf([{ spot: twoParts as never, finding: twoParts.finding }], hand);
  assert.equal(decided.type, "mixed", "told as an exception, not as open and not as decided");
  // What the patch does is unchanged: the hand-hidden part stays hidden.
  assert.ok(
    hiddenKeysOf(new Map([[twoParts.finding, [twoParts as never]]]), hand).has(
      matchKey(townWall.object),
    ),
  );
});

test("R6 a spot decided against one side with the other side hidden in part by hand reads as custom", () => {
  const spot = spotAt([wall, beam, townWall]);
  const key = keyOf(spot);
  const against = { [key]: TOWN } as PatchChoices;
  assert.equal(decisionAt(against, spot.finding, key, spot.parts as never), TOWN);
  // One of the house mod's two parts is hidden as well: not one decision any more.
  const more = chooseObject(against, wall.object, true);
  assert.equal(decisionAt(more, spot.finding, key, spot.parts as never), undefined);
  // The patch still hides what it hid (the effect is not the reading).
  assert.ok(
    hiddenKeysOf(new Map([[spot.finding, [spot as never]]]), more).has(matchKey(townWall.object)),
  );
  // Both sides hidden entirely is the game's version and stays the decision.
  const game = chooseObject(more, beam.object, true);
  assert.equal(decisionAt(game, spot.finding, key, spot.parts as never), TOWN);
});

test("R6 a passage reads as the game's version only when every part that may go is hidden", () => {
  const goes = (choices: PatchChoices) =>
    keptAsTheGame(
      passage as never,
      choices,
      (object) => hidden(choices).has(matchKey(object)),
      null,
    );
  assert.equal(goes({}), false);
  // Half of each side hidden by hand: not the game's version.
  const half = chooseObject(chooseObject({}, wall.object, true), townWall.object, true);
  assert.equal(goes(half), false);
  // Every part that may go is hidden (the bowl may not go; the game ties the rib in but with no facts known it must go too).
  let every: PatchChoices = {};
  for (const one of [wall, beam, post, townWall, rib, cart]) {
    every = chooseObject(every, one.object, true);
  }
  assert.equal(goes(every), true);
});
