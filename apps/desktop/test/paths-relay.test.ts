// Tests the choice that lays the paths of a place anew (package 2C): kept as
// `pathbuild:relay|<place>` without the world after the patch, the region
// from what says where, the same keys for the same place.
//
// Made up: a mesh of the harbour in Tamriel 5,3 and a pier in Whiterun.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  isBuilt,
  pathBuildKey,
  pathBuildsOf,
  readPathBuild,
  withPathBuild,
} from "../src/path-builds.ts";
import {
  boxAround,
  jointsNote,
  leanTitle,
  placeArea,
  RELAY_MARGIN,
  relayBuild,
  stackArea,
  tierTitle,
} from "../src/paths-relay.ts";
import { pathsRelayTexts } from "../src/paths-relay-texts.ts";

const harbour = { type: "exterior", world: "Tamriel", x: 5, y: 3 } as const;

test("a box lies around the points with the margin on every side", () => {
  assert.deepEqual(
    boxAround(
      [
        [10, 20],
        [30, 5],
      ],
      4,
    ),
    [6, 1, 34, 24],
  );
  assert.equal(boxAround([], 4), null);
});

test("a place laid anew is one choice per place, whoever the objects belong to", () => {
  const build = relayBuild({
    location: harbour,
    objects: [{ plugin: "boats.esp", localId: 0x801 }],
  });
  assert.equal(pathBuildKey(build), "pathbuild:relay|tamriel 5,3");
  assert.equal(build.plugin, "");
  const other = relayBuild({ location: harbour, points: [[1, 2]] });
  assert.equal(pathBuildKey(other), pathBuildKey(build));
});

test("the world after the patch is asked with, never kept in the choice", () => {
  const area = { location: harbour, objects: [{ plugin: "boats.esp", localId: 0x801 }] };
  const asked = relayBuild(area, {
    hidden: [{ plugin: "boats.esp", localId: 0x801 }],
    moves: [],
  });
  assert.equal(asked.relay?.hidden?.length, 1);
  const kept = relayBuild(area);
  assert.equal(kept.relay?.hidden, undefined);
  assert.equal(kept.relay?.moves, undefined);
  const choices = withPathBuild({}, kept, true);
  assert.equal(isBuilt(choices, asked), true);
  assert.deepEqual(readPathBuild(choices[pathBuildKey(kept)]), kept);
  assert.deepEqual(pathBuildsOf(choices), [kept]);
  assert.deepEqual(withPathBuild(choices, kept, false), {});
});

test("the region of a stacked place is a box around both sides' triangles", () => {
  const stack = {
    location: harbour,
    firstTriangles: [
      [
        [0, 0, 0],
        [100, 0, 0],
        [0, 100, 0],
      ],
    ],
    secondTriangles: [
      [
        [200, 50, 10],
        [300, 50, 10],
        [200, 150, 10],
      ],
    ],
  };
  // biome-ignore lint/suspicious/noExplicitAny: a made-up stack with the fields the area reads
  const area = stackArea(stack as any);
  assert.equal(area.points?.length, 6);
  const build = relayBuild(area);
  assert.deepEqual(build.relay?.within, [
    -RELAY_MARGIN,
    -RELAY_MARGIN,
    300 + RELAY_MARGIN,
    150 + RELAY_MARGIN,
  ]);
});

test("a place file says where from its collisions, its stacks and what is lost", () => {
  const file = {
    place: harbour,
    spots: [{ spot: { parts: [{ object: { plugin: "boats.esp", localId: 0x801 } }] } }],
    conflicts: [
      {
        state: {
          type: "broken",
          lost: [{ destination: { position: [4, 8, 0] } }],
        },
      },
      { state: { type: "works" } },
    ],
    stacks: [],
  };
  // biome-ignore lint/suspicious/noExplicitAny: a made-up place file with the fields the area reads
  const area = placeArea(file as any);
  assert.equal(area?.objects?.length, 1);
  assert.deepEqual(area?.points, [[4, 8]]);
  assert.equal(placeArea({ place: harbour, spots: [], conflicts: [], stacks: [] }), null);
});

test("every tier has its words in both languages", () => {
  for (const lang of ["en", "de"] as const) {
    for (const tier of ["good", "okay", "experimental"] as const) {
      assert.notEqual(pathsRelayTexts[lang].tier[tier], "");
      assert.notEqual(pathsRelayTexts[lang].tierHint[tier], "");
    }
  }
});

