// The picture of the hidden mini-game, drawn on a canvas in simple flat
// shapes: a snowy hill country under a cold sky, Mal with the mallet, and
// the grumpy cabbage. Everything here is drawing; the rules are in
// `hammer-game-physics.ts`.

import {
  CLIFF_X,
  type Creature,
  type Obstacle,
  PLATEAU,
  RADIUS,
  START_X,
  terrainY,
} from "./hammer-game-physics";
import type { MalletColours } from "./mallet-skin";

/** The size of the picture in its own units; the canvas scales it. */
export const WIDTH = 960;
export const HEIGHT = 540;
/** Where the height 0 of the world is, from the picture's top. */
const BASE = HEIGHT - 70;

/** Where Mal stands, in the world. */
export const MAL_X = 142;

/** One speck of snow or a puff when something happens. */
export interface Speck {
  x: number;
  y: number;
  vx: number;
  vy: number;
  life: number;
  total: number;
  size: number;
  colour: string;
}

/** The camera: how far the world is moved left and down. */
export interface Camera {
  x: number;
  y: number;
}

/** What is drawn in one frame. */
export interface Scene {
  camera: Camera;
  /** Seconds since the game began, for what moves by itself. */
  time: number;
  motion: boolean;
  colours: MalletColours;
  creature: Creature;
  obstacles: readonly Obstacle[];
  /** Mal's mallet, in degrees from upright, clockwise. */
  swing: number;
  /** The launch angle to show as a guide, or null. */
  guide: number | null;
  specks: readonly Speck[];
  snow: readonly Speck[];
}

const screenX = (camera: Camera, x: number) => x - camera.x;
const screenY = (camera: Camera, y: number) => BASE - (y - camera.y);

function hash(n: number): number {
  const s = Math.sin(n * 127.1 + 311.7) * 43758.5453;
  return s - Math.floor(s);
}

function sky(ctx: CanvasRenderingContext2D, scene: Scene): void {
  const gradient = ctx.createLinearGradient(0, 0, 0, HEIGHT);
  gradient.addColorStop(0, "#0e2f52");
  gradient.addColorStop(0.55, "#5d8fb6");
  gradient.addColorStop(1, "#d8ecf6");
  ctx.fillStyle = gradient;
  ctx.fillRect(0, 0, WIDTH, HEIGHT);
  // A slow green-blue aurora.
  ctx.save();
  ctx.globalAlpha = 0.16;
  ctx.fillStyle = "#4df0b0";
  ctx.beginPath();
  const drift = scene.motion ? scene.time * 0.25 : 0;
  ctx.moveTo(0, 40);
  for (let x = 0; x <= WIDTH; x += 24) {
    ctx.lineTo(x, 70 + Math.sin(x / 130 + drift) * 22 + Math.sin(x / 47 - drift * 2) * 6);
  }
  for (let x = WIDTH; x >= 0; x -= 24) {
    ctx.lineTo(x, 150 + Math.sin(x / 90 + drift * 1.3) * 26);
  }
  ctx.closePath();
  ctx.fill();
  ctx.restore();
  // The low sun.
  ctx.fillStyle = "rgb(255 236 200 / 70%)";
  ctx.beginPath();
  ctx.arc(760, 300, 38, 0, Math.PI * 2);
  ctx.fill();
}

function mountains(
  ctx: CanvasRenderingContext2D,
  scene: Scene,
  parallax: number,
  base: number,
  height: number,
  colour: string,
  snowColour: string,
  seed: number,
): void {
  const offset = scene.camera.x * parallax;
  ctx.fillStyle = colour;
  ctx.beginPath();
  ctx.moveTo(0, HEIGHT);
  const peak = (x: number) => {
    const wx = x + offset;
    return (
      base -
      height *
        (0.55 + 0.45 * Math.sin(wx / (210 + seed * 20) + seed)) *
        (0.7 + 0.3 * Math.sin(wx / 83 + seed * 2))
    );
  };
  for (let x = 0; x <= WIDTH + 12; x += 12) {
    ctx.lineTo(x, peak(x));
  }
  ctx.lineTo(WIDTH + 12, HEIGHT);
  ctx.closePath();
  ctx.fill();
  // Snow on the highest parts.
  ctx.fillStyle = snowColour;
  for (let x = 0; x <= WIDTH; x += 12) {
    const top = peak(x);
    if (top < base - height * 0.72) {
      ctx.fillRect(x, top, 12, 6 + (base - height * 0.72 - top) * 0.5);
    }
  }
}

