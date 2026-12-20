// Tests of taking every suggestion at once, with made-up places: a
// bunkhouse two mods build (one with a bridge characters walk on), and a
// barrel placed twice.

import assert from "node:assert/strict";
import { test } from "node:test";
import { keepSide } from "../src/decisions.ts";
import { keepPassage, passageFacts } from "../src/passage-choices.ts";
import {
  chooseObject,
  chooseSpot,
  decisionAt,
  hiddenKeysOf,
  matchKey,
  type PatchChoices,
  setPins,
  spotKey,
} from "../src/patch.ts";
import {
  type PlaceToTake,
  partsOfPlace,
  placeSuggestion,
  scanHideable,
  takeSuggestions,
  withBatch,
} from "../src/take-suggestions.ts";

const HOUSE = "House Mod.esp";
const TOWN = "Town Mod.esp";
const GAME = "Skyrim.esm";
const FINDING = "collision-house-town";

const part = (
  plugin: string,
  localId: number,
  name: string,
  hideable = true,
  suggested = false,
) => ({
  object: { plugin, localId },
  plugin,
  name,
  hideable,
  suggested,
});

const spotAt = (parts: ReturnType<typeof part>[], finding = FINDING) => ({
  finding,
  parts,
  location: { type: "exterior", world: "Tamriel", x: 0, y: 0 },
  position: [0, 0, 0],
});

const wall = part(HOUSE, 1, "Wall");
const roof = part(HOUSE, 2, "Roof");
const townWall = part(TOWN, 11, "Wall");
const post = part(TOWN, 12, "Post");
const bridge = part(TOWN, 13, "Bridge");
const lamp = part(TOWN, 14, "Lamp");
const rock = part(GAME, 15, "Rock");

const walls = spotAt([wall, townWall]);
const top = spotAt([roof, post]);
const crossing = spotAt([roof, bridge]);
// biome-ignore lint/suspicious/noExplicitAny: made-up spots carry only what the code reads.
const spots = new Map<string, any[]>([[FINDING, [walls, top, crossing]]]);
const keyOf = (spot: unknown) => spotKey(spot as never) as string;
const hidden = (choices: PatchChoices) => hiddenKeysOf(spots, choices);
const decided = (choices: PatchChoices, spot: ReturnType<typeof spotAt>) =>
  decisionAt(choices, spot.finding, keyOf(spot), spot.parts as never);

const noFacts = { tie: () => undefined, hideable: () => undefined, walked: () => false };

/** The bunkhouse with House suggested to keep, its spots and parts as given. */
function bunkhouse(
  over: Partial<PlaceToTake> = {},
  placeSpots: ReturnType<typeof spotAt>[] = [walls, top],
): PlaceToTake {
  return {
    key: "bunkhouse",
    plugins: [HOUSE, TOWN],
    spots: placeSpots.map((spot) => ({ key: keyOf(spot), spot: spot as never })),
    keep: 0,
    parts: [
      [wall.object, roof.object],
      [townWall.object, post.object, rock.object],
    ],
    facts: noFacts,
    ...over,
  };
}

test("a clear suggestion hides what may go and decides the place's spots", () => {
  const result = takeSuggestions({ choices: {}, places: [bunkhouse()] });
  assert.equal(result.taken.length, 1);
  assert.deepEqual(result.left, []);
  for (const gone of [townWall, post]) {
    assert.ok(hidden(result.choices).has(matchKey(gone.object)), gone.name);
  }
  for (const kept of [wall, roof]) {
    assert.ok(!hidden(result.choices).has(matchKey(kept.object)), kept.name);
  }
  assert.equal(decided(result.choices, walls), TOWN);
  assert.equal(decided(result.choices, top), TOWN);
});

test("the game's own objects never go", () => {
  const result = takeSuggestions({ choices: {}, places: [bunkhouse()] });
  assert.ok(!hidden(result.choices).has(matchKey(rock.object)));
  assert.ok(!result.taken[0]?.gone.some((object) => object.plugin === GAME));
});

test("a place without a suggestion stays open and says so", () => {
  const result = takeSuggestions({ choices: {}, places: [bunkhouse({ keep: null })] });
  assert.deepEqual(result.choices, {});
  assert.deepEqual(result.left, [{ key: "bunkhouse", why: "no-suggestion", parts: [] }]);
});

test("where characters walk on what would go, the whole place is left to the user", () => {
  const place = bunkhouse(
    {
      parts: [
        [wall.object, roof.object],
        [townWall.object, bridge.object],
      ],
      facts: { ...noFacts, walked: (object) => matchKey(object) === matchKey(bridge.object) },
    },
    [walls, crossing],
  );
  const result = takeSuggestions({ choices: {}, places: [place] });
  assert.deepEqual(result.choices, {});
  assert.deepEqual(result.left, [{ key: "bunkhouse", why: "walked", parts: [bridge.object] }]);
});

