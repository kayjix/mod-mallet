// The hidden mini-game (Mal's mallet toss): the physics of a grumpy
// cabbage that is hit off a cliff and flies, bounces and slides across a
// snowy hill country. World units are pixels, y points up, and ten pixels
// are one metre. Pure functions, so that the game can be tested without a
// canvas. The picture of it is in `hammer-game.tsx`.

/** Pixels in one metre of the distance shown. */
export const PX_PER_M = 10;
/** Where the cabbage sits before the hit, and how far the cliff is. */
export const START_X = 230;
export const CLIFF_X = 295;
/** The height of the plateau Mal stands on. */
export const PLATEAU = 230;
/** The cabbage's radius. */
export const RADIUS = 18;
/** Pixels per second squared. */
export const GRAVITY = 900;
/** The distance of the achievement. */
export const GOAL_METRES = 100;

/** The kinds of things lying on the way. */
export type ObstacleKind = "mushroom" | "ice" | "hive" | "thorns" | "mammoth";

/** One thing lying on the way, with its centre and how wide it is. */
export interface Obstacle {
  id: string;
  kind: ObstacleKind;
  x: number;
  width: number;
}

function smoothstep(t: number): number {
  const c = Math.min(1, Math.max(0, t));
  return c * c * (3 - 2 * c);
}

/** The height of the snow at `x`: a flat plateau, a cliff, then hills. */
export function terrainY(x: number): number {
  const hills =
    82 + 9 * Math.sin(x / 190 + 1.1) + 6 * Math.sin(x / 71 + 0.3) + 3 * Math.sin(x / 29);
  if (x <= CLIFF_X) {
    return PLATEAU;
  }
  const drop = smoothstep((x - CLIFF_X) / 90);
  return PLATEAU * (1 - drop) + hills * drop;
}

/** The slope of the snow at `x` (height per pixel). */
export function slopeAt(x: number): number {
  return (terrainY(x + 3) - terrainY(x - 3)) / 6;
}

