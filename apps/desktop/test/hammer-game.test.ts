// Tests of the hidden mini-game: the flight of the cabbage, the world it
// flies over, the list of best throws and the ten clicks that find it.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  angleOf,
  CLIFF_X,
  flightOf,
  GOAL_METRES,
  hitCreature,
  launchOf,
  metresOf,
  obstaclesBetween,
  obstaclesOfChunk,
  PLATEAU,
  startCreature,
  stepCreature,
  sweep,
  terrainY,
} from "../src/hammer-game-physics.ts";
import {
  addScore,
  isGameCode,
  parseScores,
  registerClick,
  SECRET_CLICKS,
  TOP,
} from "../src/hammer-game-scores.ts";

test("a gauge sweeps up and down between 0 and 1", () => {
  assert.equal(sweep(0, 1), 0);
  assert.equal(sweep(0.5, 1), 0.5);
  assert.equal(sweep(1, 1), 1);
  assert.equal(sweep(1.5, 1), 0.5);
  assert.equal(sweep(2, 1), 0);
  for (let t = 0; t < 10; t += 0.07) {
    const v = sweep(t, 1.3);
    assert.ok(v >= 0 && v <= 1);
  }
});

test("the launch angle and speed follow the gauges", () => {
  assert.ok(angleOf(0) < angleOf(1));
  const low = launchOf(0.5, 0.1);
  const high = launchOf(0.5, 0.9);
  assert.ok(Math.hypot(high.vx, high.vy) > Math.hypot(low.vx, low.vy));
  assert.ok(low.vx > 0 && low.vy > 0);
});

test("the land is a plateau, a cliff, then hills that stay above zero", () => {
  assert.equal(terrainY(0), PLATEAU);
  assert.equal(terrainY(CLIFF_X), PLATEAU);
  assert.ok(terrainY(CLIFF_X + 200) < PLATEAU - 60);
  for (let x = 0; x < 6000; x += 5) {
    assert.ok(terrainY(x) > 5, `at ${x}`);
  }
});

test("the same chunk of the world is the same every time", () => {
  assert.deepEqual(obstaclesOfChunk(7), obstaclesOfChunk(7));
  assert.deepEqual(obstaclesOfChunk(0), []);
  const found = obstaclesBetween(0, 3000);
  assert.ok(found.length > 5);
  const ids = new Set(found.map((o) => o.id));
  assert.equal(ids.size, found.length);
});

test("a weak hit does not get far, a good one passes the goal", () => {
  const weak = flightOf(0.5, 0.05);
  assert.ok(metresOf(weak.furthest) < 45, `weak: ${metresOf(weak.furthest)}`);
  let best = 0;
  for (let a = 0; a <= 1; a += 0.1) {
    for (let p = 0.5; p <= 1; p += 0.1) {
      best = Math.max(best, metresOf(flightOf(a, p).furthest));
    }
  }
  assert.ok(best >= GOAL_METRES, `best: ${best}`);
});

test("every flight ends, and never goes backwards past the start", () => {
  for (const [a, p] of [
    [0, 0],
    [1, 1],
    [0.3, 0.7],
    [0.9, 0.2],
  ] as const) {
    const end = flightOf(a, p);
    assert.ok(end.done);
    assert.ok(Number.isFinite(end.x) && Number.isFinite(end.y));
    assert.ok(metresOf(end.furthest) >= 0);
  }
});

test("a mushroom bounces the cabbage up and works once", () => {
  const mushroom = { id: "m", kind: "mushroom", x: 600, width: 56 } as const;
  const falling = {
    ...startCreature(),
    x: 600,
    y: terrainY(600) + 26,
    vx: 200,
    vy: -300,
    grounded: false,
  };
  const after = stepCreature(falling, 1 / 120, [mushroom]);
  assert.equal(after.event, "mushroom");
  assert.ok(after.vy > 500);
  assert.deepEqual(after.used, ["m"]);
  const again = stepCreature({ ...falling, used: ["m"] }, 1 / 120, [mushroom]);
  assert.notEqual(again.event, "mushroom");
});

