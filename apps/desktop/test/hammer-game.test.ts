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
  MAX_AGE,
  MAX_METRES,
  metresOf,
  mulberry32,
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
import { announceFound, forgetFound, watchGoal } from "../src/hammer-game-store.ts";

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
  assert.ok(after.vy >= 330 && after.vy <= 350);
  assert.deepEqual(after.used, ["m"]);
  const again = stepCreature({ ...falling, used: ["m"] }, 1 / 120, [mushroom]);
  assert.notEqual(again.event, "mushroom");
});

test("a hive slows the cabbage down a lot", () => {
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
  assert.ok(after.vx <= 400 * 0.5 + 1);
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

// Seeded crowds of swings: the player stops each gauge at a random moment.
// Three seeds, so that no one lucky sequence decides. A swing is judged by
// what the player did with the gauges, never by where it landed:
// - poor: a feeble hit (under a fifth of the power) or an angle nearly
//   straight up (over nine tenths of the angle gauge);
// - good: a middle angle (a quarter to three quarters) and a firm hit
//   (at least three fifths of the power).
const SEEDS = [1, 42, 7];

function swings(seed: number, count: number) {
  const random = mulberry32(seed);
  const found: { angle: number; power: number; metres: number }[] = [];
  for (let i = 0; i < count; i += 1) {
    const angle = sweep(random() * 3.2, 1.6);
    const power = sweep(random() * 2, 1);
    found.push({ angle, power, metres: metresOf(flightOf(angle, power).furthest) });
  }
  return found;
}

function median(values: number[]): number {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.floor((sorted.length - 1) / 2)] ?? 0;
}

function share(values: number[], inside: (m: number) => boolean): number {
  return values.filter(inside).length / values.length;
}

const crowds = SEEDS.map((seed) => swings(seed, 1500));
const crowd = crowds.flat();
const isPoor = (s: { angle: number; power: number }) => s.power < 0.2 || s.angle > 0.9;
const isGood = (s: { angle: number; power: number }) =>
  s.angle >= 0.25 && s.angle <= 0.75 && s.power >= 0.6;

test("a poor swing flies 10 to 30 metres", () => {
  for (const one of crowds) {
    const poor = one.filter(isPoor).map((s) => s.metres);
    assert.ok(poor.length > 200);
    assert.ok(median(poor) >= 10 && median(poor) <= 30, `median ${median(poor)}`);
    const usual = share(poor, (m) => m >= 10 && m <= 30);
    assert.ok(usual >= 0.7, `share ${usual}`);
  }
});

test("a good swing flies 40 to 80 metres, and 100 takes some luck", () => {
  for (const one of crowds) {
    const good = one.filter(isGood).map((s) => s.metres);
    assert.ok(good.length > 200);
    assert.ok(median(good) >= 40 && median(good) <= 80, `median ${median(good)}`);
    // Most good swings, not just the median one, land in the band.
    const usual = share(good, (m) => m >= 40 && m <= 80);
    assert.ok(usual >= 0.8, `usual ${usual}`);
    const lucky = share(good, (m) => m >= GOAL_METRES);
    assert.ok(lucky >= 0.05 && lucky <= 0.15, `lucky ${lucky}`);
  }
});

test("a poor swing never reaches the goal, a good one is never short of 30 metres", () => {
  for (const s of crowd) {
    if (isPoor(s)) {
      assert.ok(s.metres < GOAL_METRES, `poor ${s.metres}`);
    }
    if (isGood(s)) {
      assert.ok(s.metres >= 30, `good ${s.metres}`);
    }
  }
});

test("no swing, whatever the timing, flies past the hard bound", () => {
  for (const s of crowd) {
    assert.ok(s.metres <= MAX_METRES + 5, `${s.metres}`);
  }
  for (let a = 0; a <= 1; a += 0.25) {
    for (let p = 0; p <= 1; p += 0.25) {
      const end = flightOf(a, p);
      assert.ok(end.done);
      assert.ok(end.age <= MAX_AGE + 0.1);
    }
  }
});

test("the goal is told exactly once per flight, however long it goes on", () => {
  let sent = false;
  let told = 0;
  for (const metres of [0, 20, 99.9, 100, 100.4, 130, 250, 250]) {
    const next = watchGoal(sent, metres);
    sent = next.sent;
    told += next.fire ? 1 : 0;
  }
  assert.equal(told, 1);
  assert.equal(watchGoal(false, 99.9).fire, false);
  // A flight that never gets there tells nothing; a real flight over the goal tells once.
  let c = hitCreature(0.4, 1);
  let flightSent = false;
  let flightTold = 0;
  for (let i = 0; i < 120 * 45 && !c.done; i += 1) {
    c = stepCreature(c, 1 / 120, obstaclesBetween(c.x - 60, c.x + 60));
    const next = watchGoal(flightSent, metresOf(c.furthest));
    flightSent = next.sent;
    flightTold += next.fire ? 1 : 0;
  }
  assert.ok(flightTold <= 1);
  assert.equal(flightTold, metresOf(c.furthest) >= GOAL_METRES ? 1 : 0);
});

test("finding the game is told exactly once, however often it is opened", () => {
  forgetFound();
  const told: string[] = [];
  for (let i = 0; i < 4; i += 1) {
    announceFound((id) => told.push(id));
  }
  assert.deepEqual(told, ["secret-game"]);
  forgetFound();
});
