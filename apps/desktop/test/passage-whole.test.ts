// A passage is decided as a whole, and every decision can be undone
// (rules R7 and R8 of the map collisions book), with a made-up passage: a
// bridge mod made the game's stone bridge wooden, a tower mod stands its
// towers on the stone one.

import assert from "node:assert/strict";
import { test } from "node:test";
import { keepPassage, keptVersion, passageFacts } from "../src/passage-choices.ts";
import { chooseObject, hiddenKeysOf, matchKey, type PatchChoices, spotKey } from "../src/patch.ts";
import { passageRestores, restoreOf, restoresOf } from "../src/restores.ts";
import {
  broughtBackBy,
  canUndoDecision,
  undoDecision,
  useModVersionAgain,
} from "../src/undo-decision.ts";

const BRIDGES = "Bridges.esp";
const TOWERS = "Towers.esp";
const GAME = "Skyrim.esm";
const part = (plugin: string, localId: number, name: string, counts = plugin) => ({
  object: { plugin, localId },
  plugin: counts,
  name,
  hideable: true,
  suggested: false,
});
const bridge = part(GAME, 0x3acae, "WoodBridge", BRIDGES);
const frame = part(BRIDGES, 1, "Frame");
const tower = part(TOWERS, 11, "Tower");
const shield = part(TOWERS, 12, "Shield");
const spotAt = (parts: ReturnType<typeof part>[]) => ({
  finding: "collision-bridges-towers",
  parts,
  location: { type: "exterior", world: "Tamriel", x: 8, y: -4 },
  position: [0, 0, 0],
});
const one = spotAt([frame, tower]);
const two = spotAt([bridge, shield]);
// biome-ignore lint/suspicious/noExplicitAny: made-up spots carry only what the code reads.
const spots = new Map<string, any[]>([["collision-bridges-towers", [one, two]]]);
const keys = [spotKey(one as never), spotKey(two as never)] as string[];
const version = (name: string) => ({
  plugin: GAME,
  name,
  model: "meshes/x.nif",
  off: false,
  position: [1, 2, 3] as [number, number, number],
  rotation: [0, 0, 0] as [number, number, number],
  scale: 1000,
});
// Two game objects: the bridge the towers stand on, and a wall the bridge mod switched off nearby.
const wall = { plugin: GAME, localId: 0x99 };
const passage = {
  plugins: [BRIDGES, TOWERS] as [string, string],
  location: { type: "exterior", world: "Tamriel", x: 8, y: -4 },
  parts: [
    [bridge, frame],
    [tower, shield],
  ],
  min: [-100, -100, 0],
  max: [100, 100, 300],
  game: [
    {
      object: bridge.object,
      name: "WoodBridge",
      winner: BRIDGES,
      now: [1, 2, 3] as [number, number, number],
      changed: [true, false] as [boolean, boolean],
      reliedOn: [true, true] as [boolean, boolean],
      keep: [null, version("Bridge01")],
      original: version("Bridge01"),
    },
    {
      object: wall,
      name: "Wall",
      winner: BRIDGES,
      now: null,
      changed: [true, false] as [boolean, boolean],
      reliedOn: [false, false] as [boolean, boolean],
      keep: [null, version("Wall")],
      original: version("Wall"),
    },
  ],
};
const cluster = {
  plugins: passage.plugins,
  spots: keys.map((key) => ({ key })),
  passage: { passage: passage as never },
};
const facts = passageFacts(passage as never, null);
const decide = (choices: PatchChoices, side: 0 | 1 | null | "game") =>
  keptVersion({ choices, spots, cluster, segments: null, area: null, side, facts });

test("R7 Keep B: everything of A goes and what A changed in the game comes back, needed or not", () => {
  const kept = decide({}, 1);
  assert.ok(kept.hidden.has(matchKey(frame.object)), "A's parts go");
  assert.ok(!kept.hidden.has(matchKey(tower.object)), "B's parts stay");
  assert.equal(restoreOf(kept.choices, bridge.object)?.from, GAME, "the bridge A swapped is back");
  assert.equal(restoreOf(kept.choices, wall)?.from, GAME, "the wall A switched off is back too");
  assert.equal(passageRestores(passage as never, 1).length, 2);
});

test("R7 Keep A is the mirror: A's own changes stay, and nothing of B's change is left", () => {
  const kept = decide({}, 0);
  assert.ok(kept.hidden.has(matchKey(tower.object)));
  assert.equal(restoresOf(kept.choices).size, 0, "B changed no game object: nothing to bring back");
});

