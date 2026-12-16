// Tests of carrying out pair rules: the same careful function answers the
// questions and the automatic run; a rule that keeps both decides every
// open spot to keep both.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { PairArea } from "../src/pair-areas.ts";
import type { RuleHit } from "../src/pair-rules.ts";
import { applyPairRules, keepBothAt, type TakeWithSide } from "../src/pair-rules-run.ts";
import { decisionAt, spotKey } from "../src/patch.ts";

const spot = {
  finding: "collision-a-b",
  parts: [{ object: { plugin: "a.esp", localId: 1 }, plugin: "a.esp", name: "Wall" }],
  location: { type: "exterior", world: "Tamriel", x: 1, y: 2 },
  position: [0, 0, 0],
};

const cluster = (plugins: [string, string]) =>
  ({
    key: "c1",
    plugins,
    spots: [{ key: spotKey(spot as never) ?? "k", item: { spot, state: "open" } }],
    kind: "overlap",
    centre: [0, 0, 0],
    radius: 0,
  }) as never;

const hit = (prefer: string | null, places: unknown[]): RuleHit => ({
  rule: { id: "r", mods: ["A", "B"], prefer, area: "inside", world: null, near: null } as never,
  group: {
    key: "A|B|inside",
    mods: ["A", "B"],
    places,
    passages: 0,
    spots: places.length,
  } as PairArea,
  prefer,
});

const modOf = (plugin: string) => plugin.replace(".esp", "");

test("a rule that keeps both decides every open spot to keep both", () => {
  const place = cluster(["A.esp", "B.esp"]);
  const key = spotKey(spot as never);
  assert.notEqual(key, null);
  const after = keepBothAt({}, [place]);
  assert.equal(after[key ?? ""], null);
  assert.notEqual(decisionAt(after, spot.finding, key ?? "", spot.parts as never), undefined);
});

test("rules are applied one after the other, a preferred mod by its side", async () => {
  const place = cluster(["A.esp", "B.esp"]);
  const sides: (0 | 1 | null)[] = [];
  const take: TakeWithSide = async (_api, input) => {
    for (const each of input.clusters) {
      sides.push(input.keep(each));
    }
    return {
      choices: { ...input.choices, took: "yes" },
      taken: input.clusters.map((each) => ({ key: each.key, open: [] })),
      left: [],
    } as never;
  };
  const progress: string[] = [];
  const result = await applyPairRules({} as never, take, {
    choices: {},
    hits: [hit("B", [place]), hit(null, [place])],
    survey: new Map(),
    worlds: [],
    modOf,
    onProgress: (done, total) => progress.push(`${done}/${total}`),
  });
  assert.deepEqual(sides, [1]);
  assert.equal(result.places, 1);
  assert.equal(result.kept, 1);
  assert.deepEqual(progress, ["0/2", "1/2", "2/2"]);
  assert.equal((result.choices as Record<string, unknown>).took, "yes");
});