test("a tier that leans on old paths put back says so in its tooltip", () => {
  const quality = {
    tier: "good",
    coverage: 90,
    clearance: 90,
    reached: 2,
    of: 2,
    lost: 0,
  } as const;
  assert.equal(tierTitle("Good.", quality, "Leans."), "Good.");
  assert.equal(tierTitle("Good.", { ...quality, leansOnOld: 0 }, "Leans."), "Good.");
  assert.equal(tierTitle("Good.", { ...quality, leansOnOld: 2 }, "Leans."), "Good. Leans.");
  assert.equal(tierTitle("Good.", null, "Leans."), "Good.");
  assert.equal(leanTitle("Good.", "Leans.", 3), "Good. Leans.");
  assert.equal(leanTitle("Good.", "Leans.", 0), "Good.");
  assert.equal(leanTitle("Good.", "Leans.", undefined), "Good.");
  for (const lang of ["en", "de"] as const) {
    assert.notEqual(pathsRelayTexts[lang].leansOnOld, "");
  }
});

test("a tooltip with the old paths put back and corner gaps joins both lines", () => {
  const note = jointsNote(
    { found: 1, laid: 1, left: 0, steep: 0, solid: 0, wide: 0 },
    pathsRelayTexts.en.joints,
  );
  assert.equal(leanTitle("Good.", "Leans.", 2, note), "Good. Leans. 1 corner gap joined");
  assert.equal(leanTitle("Good.", "Leans.", 0, note), "Good. 1 corner gap joined");
  assert.equal(leanTitle("Good.", "Leans.", 0), "Good.");
});

test("the tooltip of the tier tells what was done about corner gaps", () => {
  const en = pathsRelayTexts.en;
  const de = pathsRelayTexts.de;
  type Gaps = {
    found: number;
    laid: number;
    left: number;
    steep?: number;
    solid?: number;
    wide?: number;
    covered?: number;
    misshapen?: number;
    unread?: number;
    closedIn?: number;
  };
  const say = (joints: Gaps | undefined, lang = en) =>
    jointsNote(joints && { steep: 0, solid: 0, wide: 0, ...joints }, lang.joints);
  assert.equal(say({ found: 4, laid: 3, left: 1 }), "3 corner gaps joined, 1 left open");
  assert.equal(say({ found: 1, laid: 1, left: 0 }), "1 corner gap joined");
  assert.equal(say({ found: 2, laid: 0, left: 2 }), "2 corner gaps left open");
  assert.equal(say({ found: 1, laid: 0, left: 1 }), "1 corner gap left open");
  assert.equal(
    say({ found: 4, laid: 3, left: 1, steep: 1 }),
    "3 corner gaps joined, 1 left open (too steep)",
  );
  assert.equal(
    say({ found: 5, laid: 0, left: 5, steep: 2, wide: 1 }),
    "5 corner gaps left open (2 too steep, 1 too wide)",
  );
  assert.equal(
    say({ found: 2, laid: 0, left: 2, solid: 2 }),
    "2 corner gaps left open (something solid in the way)",
  );
  assert.equal(
    say({ found: 2, laid: 1, left: 1, steep: 1 }, de),
    "1 Eckenlücke geschlossen, 1 blieb offen (zu steil)",
  );
  assert.equal(
    say({ found: 3, laid: 0, left: 3, wide: 3 }, de),
    "3 Eckenlücken blieben offen (zu weit)",
  );
  // Every reason a corner is left for has its words.
  assert.equal(
    say({ found: 5, laid: 1, left: 4, covered: 1, misshapen: 1, unread: 1, closedIn: 1 }),
    "1 corner gap joined, 4 left open (1 other paths in the way, 1 no room for a proper triangle, 1 paths there could not be read, 1 nothing to attach to)",
  );
  assert.equal(
    say({ found: 2, laid: 0, left: 2, covered: 2 }, de),
    "2 Eckenlücken blieben offen (andere Wege im Weg)",
  );
  assert.equal(say({ found: 0, laid: 0, left: 0 }), "");
  assert.equal(say(undefined), "");
  assert.equal(say({ found: 4, laid: 3, left: 1 }, de), "3 Eckenlücken geschlossen, 1 blieb offen");
  assert.equal(say({ found: 1, laid: 1, left: 0 }, de), "1 Eckenlücke geschlossen");
  assert.equal(say({ found: 3, laid: 0, left: 3 }, de), "3 Eckenlücken blieben offen");
  assert.equal(
    say({ found: 5, laid: 3, left: 2 }, de),
    "3 Eckenlücken geschlossen, 2 blieben offen",
  );
  const quality = {
    tier: "good",
    coverage: 90,
    clearance: 95,
    reached: 2,
    of: 2,
    lost: 0,
    leansOnOld: 2,
  } as const;
  const note = say({ found: 2, laid: 1, left: 1 });
  assert.equal(
    tierTitle("Good.", quality, "Leans.", note),
    "Good. Leans. 1 corner gap joined, 1 left open",
  );
  assert.equal(tierTitle("Good.", null, "Leans.", note), "Good. 1 corner gap joined, 1 left open");
  assert.equal(tierTitle("Good.", null, "Leans.", ""), "Good.");
});
