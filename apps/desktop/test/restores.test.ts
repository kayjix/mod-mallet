// Tests of bringing objects of the game back as an earlier version had
// them (ADR 0117), with a made-up passage: a bridge mod made the game's
// stone bridge wooden, and a tower mod stands its towers on the stone one.

import assert from "node:assert/strict";
import { test } from "node:test";
import { keepPassage, keptVersion, passageFacts } from "../src/passage-choices.ts";
import { hiddenKeysOf, matchKey, type PatchChoices, spotKey } from "../src/patch.ts";
import {
  areaWithRestores,
  mayKeepWithoutAsking,
  objectOfRestoreKey,
  passageRestores,
  type Restore,
  restoreOf,
  restoresOf,
  takesBack,
  withRestoreMoves,
  withRestores,
} from "../src/restores.ts";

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

// The game's bridge counts as the bridge mod's part: it swapped it.
const bridge = part(GAME, 0x3acae, "WoodBridge", BRIDGES);
const frame = part(BRIDGES, 1, "Frame");
const post = part(BRIDGES, 2, "Post");
const tower = part(TOWERS, 11, "Tower");
const shield = part(TOWERS, 12, "Shield");

const spotAt = (parts: ReturnType<typeof part>[]) => ({
  finding: "collision-bridges-towers",
  parts,
  location: { type: "exterior", world: "Tamriel", x: 8, y: -4 },
  position: [0, 0, 0],
});
const one = spotAt([frame, tower]);
const two = spotAt([post, shield]);
// biome-ignore lint/suspicious/noExplicitAny: made-up spots carry only what the code reads.
const spots = new Map<string, any[]>([["collision-bridges-towers", [one, two]]]);
const keys = [spotKey(one as never), spotKey(two as never)] as string[];

const stone = {
  plugin: GAME,
  name: "Bridge01",
  model: "meshes/landscape/bridges/bridge01.nif",
  off: false,
  position: [34321, -14425, -4482] as [number, number, number],
  rotation: [0, 0, 3200] as [number, number, number],
  scale: 1000,
};
const passage = {
  plugins: [BRIDGES, TOWERS] as [string, string],
  location: { type: "exterior", world: "Tamriel", x: 8, y: -4 },
  parts: [
    [bridge, frame, post],
    [tower, shield],
  ],
  min: [-100, -100, 0],
  max: [100, 100, 300],
  game: [
    {
      object: bridge.object,
      name: "WoodBridge",
      winner: BRIDGES,
      now: [34321, -14425, -4482] as [number, number, number],
      changed: [true, false] as [boolean, boolean],
      reliedOn: [true, true] as [boolean, boolean],
      // Keeping the bridge mod leaves its wood; keeping the towers brings
      // the stone back, as does the game's version.
      keep: [null, stone],
      original: stone,
    },
  ],
};
const cluster = {
  plugins: passage.plugins,
  spots: keys.map((key) => ({ key })),
  passage: { passage: passage as never },
};
const hidden = (choices: PatchChoices) => hiddenKeysOf(spots, choices);

test("a version taken back is kept under its own key and read back", () => {
  const restore: Restore = {
    from: GAME,
    by: BRIDGES,
    name: "Bridge01",
    model: stone.model,
    off: false,
    at: [1, 2, 3],
    rot: [0, 0, 3200],
    scale: 1000,
    now: [1, 2, 3],
    cell: null,
  };
  const choices = withRestores({}, [{ object: bridge.object, restore }]);
  assert.deepEqual(restoreOf(choices, { plugin: "skyrim.esm", localId: 0x3acae }), restore);
  // Any spelling of the plugin is replaced, and null takes it back.
  const again = withRestores(choices, [
    { object: { plugin: "SKYRIM.ESM", localId: 0x3acae }, restore: null },
  ]);
  assert.equal(restoresOf(again).size, 0);
});

test("keeping the towers' version brings back the stone bridge they stand on", () => {
  const next = keepPassage({}, spots, cluster, null, 1);
  assert.equal(restoreOf(next, bridge.object)?.from, GAME);
  assert.equal(restoreOf(next, bridge.object)?.by, BRIDGES);
  assert.ok(takesBack(next, passage as never, 1));
  // The bridge mod's own parts go; the game's bridge is never hidden.
  assert.ok(hidden(next).has(matchKey(frame.object)));
  assert.ok(!hidden(next).has(matchKey(bridge.object)));
  // Unticked, the wooden bridge stays.
  const without = keepPassage({}, spots, cluster, null, 1, new Set(), false);
  assert.equal(restoreOf(without, bridge.object), null);
});