/** A small deterministic random generator, so that the same chunk is the same every run. */
export function mulberry32(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** How wide a chunk of the world is. */
export const CHUNK = 300;

const KINDS: readonly ObstacleKind[] = [
  "mushroom",
  "mushroom",
  "ice",
  "ice",
  "hive",
  "thorns",
  "mammoth",
];

/** The chunks made so far: a flight asks for the same ones every step. */
const chunkCache = new Map<number, Obstacle[]>();

/** The things lying in one chunk; none in the chunks before the cliff's foot. */
export function obstaclesOfChunk(index: number): Obstacle[] {
  const known = chunkCache.get(index);
  if (known !== undefined) {
    return known;
  }
  const made = makeChunk(index);
  chunkCache.set(index, made);
  return made;
}

function makeChunk(index: number): Obstacle[] {
  if (index < 1) {
    return [];
  }
  const random = mulberry32(index * 7919 + 13);
  const count = random() < 0.55 ? 2 : 1;
  const slot = CHUNK / count;
  const found: Obstacle[] = [];
  for (let i = 0; i < count; i += 1) {
    const kind = KINDS[Math.floor(random() * KINDS.length)] ?? "mushroom";
    const width =
      kind === "ice"
        ? 110 + random() * 110
        : kind === "mammoth"
          ? 150
          : kind === "mushroom"
            ? 56
            : 54;
    const margin = width / 2 + 8;
    const x = index * CHUNK + i * slot + margin + random() * Math.max(0, slot - 2 * margin);
    // Nothing on the cliff's face.
    if (x - width / 2 > CLIFF_X + 130) {
      found.push({ id: `${index}:${i}`, kind, x, width });
    }
  }
  return found;
}

/** The things lying between two x positions. */
export function obstaclesBetween(from: number, to: number): Obstacle[] {
  const first = Math.floor(from / CHUNK) - 1;
  const last = Math.floor(to / CHUNK);
  const found: Obstacle[] = [];
  for (let index = first; index <= last; index += 1) {
    found.push(...obstaclesOfChunk(index));
  }
  return found;
}

/** The cabbage. */
export interface Creature {
  x: number;
  y: number;
  vx: number;
  vy: number;
  /** How far it has turned, in radians. */
  turn: number;
  grounded: boolean;
  /** How long it has hardly moved on the ground. */
  stillFor: number;
  /** How long it has flown, in seconds. */
  age: number;
  /** The things that already did something to it. */
  used: string[];
  /** The furthest it has been. */
  furthest: number;
  done: boolean;
  /** What happened in the last step, if anything. */
  event: ObstacleKind | "bounce" | null;
}

/** The cabbage before the hit. */
export function startCreature(): Creature {
  return {
    x: START_X,
    y: terrainY(START_X) + RADIUS,
    vx: 0,
    vy: 0,
    turn: 0,
    grounded: true,
    stillFor: 0,
    age: 0,
    used: [],
    furthest: START_X,
    done: false,
    event: null,
  };
}

/** The distance in metres, one decimal; nothing before the throw's starting point counts. */
export function metresOf(x: number): number {
  return Math.max(0, Math.round(((x - START_X) / PX_PER_M) * 10) / 10);
}

/** 0 to 1 and back, going on: how far a gauge has swept after `seconds`. */
export function sweep(seconds: number, period: number): number {
  const phase = (((seconds / period) % 2) + 2) % 2;
  return phase < 1 ? phase : 2 - phase;
}

/** The launch angle in degrees for a gauge position. */
export function angleOf(t: number): number {
  return 10 + 60 * Math.min(1, Math.max(0, t));
}

/** The speed of the softest hit, in pixels per second. */
const SPEED_MIN = 190;
/** How much faster the hardest hit is than the softest, in pixels per second. */
const SPEED_SPAN = 410;

/** The launch speed in pixels per second for a gauge position. */
export function speedOf(t: number): number {
  return SPEED_MIN + SPEED_SPAN * Math.min(1, Math.max(0, t));
}

/** The velocity of the hit for the two gauge positions. */
export function launchOf(angleT: number, powerT: number): { vx: number; vy: number } {
  const angle = (angleOf(angleT) * Math.PI) / 180;
  const speed = speedOf(powerT);
  return { vx: Math.cos(angle) * speed, vy: Math.sin(angle) * speed };
}

/** The cabbage after the hit, in the air above the plateau's edge. */
export function hitCreature(angleT: number, powerT: number): Creature {
  const { vx, vy } = launchOf(angleT, powerT);
  return { ...startCreature(), vx, vy, grounded: false };
}

/** A hard limit on one flight, in seconds, so that nothing runs for ever. */
export const MAX_AGE = 40;
/** A hard limit on the distance, in metres: the flight ends there at the latest. */
export const MAX_METRES = 250;
/** How fast a rolling cabbage loses speed on snow, per second. */
const GROUND_DRAG = 3;
/** What a mushroom throws the cabbage up with, at the least and at the most. */
const MUSHROOM_MIN = 330;
const MUSHROOM_MAX = 350;

function nearest(
  obstacles: readonly Obstacle[],
  x: number,
  kind: ObstacleKind,
): Obstacle | undefined {
  return obstacles.find((o) => o.kind === kind && Math.abs(x - o.x) < o.width / 2);
}

/** One small step of the flight; call it with steps of about 1/120 second. */
export function stepCreature(c: Creature, dt: number, obstacles: readonly Obstacle[]): Creature {
  if (c.done) {
    return c;
  }
  let { x, y, vx, vy, grounded } = c;
  let event: Creature["event"] = null;
  const used = [...c.used];
  vy -= GRAVITY * dt;
  x += vx * dt;
  y += vy * dt;
  const floor = terrainY(x) + RADIUS;
  grounded = false;
  if (y <= floor) {
    y = floor;
    const slope = slopeAt(x);
    const length = Math.hypot(slope, 1);
    const nx = -slope / length;
    const ny = 1 / length;
    const into = vx * nx + vy * ny;
    if (into < 0) {
      const ice = nearest(obstacles, x, "ice") !== undefined;
      const e = Math.abs(into) < 90 ? 0 : ice ? 0.2 : 0.25;
      vx -= (1 + e) * into * nx;
      vy -= (1 + e) * into * ny;
      if (e > 0) {
        event = "bounce";
      }
    }
    grounded = Math.abs(into) < 90;
    if (grounded) {
      const ice = nearest(obstacles, x, "ice") !== undefined;
      vx *= Math.max(0, 1 - (ice ? 0.3 : GROUND_DRAG) * dt);
      // Downhill speeds it up, uphill slows it down.
      vx -= GRAVITY * slope * 0.3 * dt;
    }
  }
  for (const o of obstacles) {
    if (used.includes(o.id)) {
      continue;
    }
    const along = Math.abs(x - o.x);
    const low = y - RADIUS <= terrainY(o.x) + 40;
    if (o.kind === "mushroom" && along < 32 && y - RADIUS <= terrainY(o.x) + 34 && vy <= 0) {
      vy = Math.min(MUSHROOM_MAX, Math.max(MUSHROOM_MIN, -vy * 0.7 + 160));
      vx *= 1.02;
      used.push(o.id);
      event = "mushroom";
    } else if ((o.kind === "hive" || o.kind === "thorns") && along < 30 && low) {
      vx *= o.kind === "hive" ? 0.5 : 0.4;
      vy = Math.min(vy, 0) * 0.3;
      used.push(o.id);
      event = o.kind;
    } else if (o.kind === "mammoth" && along < o.width / 2 && y - RADIUS <= terrainY(o.x) + 74) {
      vy = 420;
      vx = Math.max(vx, 0) + 90;
      used.push(o.id);
      event = "mammoth";
    }
  }
  const turn = c.turn + (vx / RADIUS) * dt;
  const speed = Math.hypot(vx, vy);
  const stillFor = grounded && speed < 25 ? c.stillFor + dt : 0;
  const age = c.age + dt;
  return {
    x,
    y,
    vx,
    vy,
    turn,
    grounded,
    stillFor,
    age,
    used,
    furthest: Math.max(c.furthest, x),
    done: stillFor > 0.6 || age > MAX_AGE || metresOf(Math.max(c.furthest, x)) >= MAX_METRES,
    event,
  };
}

/** Flies the cabbage to its end with fixed steps; for tests and previews. */
export function flightOf(angleT: number, powerT: number): Creature {
  let c = hitCreature(angleT, powerT);
  const dt = 1 / 120;
  for (let i = 0; i < 120 * (MAX_AGE + 1) && !c.done; i += 1) {
    c = stepCreature(c, dt, obstaclesBetween(c.x - 60, c.x + 60));
  }
  return c;
}