test("a tied-in part stays, its spot is decided, and it is listed", () => {
  const tie = {
    object: post.object,
    verdict: "careful" as const,
    reasons: [{ kind: "large-reference" as const }],
  };
  const place = bunkhouse({
    facts: {
      ...noFacts,
      tie: (object) => (matchKey(object) === matchKey(post.object) ? tie : undefined),
    },
  });
  const result = takeSuggestions({ choices: {}, places: [place] });
  assert.ok(!hidden(result.choices).has(matchKey(post.object)), "the post stays");
  assert.ok(hidden(result.choices).has(matchKey(townWall.object)));
  assert.equal(decided(result.choices, walls), TOWN);
  assert.equal(decided(result.choices, top), TOWN, "the post's spot is decided, the post stands");
  const [taken] = result.taken;
  assert.deepEqual(taken?.open, [keyOf(top)]);
  assert.deepEqual(
    taken?.stays.map((one) => [matchKey(one.object), one.fate, one.reasons]),
    [[matchKey(post.object), "careful", ["large-reference"]]],
  );
});

test("a place where only tied-in parts could go, or nothing, stays open", () => {
  const careful = (object: { plugin: string; localId: number }) => ({
    object,
    verdict: "careful" as const,
    reasons: [],
  });
  const tied = takeSuggestions({
    choices: {},
    places: [
      bunkhouse({ parts: [[wall.object], [post.object]], facts: { ...noFacts, tie: careful } }),
    ],
  });
  assert.deepEqual(tied.choices, {});
  assert.deepEqual(tied.left, [{ key: "bunkhouse", why: "tied", parts: [post.object] }]);

  const nothing = takeSuggestions({
    choices: {},
    places: [bunkhouse({ parts: [[wall.object], [rock.object]] })],
  });
  assert.deepEqual(nothing.left, [{ key: "bunkhouse", why: "nothing", parts: [] }]);
});

test("spots decided by hand keep their decision, and their parts are left alone", () => {
  // Both kept at the top by hand, and the town's wall shown again on its own.
  const byHand = chooseObject(chooseSpot({}, keyOf(top), null), townWall.object, false);
  const result = takeSuggestions({ choices: byHand, places: [bunkhouse()] });
  assert.equal(result.choices[keyOf(top)], null, "the top keeps both");
  assert.ok(!hidden(result.choices).has(matchKey(post.object)), "the post of the top stays");
  assert.ok(!hidden(result.choices).has(matchKey(townWall.object)), "shown by hand, it stays");
  // Nothing left to hide: the place stays open for the user.
  assert.equal(decided(result.choices, walls), undefined);
  assert.deepEqual(result.left, [{ key: "bunkhouse", why: "nothing", parts: [] }]);
});

test("a place with every spot decided is passed over", () => {
  const before = chooseSpot(chooseSpot({}, keyOf(walls), HOUSE), keyOf(top), HOUSE);
  const result = takeSuggestions({ choices: before, places: [bunkhouse()] });
  assert.equal(result.choices, before);
  assert.deepEqual(result.taken, []);
  assert.deepEqual(result.left, []);
});

test("one batch: the choices before it are untouched, so one undo takes it all back", () => {
  const before: PatchChoices = { other: null };
  const barrel = spotAt([part(HOUSE, 21, "Barrel"), part(TOWN, 22, "Barrel")], "copies");
  const placeSpots = new Map(spots).set("copies", [barrel]);
  const result = takeSuggestions({
    choices: before,
    places: [
      bunkhouse(),
      {
        key: "barrel",
        plugins: [HOUSE, TOWN],
        spots: [{ key: keyOf(barrel), spot: barrel as never }],
        keep: 1,
        parts: [[{ plugin: HOUSE, localId: 21 }], [{ plugin: TOWN, localId: 22 }]],
        facts: noFacts,
      },
    ],
  });
  assert.deepEqual(before, { other: null });
  assert.equal(result.taken.length, 2);
  assert.ok(hiddenKeysOf(placeSpots, result.choices).has(matchKey({ plugin: HOUSE, localId: 21 })));
});

test("the suggestion: by size from the passage, by copies where every spot is a duplicate", () => {
  const passage = {
    plugins: [HOUSE, TOWN] as [string, string],
    parts: [[wall, roof], [post]],
    volumes: [100_000, 1_000],
    min: [0, 0, 0],
    max: [1, 1, 1],
  };
  const big = placeSuggestion(
    { plugins: [HOUSE, TOWN], spots: [], passage: { passage: passage as never } },
    undefined,
  );
  assert.equal(big?.side, 0);
  assert.equal(big?.by, "size");

  const copy = spotAt([part(HOUSE, 21, "Barrel"), part(TOWN, 22, "Barrel", true, true)]);
  const copies = placeSuggestion(
    {
      plugins: [HOUSE, TOWN],
      spots: [{ key: "a", item: { spot: copy as never, kind: "duplicate" } }],
    },
    undefined,
  );
  assert.deepEqual(copies, { side: 0, by: "copies", size: null });
  // Not every spot a copy: nothing clear.
  assert.equal(
    placeSuggestion(
      {
        plugins: [HOUSE, TOWN],
        spots: [
          { key: "a", item: { spot: copy as never, kind: "duplicate" } },
          { key: "b", item: { spot: walls as never, kind: "overlap" } },
        ],
      },
      undefined,
    ),
    null,
  );
});