test("R7 Original game hides both mods' parts and brings back every changed game object", () => {
  const kept = decide({}, "game");
  for (const gone of [frame, tower, shield]) {
    assert.ok(kept.hidden.has(matchKey(gone.object)), gone.name);
  }
  assert.equal(restoresOf(kept.choices).size, 2);
});

test("R7 Both keeps both: nothing is hidden and nothing is taken back", () => {
  const away = decide({}, 1).choices;
  const both = decide(away, null);
  assert.equal(hiddenKeysOf(spots, both.choices).size, 0);
  assert.equal(restoresOf(both.choices).size, 0);
});

test("R8 undoing Original game restores exactly the earlier state: hidden shown again, restores taken back", () => {
  // The user had hidden one tower part by hand before deciding.
  const before = chooseObject({}, shield.object, true);
  const after = decide(before, "game").choices;
  assert.ok(restoresOf(after).size > 0);
  const undone = undoDecision(after, before, after);
  assert.deepEqual(undone, before);
  assert.equal(restoresOf(undone).size, 0);
  assert.ok(
    hiddenKeysOf(spots, undone).has(matchKey(shield.object)),
    "the hand-hidden part stays hidden",
  );
  assert.ok(!hiddenKeysOf(spots, undone).has(matchKey(frame.object)));
});

test("R8 undoing leaves what was changed since alone, and says when there is nothing to undo", () => {
  const before: PatchChoices = {};
  const after = decide(before, 1).choices;
  // Something else is decided afterwards, elsewhere.
  const later = { ...after, "object:Other.esp|5": "Other.esp" } as PatchChoices;
  const undone = undoDecision(later, before, after);
  assert.equal(undone["object:Other.esp|5"], "Other.esp");
  assert.equal(restoresOf(undone).size, 0);
  assert.ok(canUndoDecision(later, before, after));
  assert.ok(!canUndoDecision(undone, before, after), "nothing is left of the decision to undo");
});

test("R8 a restored object can go back to the mod's version: use the mod's version again", () => {
  const kept = keepPassage({}, spots, cluster, null, 1);
  const again = useModVersionAgain(kept, bridge.object);
  assert.ok(again !== null);
  assert.equal(again.by, BRIDGES);
  assert.equal(restoreOf(again.choices, bridge.object), null);
  // The other restore stays.
  assert.equal(restoreOf(again.choices, wall)?.from, GAME);
  assert.equal(useModVersionAgain({}, bridge.object), null);
  assert.equal(broughtBackBy(kept).get(matchKey(bridge.object)), BRIDGES);
});

// A passage where the towers' mod changed a door of the game, and both mods
// changed a gate: the mirror of the bridge, and the shared case.
const door = { plugin: GAME, localId: 0x41 };
const gate = { plugin: GAME, localId: 0x42 };
const mirrored = {
  ...passage,
  game: [
    {
      object: door,
      name: "Door",
      winner: TOWERS,
      now: [1, 2, 3] as [number, number, number],
      changed: [false, true] as [boolean, boolean],
      reliedOn: [false, true] as [boolean, boolean],
      keep: [version("Door"), null],
      original: version("Door"),
    },
    {
      object: gate,
      name: "Gate",
      winner: TOWERS,
      now: [1, 2, 3] as [number, number, number],
      changed: [true, true] as [boolean, boolean],
      reliedOn: [true, true] as [boolean, boolean],
      keep: [version("GateA"), version("GateB")],
      original: version("Gate"),
    },
  ],
};
const mirroredCluster = { ...cluster, passage: { passage: mirrored as never } };
const mirroredFacts = passageFacts(mirrored as never, null);
const decideMirrored = (side: 0 | 1 | null | "game") =>
  keptVersion({
    choices: {},
    spots,
    cluster: mirroredCluster,
    segments: null,
    area: null,
    side,
    facts: mirroredFacts,
  });

test("R7 Keep A brings back what B changed, and keeps A's own version of what both changed", () => {
  const kept = decideMirrored(0);
  assert.ok(restoreOf(kept.choices, door) !== null, "the door B changed is back");
  assert.ok(restoreOf(kept.choices, gate) !== null, "the gate both changed takes A's version");
  const keepB = decideMirrored(1);
  assert.equal(restoreOf(keepB.choices, door), null, "B's door change stays with B");
  assert.ok(restoreOf(keepB.choices, gate) !== null, "the gate takes B's version");
});

test("R8 undo of a decision that is not known is not offered as exact", () => {
  const kept = decideMirrored(0).choices;
  // Something changed the choices since: the earlier state is no longer there to undo.
  assert.ok(!canUndoDecision(kept, kept, kept));
  assert.ok(!canUndoDecision({}, {}, kept));
});