test("a hive stops the cabbage", () => {
  const hive = { id: "h", kind: "hive", x: 600, width: 54 } as const;
  const rolling = {
    ...startCreature(),
    x: 600,
    y: terrainY(600) + 18,
    vx: 400,
    vy: 0,
    grounded: true,
  };
  const after = stepCreature(rolling, 1 / 120, [hive]);
  assert.equal(after.event, "hive");
  assert.ok(after.vx < 100);
});

test("ice lets the cabbage slide further than snow", () => {
  const slide = (ice: boolean) => {
    let c = {
      ...startCreature(),
      x: 100,
      y: terrainY(100) + 18,
      vx: 120,
      vy: 0,
      grounded: true,
    };
    const patch = ice ? [{ id: "i", kind: "ice", x: 100, width: 3000 } as const] : [];
    for (let i = 0; i < 96; i += 1) {
      c = stepCreature(c, 1 / 120, patch);
    }
    return c.x;
  };
  assert.ok(slide(true) > slide(false) + 30);
});

test("the cabbage that has hardly moved for a while is done", () => {
  let c = startCreature();
  for (let i = 0; i < 120 * 2 && !c.done; i += 1) {
    c = stepCreature(c, 1 / 120, []);
  }
  assert.ok(c.done);
  assert.equal(metresOf(c.x), 0);
  assert.equal(hitCreature(0, 0).grounded, false);
});

test("distance in metres counts from the start, one decimal", () => {
  assert.equal(metresOf(230), 0);
  assert.equal(metresOf(0), 0);
  assert.equal(metresOf(1230), 100);
  assert.equal(metresOf(1233.4), 100.3);
});

test("the list keeps the five best, best first", () => {
  let scores: ReturnType<typeof parseScores> = [];
  for (const m of [12, 40, 7, 99, 25, 60, 3]) {
    scores = addScore(scores, { metres: m, at: "" }).scores;
  }
  assert.deepEqual(
    scores.map((s) => s.metres),
    [99, 60, 40, 25, 12],
  );
  assert.equal(scores.length, TOP);
});

test("a throw says which place it took, or none", () => {
  const scores = [50, 40, 30, 20, 10].map((metres) => ({ metres, at: "" }));
  assert.equal(addScore(scores, { metres: 45, at: "" }).place, 2);
  assert.equal(addScore(scores, { metres: 5, at: "" }).place, null);
  assert.equal(addScore([], { metres: 5, at: "" }).place, 1);
  assert.equal(addScore([], { metres: 0, at: "" }).place, null);
});

test("a stored list that is not one is an empty list", () => {
  assert.deepEqual(parseScores(null), []);
  assert.deepEqual(parseScores("not json"), []);
  assert.deepEqual(parseScores('{"a":1}'), []);
  assert.deepEqual(parseScores('[{"metres":"x"},3,null,{"metres":12.5,"at":"t"}]'), [
    { metres: 12.5, at: "t" },
  ]);
});

test("ten quick clicks find the game, slow ones do not", () => {
  let times: number[] = [];
  let found = false;
  for (let i = 0; i < SECRET_CLICKS; i += 1) {
    const next = registerClick(times, 1000 + i * 200);
    times = next.times;
    found = next.found;
    assert.equal(found, i === SECRET_CLICKS - 1);
  }
  assert.deepEqual(times, []);
  // One click a second never adds up.
  times = [];
  for (let i = 0; i < 30; i += 1) {
    const next = registerClick(times, i * 1000);
    times = next.times;
    assert.equal(next.found, false);
  }
});

test("the code word is found in either language, in any case", () => {
  assert.ok(isGameCode("hammerzeit"));
  assert.ok(isGameCode("  Hammerzeit "));
  assert.ok(isGameCode("HAMMERTIME"));
  assert.ok(!isGameCode("hammer"));
  assert.ok(!isGameCode(""));
});
