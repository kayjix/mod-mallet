// Tests of deciding a whole passage and showing one of its parts again,
// with a made-up passage: a bunkhouse two mods build, one of them with a
// ladder on its roof.

import assert from "node:assert/strict";
import { test } from "node:test";
import { decidedOf } from "../src/decisions.ts";
import {
  fateOf,
  hiddenByHand,
  keepPassage,
  keptVersion,
  passageFacts,
  unnamedParts,
} from "../src/passage-choices.ts";
import {
  chooseObject,
  decisionAt,
  hiddenKeysOf,
  matchKey,
  type PatchChoices,
  revealObjects,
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
const roof = part(HOUSE, 2, "Roof");
const townWall = part(TOWN, 11, "Wall");
const ladder = part(TOWN, 12, "Ladder");
const crate = part(TOWN, 13, "Crate");

const spotAt = (parts: ReturnType<typeof part>[]) => ({
  finding: "collision-house-town",
  parts,
  location: { type: "exterior", world: "Tamriel", x: 0, y: 0 },
  position: [0, 0, 0],
});
// Two spots: the walls inside each other, the roof through the ladder. The
// crate is part of the passage but of no spot.
const walls = spotAt([wall, townWall]);
const top = spotAt([roof, ladder]);
// biome-ignore lint/suspicious/noExplicitAny: made-up spots carry only what the code reads.
const spots = new Map<string, any[]>([["collision-house-town", [walls, top]]]);
const keys = [spotKey(walls as never), spotKey(top as never)] as string[];

const passage = {
  plugins: [HOUSE, TOWN] as [string, string],
  parts: [
    [wall, roof],
    [townWall, ladder, crate],
  ],
  min: [-100, -100, 0],
  max: [100, 100, 300],
};
const cluster = {
  plugins: passage.plugins,
  spots: keys.map((key) => ({ key })),
  passage: { passage: passage as never },
};

const hidden = (choices: PatchChoices) => hiddenKeysOf(spots, choices);

test("keeping one version hides the other's parts, spots and the part of no spot alike", () => {
  const next = keepPassage({}, spots, cluster, null, 0);
  for (const gone of [townWall, ladder, crate]) {
    assert.ok(hidden(next).has(matchKey(gone.object)), gone.name);
  }
  for (const kept of [wall, roof]) {
    assert.ok(!hidden(next).has(matchKey(kept.object)), kept.name);
  }
  for (const key of keys) {
    assert.equal(decisionAt(next, walls.finding, key, walls.parts as never), TOWN);
  }
});

test("a part the passage decision hid is shown again, and the passage keeps its decision elsewhere", () => {
  const decided = keepPassage({}, spots, cluster, null, 0);
  const shown = revealObjects(decided, spots, [ladder.object]);
  assert.ok(!hidden(shown).has(matchKey(ladder.object)), "the ladder is shown again");
  // Its spot keeps both; the other spot and the part of no spot stay decided.
  assert.equal(decisionAt(shown, top.finding, keys[1] as string, top.parts as never), null);
  assert.equal(decisionAt(shown, walls.finding, keys[0] as string, walls.parts as never), TOWN);
  assert.ok(hidden(shown).has(matchKey(townWall.object)));
  assert.ok(hidden(shown).has(matchKey(crate.object)));
});

test("what the game ties in stays when the other version goes", () => {
  const next = keepPassage({}, spots, cluster, null, 0, new Set([matchKey(crate.object)]));
  assert.ok(!hidden(next).has(matchKey(crate.object)));
});

test("keeping a version shows its parts hidden by hand, and says which they were", () => {
  const byHand = chooseObject({}, wall.object, true);
  const found = hiddenByHand(byHand, passage as never, null, null, 0);
  assert.deepEqual(found.map(matchKey), [matchKey(wall.object)]);
  const next = revealObjects(keepPassage(byHand, spots, cluster, null, 0), spots, found);
  assert.ok(!hidden(next).has(matchKey(wall.object)));
});

test("keeping both shows every part of the passage", () => {
  const decided = keepPassage({}, spots, cluster, null, 0);
  const both = keepPassage(decided, spots, cluster, null, null);
  assert.equal(hidden(both).size, 0);
});

// A porch roof of the town mod that the game draws from afar, and a
// lantern the scan says may not go: both parts of no spot.
const porch = part(TOWN, 14, "Porch roof");
const lantern = part(TOWN, 15, "Lantern", false);
const tied = {
  ...passage,
  parts: [passage.parts[0] ?? [], [...(passage.parts[1] ?? []), porch, lantern]],
};
const tiedCluster = { ...cluster, passage: { passage: tied as never } };
const ties = new Map([
  [
    matchKey(porch.object),
    {
      object: porch.object,
      verdict: "careful" as const,
      reasons: [{ kind: "large-reference" as const }],
    },
  ],
]);

test("the preview of a version hides exactly what keeping it hides, and names what stays", () => {
  // The house mod's wall hidden by hand before: keeping its version shows it again.
  const before = chooseObject({}, wall.object, true);
  const facts = passageFacts(tied as never, ties);
  const input = {
    choices: before,
    spots,
    cluster: tiedCluster,
    segments: null,
    area: null,
    side: 0 as const,
    facts,
  };
  // What the 3D view leaves out while previewing the house mod's version …
  const preview = keptVersion(input).hidden;
  // … and what the patch hides once that version is kept.
  const decided = hidden(keptVersion(input).choices);
  assert.deepEqual([...preview].sort(), [...decided].sort());
  for (const gone of [townWall, ladder, crate]) {
    assert.ok(preview.has(matchKey(gone.object)), gone.name);
  }
  // What the game relies on stays in the preview as in the decision.
  for (const stays of [porch, lantern, wall]) {
    assert.ok(!preview.has(matchKey(stays.object)), stays.name);
  }
  const { stays, gone, byHand } = keptVersion(input);
  assert.deepEqual(
    stays.map((one) => [matchKey(one.object), one.fate, one.reasons]),
    [
      [matchKey(porch.object), "careful", ["large-reference"]],
      [matchKey(lantern.object), "locked", []],
    ],
  );
  assert.equal(gone.length, 3);
  assert.deepEqual(byHand.map(matchKey), [matchKey(wall.object)]);
});

test("a part's fate: the game's own, needed, tied in, walked on, or free to go", () => {
  const facts = passageFacts(tied as never, ties);
  assert.equal(fateOf(crate.object, facts), "go");
  assert.equal(fateOf(porch.object, facts), "careful");
  assert.equal(fateOf(lantern.object, facts), "locked");
  assert.equal(fateOf({ plugin: "Skyrim.esm", localId: 1 }, facts), "game");
  assert.equal(fateOf(crate.object, { ...facts, walked: () => true }), "walked");
});

test("an object of the game a mod moved is named by its record and stays when that mod's version goes", () => {
  // Town Mod turned the game's bridge: the part names the game's record and
  // counts as Town Mod's.
  const bridge = {
    ...part(TOWN, 0x3ac46, "Bridge"),
    object: { plugin: "Skyrim.esm", localId: 0x3ac46 },
  };
  const span = spotAt([roof, bridge]);
  // biome-ignore lint/suspicious/noExplicitAny: made-up spots carry only what the code reads.
  const withBridge = new Map<string, any[]>([["collision-house-town", [walls, span]]]);
  const spanKey = spotKey(span as never) as string;
  const bridged = {
    plugins: passage.plugins,
    spots: [{ key: keys[0] as string }, { key: spanKey }],
    passage: {
      passage: {
        ...passage,
        parts: [
          [wall, roof],
          [townWall, bridge],
        ],
      } as never,
    },
  };
  const next = keepPassage({}, withBridge, bridged, null, 0);
  const gone = hiddenKeysOf(withBridge, next);
  assert.ok(gone.has(matchKey(townWall.object)));
  // Hiding it would take the bridge from the game, not from Town Mod.
  assert.ok(!gone.has(matchKey(bridge.object)));
  assert.equal(decisionAt(next, span.finding, spanKey, span.parts as never), TOWN);
  // Its record is the game's, never Town Mod's.
  assert.ok(!gone.has(matchKey({ plugin: TOWN, localId: 0x3ac46 })));
});

test("switching a passage's version leaves no exception behind for a part that stays", () => {
  const decided = (choices: PatchChoices) =>
    decidedOf(
      [walls, top].map((spot) => ({ spot: spot as never, finding: spot.finding })),
      choices,
      passage as never,
    );
  // The crate is tied in, so it stays whichever version is kept.
  const held = new Set([matchKey(crate.object)]);
  const first = keepPassage({}, spots, cluster, null, 0, held);
  const other = keepPassage(first, spots, cluster, null, 1);
  const back = keepPassage(other, spots, cluster, null, 0, held);
  assert.deepEqual(decided(first), { type: "hidden", plugin: TOWN });
  assert.deepEqual(decided(other), { type: "hidden", plugin: HOUSE });
  assert.deepEqual(decided(back), { type: "hidden", plugin: TOWN });
});

test("hiding a mod's part at every spot of a passage names the parts no spot names", () => {
  const found = unnamedParts(passage as never, [walls, top] as never, TOWN);
  assert.deepEqual(found.map(matchKey), [matchKey(crate.object)]);
  assert.deepEqual(unnamedParts(passage as never, [walls, top] as never, HOUSE), []);
  // A part the scan says may not go is not taken along.
  const kept = {
    ...passage,
    parts: [passage.parts[0] ?? [], [...(passage.parts[1] ?? []), lantern]],
  };
  assert.deepEqual(unnamedParts(kept as never, [walls, top] as never, TOWN).map(matchKey), [
    matchKey(crate.object),
  ]);
});

test("where characters walk is not read: every part counts as walked on, not as free", () => {
  const unknown = passageFacts(tied as never, null, null);
  const notAsked = passageFacts(tied as never, null);
  assert.equal(fateOf(wall.object, unknown), "walked");
  assert.equal(fateOf(townWall.object, unknown), "walked");
  assert.equal(fateOf(wall.object, notAsked), "go");
  const known = passageFacts(tied as never, null, new Map([[matchKey(wall.object), 2]]));
  assert.equal(fateOf(wall.object, known), "walked");
  assert.equal(fateOf(townWall.object, known), "go");
});