test("keeping the bridge mod's version or both takes nothing back", () => {
  const towers = keepPassage({}, spots, cluster, null, 1);
  assert.equal(restoreOf(keepPassage(towers, spots, cluster, null, 0), bridge.object), null);
  assert.equal(restoreOf(keepPassage(towers, spots, cluster, null, null), bridge.object), null);
});

test("the game's version hides both mods' parts and brings the stone bridge back", () => {
  const facts = passageFacts(passage as never, null);
  const kept = keptVersion({
    choices: {},
    spots,
    cluster,
    segments: null,
    area: null,
    side: "game",
    facts,
  });
  for (const gone of [frame, post, tower, shield]) {
    assert.ok(kept.hidden.has(matchKey(gone.object)), gone.name);
  }
  assert.ok(!kept.hidden.has(matchKey(bridge.object)));
  assert.deepEqual(
    kept.restored.map(({ restore }) => restore.name),
    ["Bridge01"],
  );
  assert.ok(takesBack(kept.choices, passage as never, "game"));
  assert.equal(passageRestores(passage as never, 0).length, 0);
});

test("versions taken back reach the plugin of moves, merged with a move of the same object", () => {
  const choices = keepPassage({}, spots, cluster, null, 1);
  const moved = withRestoreMoves(
    [
      {
        object: { plugin: GAME, localId: 0x3acae },
        from: [0, 0, 0],
        offset: [10, 0, 0],
        turn: 0,
      },
    ],
    choices,
  );
  assert.equal(moved.length, 1);
  assert.equal(moved[0]?.restore, GAME);
  assert.deepEqual(moved[0]?.offset, [10, 0, 0]);
  const alone = withRestoreMoves([], choices);
  assert.deepEqual(alone[0]?.from, [34321, -14425, -4482]);
  assert.deepEqual(alone[0]?.offset, [0, 0, 0]);
});

test("the views draw the version taken back, leave out one switched off and add one brought back", () => {
  const area = {
    world: "Tamriel",
    centre: [34000, -14000] as [number, number],
    radius: 4096,
    objects: [
      {
        id: bridge.object,
        plugin: BRIDGES,
        model: "meshes/wood.nif",
        position: [34321, -14425, -4482] as [number, number, number],
        rotation: [0, 0, 3.2] as [number, number, number],
        scale: 1,
      },
    ],
    actions: [],
  };
  const restore = (off: boolean, at: [number, number, number]): Restore => ({
    from: GAME,
    by: BRIDGES,
    name: "Bridge01",
    model: stone.model,
    off,
    at,
    rot: [0, 0, 1570],
    scale: 950,
    now: null,
    cell: null,
  });
  const swapped = areaWithRestores(
    area,
    restoresOf(withRestores({}, [{ object: bridge.object, restore: restore(false, [1, 2, 3]) }])),
  );
  assert.equal(swapped.objects[0]?.model, stone.model);
  assert.deepEqual(swapped.objects[0]?.position, [1, 2, 3]);
  assert.equal(swapped.objects[0]?.scale, 0.95);
  assert.equal(swapped.objects[0]?.rotation[2], 1.57);
  const off = areaWithRestores(
    area,
    restoresOf(withRestores({}, [{ object: bridge.object, restore: restore(true, [1, 2, 3]) }])),
  );
  assert.equal(off.objects.length, 0);
  // A wall the game has switched off nowhere in the area read comes back in it.
  const wall = { plugin: GAME, localId: 0x99 };
  const added = areaWithRestores(
    area,
    restoresOf(withRestores({}, [{ object: wall, restore: restore(false, [34100, -14100, 0]) }])),
  );
  assert.equal(added.objects.length, 2);
  assert.equal(added.objects[1]?.plugin, GAME);
});

test("keeping one side leaves a nearby game object nothing of it needs; the game's version brings it back", () => {
  const wall = { plugin: GAME, localId: 0x99 };
  const lone = {
    ...passage,
    game: [
      {
        ...passage.game[0],
        object: wall,
        reliedOn: [false, false] as [boolean, boolean],
        keep: [null, { ...stone, name: "Wall" }],
        original: { ...stone, name: "Wall" },
      },
    ],
  };
  assert.equal(passageRestores(lone as never, 1).length, 0);
  assert.equal(passageRestores(lone as never, "game").length, 1);
  assert.ok(mayKeepWithoutAsking(1));
  assert.ok(!mayKeepWithoutAsking("game"));
});

test("a malformed restore key names no object", () => {
  assert.equal(objectOfRestoreKey("restore:Skyrim.esm|zzz"), null);
  assert.equal(objectOfRestoreKey("restore:nobar"), null);
  assert.deepEqual(objectOfRestoreKey("restore:Skyrim.esm|7"), {
    plugin: "Skyrim.esm",
    localId: 7,
  });
});