test("a place's parts and the scan's word on them", () => {
  const needed = part(TOWN, 16, "Gate", false);
  const place = {
    plugins: [HOUSE, TOWN] as [string, string],
    spots: [
      { key: "a", item: { spot: spotAt([wall, needed]) as never, kind: "overlap" } },
      { key: "b", item: { spot: spotAt([roof, needed]) as never, kind: "overlap" } },
    ],
  };
  const [house, town] = partsOfPlace(place, undefined);
  assert.deepEqual(
    house.map((one) => one.id),
    [wall.object, roof.object],
  );
  assert.deepEqual(
    town.map((one) => one.id),
    [needed.object],
  );
  assert.equal(scanHideable(place).get(matchKey(needed.object)), false);
  assert.equal(scanHideable(place).get(matchKey(wall.object)), true);
});

test("keeping a side leaves a spot open where a part that stays would go with it", () => {
  const next = keepSide({}, spots, {
    kept: [roof.object],
    gone: [],
    spots: [keyOf(crossing)],
    loser: TOWN,
    stays: [bridge.object],
  });
  assert.ok(!hidden(next).has(matchKey(bridge.object)), "the bridge characters walk on stays");
  assert.equal(decided(next, crossing), undefined);
});

test("keeping a passage's version leaves a part characters walk on standing", () => {
  const passage = {
    plugins: [HOUSE, TOWN] as [string, string],
    parts: [
      [wall, roof],
      [townWall, bridge, lamp],
    ],
    min: [0, 0, 0],
    max: [1, 1, 1],
  };
  const cluster = {
    plugins: passage.plugins,
    spots: [walls, crossing].map((spot) => ({ key: keyOf(spot) })),
    passage: { passage: passage as never },
  };
  const facts = passageFacts(passage as never, null, new Map([[matchKey(bridge.object), 3]]));
  const held = new Set(
    [townWall, bridge, lamp]
      .filter((one) => facts.walked?.(one.object) === true)
      .map((one) => matchKey(one.object)),
  );
  const next = keepPassage({}, spots, cluster, null, 0, held);
  assert.ok(!hidden(next).has(matchKey(bridge.object)), "the bridge stays");
  assert.ok(hidden(next).has(matchKey(townWall.object)));
  assert.ok(hidden(next).has(matchKey(lamp.object)));
  assert.equal(decided(next, walls), TOWN);
  assert.equal(decided(next, crossing), TOWN, "the bridge's spot is decided, the bridge stands");
});

test("a place with stacked doors still open is left to the door panel", () => {
  const doors = { ...walls, doors: { doors: [] } };
  const placeSpots = [doors, top];
  const result = takeSuggestions({ choices: {}, places: [bunkhouse({}, placeSpots as never)] });
  assert.deepEqual(result.choices, {});
  assert.deepEqual(result.left, [{ key: "bunkhouse", why: "doors", parts: [] }]);
});

test("a spot pinned to solve later stays open, with its parts", () => {
  const pinned = setPins({}, [keyOf(top)], true);
  const result = takeSuggestions({ choices: pinned, places: [bunkhouse()] });
  assert.equal(decided(result.choices, top), undefined);
  assert.equal(decided(result.choices, walls), TOWN);
  assert.ok(!hidden(result.choices).has(matchKey(post.object)));
  assert.equal(result.choices[`pin:${keyOf(top)}`], "pinned");
});

test("a batch keeps what was decided while it ran", () => {
  const before: PatchChoices = { a: "x" };
  const after: PatchChoices = { a: "x", b: "y" };
  const now: PatchChoices = { a: "x", c: "z" };
  assert.deepEqual(withBatch(now, before, after), { a: "x", b: "y", c: "z" });
  assert.deepEqual(withBatch(before, before, after), after);
  assert.deepEqual(withBatch({ a: "x", b: "y" }, { a: "x", b: "y" }, { a: "x" }), { a: "x" });
});

test("a place whose ties or walks could not be read stays open and nothing is hidden", () => {
  const result = takeSuggestions({ choices: {}, places: [bunkhouse({ unknown: true })] });
  assert.deepEqual(result.choices, {});
  assert.deepEqual(result.left, [{ key: "bunkhouse", why: "unknown", parts: [] }]);
  assert.equal(result.taken.length, 0);
});