function pines(ctx: CanvasRenderingContext2D, scene: Scene): void {
  const offset = scene.camera.x * 0.55;
  const first = Math.floor(offset / 64) - 1;
  for (let i = first; i < first + WIDTH / 64 + 3; i += 1) {
    if (hash(i + 3) < 0.35) {
      continue;
    }
    const x = i * 64 + hash(i) * 40 - offset;
    const base = HEIGHT - 120 + Math.sin((i * 64) / 150) * 16;
    const size = 34 + hash(i + 9) * 34;
    ctx.fillStyle = "#2c5a60";
    for (let tier = 0; tier < 3; tier += 1) {
      const y = base - tier * size * 0.32;
      const half = size * (0.42 - tier * 0.1);
      ctx.beginPath();
      ctx.moveTo(x - half, y);
      ctx.lineTo(x + half, y);
      ctx.lineTo(x, y - size * 0.5);
      ctx.closePath();
      ctx.fill();
    }
    ctx.fillStyle = "#e9f4f8";
    ctx.beginPath();
    ctx.moveTo(x - size * 0.12, base - size * 0.66);
    ctx.lineTo(x + size * 0.12, base - size * 0.66);
    ctx.lineTo(x, base - size * 0.92);
    ctx.closePath();
    ctx.fill();
  }
}

function terrain(ctx: CanvasRenderingContext2D, scene: Scene): void {
  const { camera } = scene;
  const gradient = ctx.createLinearGradient(0, 0, 0, HEIGHT);
  gradient.addColorStop(0, "#f8fcfe");
  gradient.addColorStop(1, "#bcd6e6");
  ctx.fillStyle = gradient;
  ctx.beginPath();
  ctx.moveTo(0, HEIGHT);
  for (let x = 0; x <= WIDTH + 6; x += 6) {
    ctx.lineTo(x, screenY(camera, terrainY(x + camera.x)));
  }
  ctx.lineTo(WIDTH + 6, HEIGHT);
  ctx.closePath();
  ctx.fill();
  // A blue shade under the snow's edge, so that the cliff has a face.
  ctx.strokeStyle = "#9cc3da";
  ctx.lineWidth = 10;
  ctx.beginPath();
  for (let x = 0; x <= WIDTH + 6; x += 6) {
    const y = screenY(camera, terrainY(x + camera.x)) + 9;
    if (x === 0) {
      ctx.moveTo(x, y);
    } else {
      ctx.lineTo(x, y);
    }
  }
  ctx.stroke();
  ctx.strokeStyle = "#ffffff";
  ctx.lineWidth = 6;
  ctx.beginPath();
  for (let x = 0; x <= WIDTH + 6; x += 6) {
    const y = screenY(camera, terrainY(x + camera.x));
    if (x === 0) {
      ctx.moveTo(x, y);
    } else {
      ctx.lineTo(x, y);
    }
  }
  ctx.stroke();
}

function ice(ctx: CanvasRenderingContext2D, scene: Scene, o: Obstacle): void {
  const { camera } = scene;
  const from = o.x - o.width / 2;
  ctx.strokeStyle = "#8fe3f5";
  ctx.lineWidth = 8;
  ctx.lineCap = "round";
  ctx.beginPath();
  for (let x = from; x <= o.x + o.width / 2; x += 6) {
    const y = screenY(camera, terrainY(x)) - 1;
    if (x === from) {
      ctx.moveTo(screenX(camera, x), y);
    } else {
      ctx.lineTo(screenX(camera, x), y);
    }
  }
  ctx.stroke();
  ctx.strokeStyle = "#ffffff";
  ctx.lineWidth = 2;
  ctx.beginPath();
  for (let x = from + 8; x <= o.x + o.width / 2 - 8; x += 6) {
    const y = screenY(camera, terrainY(x)) - 3;
    if (x === from + 8) {
      ctx.moveTo(screenX(camera, x), y);
    } else {
      ctx.lineTo(screenX(camera, x), y);
    }
  }
  ctx.stroke();
  ctx.lineCap = "butt";
}

function mushroom(ctx: CanvasRenderingContext2D, x: number, y: number, squashed: boolean): void {
  const squash = squashed ? 0.7 : 1;
  ctx.fillStyle = "#f1e3c8";
  ctx.fillRect(x - 5, y - 16 * squash, 10, 16 * squash);
  ctx.fillStyle = "#d8402f";
  ctx.beginPath();
  ctx.ellipse(x, y - 16 * squash, 26, 20 * squash, 0, Math.PI, 0);
  ctx.closePath();
  ctx.fill();
  ctx.fillStyle = "#ffffff";
  for (const [dx, dy, r] of [
    [-12, -8, 4],
    [4, -13, 5],
    [14, -6, 3.5],
  ] as const) {
    ctx.beginPath();
    ctx.arc(x + dx, y - 16 * squash + dy * squash, r, 0, Math.PI * 2);
    ctx.fill();
  }
}

function hive(ctx: CanvasRenderingContext2D, scene: Scene, x: number, y: number): void {
  ctx.fillStyle = "#d9a441";
  for (let tier = 0; tier < 4; tier += 1) {
    ctx.beginPath();
    ctx.ellipse(x, y - tier * 9, 24 - tier * 4, 11 - tier, 0, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = "#a9782a";
    ctx.lineWidth = 2;
    ctx.stroke();
  }
  ctx.fillStyle = "#3a2a14";
  ctx.beginPath();
  ctx.ellipse(x, y - 8, 6, 5, 0, 0, Math.PI * 2);
  ctx.fill();
  // The bees.
  for (let i = 0; i < 3; i += 1) {
    const t = scene.motion ? scene.time * 3 + i * 2.1 : i * 2.1;
    const bx = x + Math.cos(t) * (22 + i * 6);
    const by = y - 44 + Math.sin(t * 1.3) * 10 - i * 4;
    ctx.fillStyle = "#ffcf24";
    ctx.beginPath();
    ctx.ellipse(bx, by, 4.5, 3.2, 0, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillStyle = "#2b2113";
    ctx.fillRect(bx - 1, by - 3, 2, 6);
  }
}

function thorns(ctx: CanvasRenderingContext2D, x: number, y: number): void {
  ctx.fillStyle = "#4a3552";
  ctx.beginPath();
  ctx.ellipse(x, y - 14, 25, 15, 0, Math.PI, 0);
  ctx.closePath();
  ctx.fill();
  ctx.strokeStyle = "#2d1f33";
  ctx.lineWidth = 3;
  for (let i = -4; i <= 4; i += 1) {
    const angle = -Math.PI / 2 + i * 0.32;
    const sx = x + Math.cos(angle) * 20;
    const sy = y - 14 + Math.sin(angle) * 14;
    ctx.beginPath();
    ctx.moveTo(sx, sy);
    ctx.lineTo(sx + Math.cos(angle) * 11, sy + Math.sin(angle) * 11);
    ctx.stroke();
  }
}

function mammoth(
  ctx: CanvasRenderingContext2D,
  scene: Scene,
  x: number,
  y: number,
  used: boolean,
): void {
  // A shaggy brown hill with a face; its trunk waves when it has flung something.
  ctx.fillStyle = "#7a5640";
  ctx.beginPath();
  ctx.ellipse(x, y, 78, 62, 0, Math.PI, 0);
  ctx.closePath();
  ctx.fill();
  ctx.strokeStyle = "#5e3f2d";
  ctx.lineWidth = 3;
  for (let i = -6; i <= 6; i += 1) {
    const fx = x + i * 11;
    ctx.beginPath();
    ctx.moveTo(fx, y - 8);
    ctx.lineTo(fx - 3, y + 2);
    ctx.stroke();
  }
  // Face, on the right where it looks at the way ahead.
  ctx.fillStyle = "#ffffff";
  ctx.beginPath();
  ctx.arc(x + 42, y - 36, 7, 0, Math.PI * 2);
  ctx.fill();
  ctx.fillStyle = "#2b1d14";
  ctx.beginPath();
  ctx.arc(x + 44, y - 36, 3.5, 0, Math.PI * 2);
  ctx.fill();
  const wave = scene.motion ? Math.sin(scene.time * (used ? 9 : 2)) * (used ? 14 : 4) : 0;
  ctx.strokeStyle = "#7a5640";
  ctx.lineWidth = 12;
  ctx.lineCap = "round";
  ctx.beginPath();
  ctx.moveTo(x + 62, y - 30);
  ctx.quadraticCurveTo(x + 86, y - 20 + wave, x + 84, y - 52 + wave);
  ctx.stroke();
  ctx.strokeStyle = "#f6efe0";
  ctx.lineWidth = 5;
  ctx.beginPath();
  ctx.moveTo(x + 52, y - 22);
  ctx.quadraticCurveTo(x + 64, y - 6, x + 80, y - 10);
  ctx.stroke();
  ctx.lineCap = "butt";
}

function obstacle(ctx: CanvasRenderingContext2D, scene: Scene, o: Obstacle): void {
  const { camera } = scene;
  const x = screenX(camera, o.x);
  if (x < -120 || x > WIDTH + 120) {
    return;
  }
  const y = screenY(camera, terrainY(o.x)) + 3;
  const used = scene.creature.used.includes(o.id);
  switch (o.kind) {
    case "ice":
      ice(ctx, scene, o);
      break;
    case "mushroom":
      mushroom(ctx, x, y, used);
      break;
    case "hive":
      hive(ctx, scene, x, y);
      break;
    case "thorns":
      thorns(ctx, x, y);
      break;
    case "mammoth":
      mammoth(ctx, scene, x, y, used);
      break;
  }
}

/** The cabbage: round and green, with layered leaves and a grumpy face. */
export function drawCabbage(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  turn: number,
): void {
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(turn);
  ctx.fillStyle = "#8ccf5f";
  ctx.beginPath();
  ctx.arc(0, 0, RADIUS, 0, Math.PI * 2);
  ctx.fill();
  ctx.strokeStyle = "#4c8f35";
  ctx.lineWidth = 2;
  ctx.stroke();
  // The leaves wrap around it.
  ctx.beginPath();
  ctx.arc(-RADIUS * 0.35, RADIUS * 0.1, RADIUS * 0.8, -1.3, 1.3);
  ctx.stroke();
  ctx.beginPath();
  ctx.arc(RADIUS * 0.4, -RADIUS * 0.1, RADIUS * 0.7, 1.8, 4.4);
  ctx.stroke();
  ctx.restore();
  // The grumpy face does not turn with it.
  ctx.fillStyle = "#ffffff";
  for (const dx of [-6, 6]) {
    ctx.beginPath();
    ctx.arc(x + dx, y - 2, 4, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.fillStyle = "#1c2b17";
  for (const dx of [-5, 7]) {
    ctx.beginPath();
    ctx.arc(x + dx, y - 1.5, 1.8, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.strokeStyle = "#1c2b17";
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.moveTo(x - 11, y - 10);
  ctx.lineTo(x - 2, y - 6);
  ctx.moveTo(x + 11, y - 10);
  ctx.lineTo(x + 2, y - 6);
  ctx.moveTo(x - 5, y + 9);
  ctx.quadraticCurveTo(x, y + 5, x + 5, y + 9);
  ctx.stroke();
}

const HANDLE_PATH = "M -17,80 L 17,80 L 24.99,321.17 A 25 25 0 1 1 -24.99,321.17 Z";
const HEAD_PATH = "M -122,-56 H 122 A 170 170 0 0 1 122,56 H -122 A 170 170 0 0 1 -122,-56 Z";
let shapes: { handle: Path2D; head: Path2D } | null = null;

/** The mallet's shapes, made when first drawn (a window without a canvas has no `Path2D`). */
function malletShapes(): { handle: Path2D; head: Path2D } {
  shapes ??= { handle: new Path2D(HANDLE_PATH), head: new Path2D(HEAD_PATH) };
  return shapes;
}

/** Mal: the logo's mallet with a face, standing on the handle's end and swinging from it. */
function mal(ctx: CanvasRenderingContext2D, scene: Scene): void {
  const { camera, colours } = scene;
  const x = screenX(camera, MAL_X);
  const y = screenY(camera, PLATEAU) + 4;
  const scale = 0.3;
  const { handle, head } = malletShapes();
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate((scene.swing * Math.PI) / 180);
  ctx.scale(scale, scale);
  ctx.translate(0, -346);
  ctx.fillStyle = colours.handle;
  ctx.fill(handle);
  ctx.fillStyle = colours.handleShade;
  ctx.beginPath();
  ctx.moveTo(5, 80);
  ctx.lineTo(17, 80);
  ctx.lineTo(24.9, 321);
  ctx.lineTo(9, 321);
  ctx.closePath();
  ctx.fill();
  ctx.fillStyle = colours.head;
  ctx.fill(head);
  ctx.save();
  ctx.clip(head);
  ctx.fillStyle = colours.band;
  ctx.fillRect(-92, -60, 16, 120);
  ctx.fillRect(76, -60, 16, 120);
  ctx.fillStyle = colours.headShade;
  ctx.beginPath();
  ctx.arc(0, -606, 600, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();
  // The face, on the broad side of the head.
  ctx.fillStyle = "#ffffff";
  for (const dx of [-42, 42]) {
    ctx.beginPath();
    ctx.arc(dx, -4, 20, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.fillStyle = "#1c2b2f";
  for (const dx of [-36, 48]) {
    ctx.beginPath();
    ctx.arc(dx, -2, 9, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.strokeStyle = "#1c2b2f";
  ctx.lineWidth = 7;
  ctx.beginPath();
  ctx.moveTo(-18, 30);
  ctx.quadraticCurveTo(0, 42, 18, 30);
  ctx.stroke();
  ctx.restore();
}

/** The arrow that shows the launch angle while it is chosen. */
function guide(ctx: CanvasRenderingContext2D, scene: Scene, degrees: number): void {
  const { camera } = scene;
  const x = screenX(camera, START_X);
  const y = screenY(camera, terrainY(START_X) + RADIUS);
  const angle = (degrees * Math.PI) / 180;
  ctx.save();
  ctx.strokeStyle = "rgb(255 255 255 / 85%)";
  ctx.fillStyle = "rgb(255 255 255 / 85%)";
  ctx.lineWidth = 3;
  ctx.setLineDash([4, 7]);
  ctx.beginPath();
  ctx.moveTo(x, y);
  ctx.lineTo(x + Math.cos(angle) * 110, y - Math.sin(angle) * 110);
  ctx.stroke();
  ctx.setLineDash([]);
  ctx.beginPath();
  ctx.arc(x + Math.cos(angle) * 110, y - Math.sin(angle) * 110, 6, 0, Math.PI * 2);
  ctx.fill();
  ctx.font = "700 14px system-ui, sans-serif";
  ctx.fillText(`${Math.round(degrees)}°`, x + 52, y - 8);
  ctx.restore();
}

/** Draws the whole scene. */
export function drawScene(ctx: CanvasRenderingContext2D, scene: Scene): void {
  sky(ctx, scene);
  mountains(ctx, scene, 0.1, 330, 170, "#9ebbd2", "#f2f8fb", 1);
  mountains(ctx, scene, 0.25, 385, 120, "#7ea2bd", "#e6f1f7", 2.3);
  pines(ctx, scene);
  for (const flake of scene.snow) {
    ctx.fillStyle = "rgb(255 255 255 / 80%)";
    ctx.beginPath();
    ctx.arc(flake.x, flake.y, flake.size, 0, Math.PI * 2);
    ctx.fill();
  }
  terrain(ctx, scene);
  for (const o of scene.obstacles) {
    obstacle(ctx, scene, o);
  }
  // A sign at the cliff's edge.
  const edge = screenX(scene.camera, CLIFF_X - 14);
  if (edge > -40 && edge < WIDTH + 40) {
    const y = screenY(scene.camera, PLATEAU) + 3;
    ctx.fillStyle = "#6b4a2f";
    ctx.fillRect(edge - 2, y - 34, 4, 34);
    ctx.fillStyle = "#c98b4d";
    ctx.fillRect(edge - 20, y - 44, 40, 18);
    ctx.fillStyle = "#6b4a2f";
    ctx.fillRect(edge - 12, y - 37, 24, 3);
    ctx.fillRect(edge - 12, y - 31, 16, 3);
  }
  mal(ctx, scene);
  if (scene.guide !== null) {
    guide(ctx, scene, scene.guide);
  }
  const c = scene.creature;
  drawCabbage(ctx, screenX(scene.camera, c.x), screenY(scene.camera, c.y), c.turn);
  for (const speck of scene.specks) {
    ctx.globalAlpha = Math.max(0, speck.life / speck.total);
    ctx.fillStyle = speck.colour;
    ctx.beginPath();
    ctx.arc(
      screenX(scene.camera, speck.x),
      screenY(scene.camera, speck.y),
      speck.size,
      0,
      Math.PI * 2,
    );
    ctx.fill();
  }
  ctx.globalAlpha = 1;
}

/** The gauge of the swing's power, at the foot of the picture. */
export function drawPower(ctx: CanvasRenderingContext2D, t: number, locked: boolean): void {
  const w = 280;
  const h = 16;
  const x = (WIDTH - w) / 2;
  const y = HEIGHT - 34;
  ctx.fillStyle = "rgb(10 30 45 / 60%)";
  ctx.beginPath();
  ctx.roundRect(x - 4, y - 4, w + 8, h + 8, 10);
  ctx.fill();
  const gradient = ctx.createLinearGradient(x, 0, x + w, 0);
  gradient.addColorStop(0, "#2ec4b6");
  gradient.addColorStop(0.6, "#ffa62b");
  gradient.addColorStop(1, "#ff5a36");
  ctx.fillStyle = gradient;
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, 8);
  ctx.fill();
  ctx.fillStyle = locked ? "#ffffff" : "#12262c";
  ctx.fillRect(x + t * w - 3, y - 6, 6, h + 12);
}
