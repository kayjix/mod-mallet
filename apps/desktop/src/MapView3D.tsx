import {
  Fragment,
  type MouseEvent,
  type PointerEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useSession } from "./Actions";
import {
  type ActionHit,
  actionAt,
  asAreaObject,
  paintActionPlaces,
  useActionIconsShown,
} from "./action-places";
import { AreaLayer, isFlora, LOOK, type Look, objectKey, type PartTools } from "./area-layer";
import { reliefBarTools } from "./bar-tools";
import { withCarried } from "./carried-paths";
import { characterObject } from "./carry-things.ts";
import { type CharacterHit, characterUnder, paintCharacters } from "./character-signs";
import { EditTargetSwitch, usePathEditing, withPieces } from "./edit-target";
import { useFlight, useFlightButton } from "./flight";
import { hitAlongRay } from "./fly-camera";
import type { AreaObject, AreaObjects } from "./generated/area-objects";
import type {
  MapMarker,
  MapSpot,
  MapTerrain,
  MapWorld,
  ObjectRef,
} from "./generated/rendered-report";
import {
  colour,
  lookAt,
  type Mat4,
  multiply,
  perspective,
  program,
  project,
  type Vec3,
} from "./gl";
import {
  type GroundSide,
  isBelowSurface,
  TOP_ONLY,
  UNDERSIDE_ALPHA,
  UNDERSIDE_ONLY,
} from "./ground-sides";
import { bandSlice, clampLower, clampMetres, cutSpan, heightRangeOf, pickBand } from "./height-cut";
import {
  type BarTools,
  HeightCutSlider,
  HeightCutTool,
  useHeightCutOn,
} from "./height-cut-controls";
import { IncompleteChip } from "./incomplete-chip";
import { incompleteTexts } from "./incomplete-texts";
import { InfoTip } from "./info-tip";
import { LoadingMallet } from "./LoadingMallet";
import { holesBuffer, MAX_HOLES } from "./land-cover";
import { LandLayer } from "./land-layer";
import { registerLocator } from "./locate";
import { edgePointer, framing, LOCATE_MS, paintEdgePointer } from "./locate-frame";
import { LodLayer } from "./lod-layer";
import {
  CELL,
  contentBounds,
  drawLabels,
  isMajor,
  type Label,
  type Picked,
  type Picture,
  readLand,
  samePick,
  shapeOf,
  spotPosition,
} from "./map-places";
import { flightShare, reducedMotion } from "./motion";
import {
  MovePanel,
  RecordedNote,
  SelectionTools,
  useMoveMode,
  useViewKeys,
  useViewSelection,
} from "./move-mode";
import { type Move, moveKeysOf, moveOf } from "./moves";
import { writesObjects, writesPlaces } from "./names-mode";
import { CardExtras, ObjectCardHead } from "./object-card";
import { objectOverOnPin } from "./object-over";
import { useObjectTools } from "./object-tools";
import { matchKey, pinsOf, spotKey } from "./patch";
import { edgeShareOnScreen, rayAt } from "./path-picking";
import { movesDrawn } from "./paths-game-view";
import { PathsLayer, type PathsOverlay } from "./paths-layer";
import { drawPin, PIN_COLOUR } from "./pins";
import { cellAt } from "./place-file";
import { usePointerTip } from "./pointer-tip";
import { RealTops } from "./real-tops";
import { watchView } from "./render-stats";
import { RestoreObject } from "./restore-object";
import { type Restore, restoresOf } from "./restores";
import { paintRoutes } from "./routes-view";
import { groundAt, pickHowOf } from "./selection";
import { ToggleChip } from "./ui/kit";
import { useViewFoot } from "./view-foot";
import { gapCount, NO_GAPS, type ViewGap, type ViewGaps, withGap } from "./view-gaps";
import { useExtraViewTools, useToolControl, useViewPaths } from "./view-tool-control";
import {
  ActionsTool,
  CameraTools,
  MarkingsTool,
  NamesTool,
  TreesTool,
  useMarkings,
  useNamesMode,
  useTreesShown,
} from "./view-tools";
import { ViewToolbar, WandTool } from "./wand";
import { WhatIsHere } from "./what-is-here";

interface MapView3DProps {
  world: MapWorld;
  terrain: MapTerrain;
  picture: Picture | null;
  owner: number;
  /** Whether the cells with objects of mods are tinted. */
  showCells: boolean;
  markers: MapMarker[];
  spots: MapSpot[];
  picked: Picked | null;
  hover: Picked | null;
  onPick: (picked: Picked | null) => void;
  onHover: (hover: Picked | null) => void;
  /** The objects of the collision looked at, by {@link objectKey}: drawn lit up. */
  focus?: Set<string>;
  /** The objects the patch would hide, by {@link objectKey}: drawn as ghosts. */
  hidden?: Set<string>;
  /**
   * The versions taken back that the view draws (ADR 0117), while one is
   * previewed; the decided ones where not given.
   */
  restores?: ReadonlyMap<string, { object: ObjectRef; restore: Restore }> | null;
  /** More for the card of a picked object, such as what to do with it. */
  objectExtra?: (object: AreaObject, tools: PartTools) => ReactNode;
  /** Told about each object picked in the view, or none. */
  onObject?: (object: AreaObject | null) => void;
  /** Shown over the relief. */
  children?: ReactNode;
  /** More tools for the bar along the top of the view, after the magic wand. */
  tools?: BarTools;
  /** How far from a picked collision the camera comes, in cells. */
  spotDistance?: number;
  /**
   * Shows the objects as the game would: nothing tinted, and what is
   * hidden left out rather than drawn as a ghost.
   */
  plain?: boolean;
  /** What the markings mean here, beside their switch; a general sentence where none. */
  markingsLegend?: ReactNode;
  /** Told about the objects of each area once they are read. */
  onArea?: (area: AreaObjects | null) => void;
  /**
   * Told about the layer of objects the view draws, once it is made, and
   * null when it goes: to measure the structures of what it shows.
   */
  onLayer?: (layer: AreaLayer | null) => void;
  /**
   * Draws more over the relief after everything else, such as the ways
   * characters take (ADR 0059). `toScreen` gives where a point in game
   * units shows, or `null` where it does not.
   */
  paint?: (
    context: CanvasRenderingContext2D,
    toScreen: (point: [number, number, number]) => { x: number; y: number } | null,
  ) => void;
  /** The repair of paths to show over the view (ADR 0058), if any. */
  paths?: PathsOverlay | null;
  /** Moves drawn over the decided ones without being recorded, by object key: a variant being looked at. */
  previewMoves?: ReadonlyMap<string, Move> | null;
  /** The game's own picture: no move being made is drawn, nor the paths it carries. */
  carriedUndone?: boolean;
}

const NO_KEYS = new Set<string>();

/**
 * Where the camera is: it looks at `target` (in cells, height in cells as
 * drawn) from `distance` cells away, turned by `yaw` from north and
 * raised by `pitch` above the horizon.
 */
interface Camera {
  target: Vec3;
  distance: number;
  yaw: number;
  pitch: number;
}

const FIELD_OF_VIEW = (45 * Math.PI) / 180;
/** The camera may go below the horizon: from there it looks up at the land and the water. */
const MIN_PITCH = -1.4;
const MAX_PITCH = 1.55;
/**
 * The camera's distance after zooming by `factor`, held to the nearest and
 * the farthest the wheel allows, for the wheel and the buttons alike.
 */
export function zoomedDistance(
  distance: number,
  factor: number,
  columns: number,
  rows: number,
): number {
  const limit = Math.max(columns, rows) * 2.5;
  return Math.min(limit, Math.max(MIN_DISTANCE, distance * factor));
}

/** How tall a pin stands, in cells. */
const PIN = 0.9;
/** How close to a pin a click has to land, in pixels. */
const HIT = 11;
/**
 * The least height of the view, in pixels: where panels above it take much
 * of a small window, it shrinks this far rather than leave the window.
 */
const LEAST_HEIGHT = 280;

/**
 * The height from the top of `element` to the foot of the page's content
 * area: the page never scrolls, so a view takes what the window leaves.
 */
export function roomBelow(element: HTMLElement): number {
  const content = element.closest(".content");
  const padding = content === null ? 0 : Number.parseFloat(getComputedStyle(content).paddingBottom);
  return Math.floor(
    window.innerHeight -
      element.getBoundingClientRect().top -
      (Number.isFinite(padding) ? padding : 0) -
      2,
  );
}
/** How close the camera has to be, in cells, for the objects themselves. */
const NEAR = 8;
/** How far around the point the objects are read, in cells: at least, and at most. */
const AREA = [1.5, 3] as const;
/** How long the camera rests before the objects around it are asked for, in milliseconds: the first time, and once a place is shown. */
const FIRST_AREA_WAIT = 150;
const AREA_WAIT = 450;
/** A world without level of detail is drawn from its whole land up to this many cells. */
const WHOLE_LAND_CELLS = 1024;
/** The height, in game units, the colours of the land span at least, so that a flat cave floor is not coloured like mountains. */
const MIN_COLOUR_SPAN = 8192;
/** How close the camera may come, in cells: a few metres. */
const MIN_DISTANCE = 0.04;

/** The land as triangles: positions, heights, kinds and indices. */
interface Mesh {
  columns: number;
  rows: number;
  /** East and north of each sample, in cells. */
  xy: Float32Array;
  /** Height of each sample, in game units. */
  heights: Float32Array;
  /** 0 where nothing is known, 1 water, 2 land, 3 the walls of the base. */
  kinds: Float32Array;
  /** The land's triangles first, then the walls'. */
  indices: Uint32Array;
  /** How many indices the land has, before the walls'. */
  landIndices: number;
  /** The normals of the walls' points, which do not change with the height. */
  wallNormals: Float32Array;
}

function buildMesh(terrain: MapTerrain): Mesh | null {
  const land = readLand(terrain);
  if (land === null || land.width < 2 || land.height < 2) {
    return null;
  }
  const columns = land.width;
  const rows = land.height;
  const north = terrain.south + terrain.rows;
  const xy = new Float32Array(columns * rows * 2);
  const heights = land.heights;
  const kinds = Float32Array.from(land.kinds);
  for (let row = 0; row < rows; row++) {
    for (let column = 0; column < columns; column++) {
      const index = row * columns + column;
      xy[index * 2] = terrain.west + (column + 0.5) / terrain.samples;
      xy[index * 2 + 1] = north - (row + 0.5) / terrain.samples;
    }
  }
  const ground = new Uint32Array((columns - 1) * (rows - 1) * 6);
  let at = 0;
  for (let row = 0; row < rows - 1; row++) {
    for (let column = 0; column < columns - 1; column++) {
      const a = row * columns + column;
      const b = a + 1;
      const c = a + columns;
      const d = c + 1;
      ground.set([a, c, b, b, c, d], at);
      at += 6;
    }
  }

  // The base: a wall along each side, from the edge of the land down to a
  // little below the lowest point, like a model on a plinth.
  const span = Math.max(1, terrain.highest - terrain.lowest);
  const floor = terrain.lowest - Math.max(span * 0.06, CELL);
  const sides: { samples: number[]; normal: [number, number] }[] = [
    { samples: range(columns, (column) => column), normal: [0, 1] },
    { samples: range(columns, (column) => (rows - 1) * columns + column), normal: [0, -1] },
    { samples: range(rows, (row) => row * columns), normal: [-1, 0] },
    { samples: range(rows, (row) => row * columns + columns - 1), normal: [1, 0] },
  ];
  const wallXy: number[] = [];
  const wallHeights: number[] = [];
  const wallNormals: number[] = [];
  const walls: number[] = [];
  let next = columns * rows;
  for (const side of sides) {
    side.samples.forEach((sample, index) => {
      for (const height of [heights[sample] ?? terrain.lowest, floor]) {
        wallXy.push(xy[sample * 2] ?? 0, xy[sample * 2 + 1] ?? 0);
        wallHeights.push(height);
        wallNormals.push(side.normal[0], side.normal[1], 0);
      }
      if (index > 0) {
        const [top, bottom] = [next + index * 2, next + index * 2 + 1];
        walls.push(top - 2, bottom - 2, top, top, bottom - 2, bottom);
      }
    });
    next += side.samples.length * 2;
  }
  const join = (a: Float32Array, b: number[]) => {
    const out = new Float32Array(a.length + b.length);
    out.set(a);
    out.set(b, a.length);
    return out;
  };
  return {
    columns,
    rows,
    xy: join(xy, wallXy),
    heights: join(heights, wallHeights),
    kinds: join(
      kinds,
      wallHeights.map(() => 3),
    ),
    indices: joinIndices(ground, walls),
    landIndices: ground.length,
    wallNormals: Float32Array.from(wallNormals),
  };
}

/** The land's triangles followed by the walls'. */
function joinIndices(ground: Uint32Array, walls: number[]): Uint32Array {
  const out = new Uint32Array(ground.length + walls.length);
  out.set(ground);
  out.set(walls, ground.length);
  return out;
}

/** The numbers `make(0)` to `make(count - 1)`. */
function range(count: number, make: (index: number) => number): number[] {
  return Array.from({ length: count }, (_, index) => make(index));
}

/**
 * The normal of each sample for heights raised `exaggeration` times,
 * followed by those of the walls.
 */
function normals(mesh: Mesh, samples: number, exaggeration: number): Float32Array {
  const { columns, rows, heights } = mesh;
  const out = new Float32Array(columns * rows * 3 + mesh.wallNormals.length);
  out.set(mesh.wallNormals, columns * rows * 3);
  const step = 2 / samples;
  const height = (column: number, row: number) =>
    ((heights[
      Math.min(rows - 1, Math.max(0, row)) * columns + Math.min(columns - 1, Math.max(0, column))
    ] ?? 0) /
      CELL) *
    exaggeration;
  for (let row = 0; row < rows; row++) {
    for (let column = 0; column < columns; column++) {
      // Rows run from north to south.
      const dx = (height(column + 1, row) - height(column - 1, row)) / step;
      const dy = (height(column, row - 1) - height(column, row + 1)) / step;
      const length = Math.hypot(dx, dy, 1);
      const index = (row * columns + column) * 3;
      out[index] = -dx / length;
      out[index + 1] = -dy / length;
      out[index + 2] = 1 / length;
    }
  }
  return out;
}

const TERRAIN_VERTEX = `#version 300 es
in vec2 a_xy;
in float a_height;
in float a_kind;
in vec3 a_normal;
uniform mat4 u_matrix;
uniform float u_exaggeration;
out vec2 v_xy;
out float v_share;
out float v_kind;
out vec3 v_normal;
uniform float u_lowest;
uniform float u_span;
void main() {
  v_xy = a_xy;
  v_share = clamp((a_height - u_lowest) / u_span, 0.0, 1.0);
  v_kind = a_kind;
  v_normal = a_normal;
  gl_Position = u_matrix * vec4(a_xy, a_height / ${CELL}.0 * u_exaggeration, 1.0);
}`;

const TERRAIN_FRAGMENT = `#version 300 es
precision highp float;
in vec2 v_xy;
in float v_share;
in float v_kind;
in vec3 v_normal;
uniform bool u_hasPicture;
uniform sampler2D u_picture;
uniform vec4 u_pictureRect;
uniform bool u_showCells;
uniform sampler2D u_cells;
uniform vec4 u_cellsRect;
uniform vec3 u_low;
uniform vec3 u_high;
uniform vec3 u_water;
uniform bool u_base;
uniform bool u_lod;
uniform sampler2D u_covered;
uniform vec4 u_fine;
uniform vec2 u_holes[32];
uniform int u_holeCount;
bool inHole(vec2 p) {
  vec2 cell = floor(p);
  for (int i = 0; i < 32; i++) {
    if (i >= u_holeCount) {
      break;
    }
    if (cell == u_holes[i]) {
      return true;
    }
  }
  return false;
}
// 0: both sides as they are; 1: only the top, seen from above; 2: only the underside, faintly (see ground-sides.ts).
uniform int u_side;
out vec4 colour;
vec2 within(vec4 rect) {
  return vec2((v_xy.x - rect.x) / rect.z, (rect.y + rect.w - v_xy.y) / rect.w);
}
void main() {
  if (v_kind < 0.5 && !u_base) {
    discard;
  }
  // The land and the water are one sheet; the walls of the base are drawn with the top only.
  if (v_kind < 2.5 && ((u_side == 1 && !gl_FrontFacing) || (u_side == 2 && gl_FrontFacing))) {
    discard;
  }
  if (v_kind > 2.5 && u_side == 2) {
    discard;
  }
  // Where the game's own level of detail is drawn, it shows the land.
  if (u_lod && v_kind < 2.5 && texture(u_covered, within(u_cellsRect)).r > 0.5) {
    discard;
  }
  // Where the game's own ground is drawn up close (ADR 0041), it shows the land.
  if (abs(v_kind - 1.0) > 0.5 && v_kind < 2.5 && all(greaterThan(v_xy, u_fine.xy)) && all(lessThan(v_xy, u_fine.zw)) && !inHole(v_xy)) {
    discard;
  }
  vec3 light = normalize(vec3(-0.6, 0.7, 1.1));
  float facing = max(dot(normalize(v_normal), light), 0.0);
  if (v_kind > 2.5) {
    // The walls of the base: a plain, darker earth.
    vec3 wall = mix(u_low, vec3(0.16, 0.15, 0.13), 0.65);
    colour = vec4(wall * (0.55 + 0.5 * abs(dot(normalize(v_normal), vec3(light.xy, 0.0)))), 1.0);
    return;
  }
  vec3 base;
  vec2 uv = within(u_pictureRect);
  bool onPicture = u_hasPicture && uv.x >= 0.0 && uv.y >= 0.0 && uv.x <= 1.0 && uv.y <= 1.0;
  if (onPicture) {
    base = texture(u_picture, uv).rgb;
    // The picture shows the ground under the water.
    if (v_kind < 1.5) {
      base = mix(base, u_water, 0.65);
    }
  } else if (v_kind < 0.5) {
    base = mix(u_low, vec3(0.2), 0.5);
  } else if (v_kind < 1.5) {
    base = u_water;
  } else {
    base = mix(u_low, u_high, v_share);
  }
  float lit = v_kind < 1.5 ? 1.0 : 0.5 + 0.62 * facing;
  vec3 shaded = base * lit;
  if (u_showCells) {
    vec4 cell = texture(u_cells, within(u_cellsRect));
    shaded = mix(shaded, cell.rgb, cell.a);
  }
  colour = vec4(shaded, u_side == 2 ? (v_kind < 1.5 ? ${UNDERSIDE_ALPHA.water.toFixed(2)} : ${UNDERSIDE_ALPHA.land.toFixed(2)}) : 1.0);
}`;

const PIN_VERTEX = `#version 300 es
in vec3 a_position;
in float a_lift;
in vec3 a_colour;
in vec2 a_style;
in float a_size;
uniform mat4 u_matrix;
uniform float u_exaggeration;
uniform float u_pin;
out vec3 v_colour;
out vec2 v_style;
void main() {
  v_colour = a_colour;
  v_style = a_style;
  vec3 at = vec3(a_position.xy, a_position.z / ${CELL}.0 * u_exaggeration + a_lift * u_pin);
  gl_Position = u_matrix * vec4(at, 1.0);
  gl_PointSize = a_size;
}`;

const PIN_FRAGMENT = `#version 300 es
precision highp float;
in vec3 v_colour;
in vec2 v_style;
uniform bool u_points;
uniform vec3 u_edge;
out vec4 colour;
void main() {
  if (!u_points) {
    colour = vec4(v_colour * 0.8, 0.9);
    return;
  }
  vec2 p = gl_PointCoord * 2.0 - 1.0;
  float shape = v_style.x;
  float inside;
  float edge;
  if (shape < 0.5) {
    float d = max(abs(p.x), abs(p.y));
    inside = step(d, 0.8);
    edge = step(0.6, d);
  } else if (shape < 1.5) {
    // A triangle pointing up, apex at y = -0.9, base at y = 0.75; y grows
    // downwards in point space.
    float d = max(abs(p.x) - 0.6 * (p.y + 0.9), p.y - 0.75);
    inside = step(d, 0.0);
    edge = step(-0.18, d);
  } else {
    float d = length(p);
    inside = step(d, 0.85);
    edge = step(0.62, d);
  }
  if (inside < 0.5) {
    discard;
  }
  bool hollow = v_style.y > 0.5;
  if (hollow && edge < 0.5) {
    discard;
  }
  vec3 tint = hollow ? v_colour : mix(v_colour, u_edge, edge);
  colour = vec4(tint, 1.0);
}`;

/** The resources of one WebGL context. */
interface Scene {
  gl: WebGL2RenderingContext;
  /** One pixel per cell: where the game's level of detail is drawn. */
  covered: WebGLTexture;
  terrain: WebGLProgram;
  pins: WebGLProgram;
  terrainVao: WebGLVertexArrayObject;
  normalBuffer: WebGLBuffer;
  indexCount: number;
  landIndices: number;
  picture: WebGLTexture | null;
  cells: WebGLTexture;
  pinVao: WebGLVertexArrayObject;
  pinBuffer: WebGLBuffer;
  pinCount: number;
  headVao: WebGLVertexArrayObject;
  headBuffer: WebGLBuffer;
  headCount: number;
}

/** One pin: what it stands for, where, and how it looks. */
interface Pin {
  picked: Picked;
  position: Vec3;
  colour: Vec3;
  shape: number;
  hollow: boolean;
  size: number;
  label: string;
  major: boolean;
}

/** The floats per pin vertex: position 3, lift 1, colour 3, style 2, size 1. */
const STRIDE = 10;

/**
 * A worldspace as a relief in 3D: the land from the report's heights, with
 * the game's terrain picture over it where there is one, the cells of mods
 * tinted, and places and collisions standing on it as pins (ADR 0031).
 */
export function MapView3D({
  world,
  terrain,
  picture,
  owner,
  showCells,
  markers,
  spots,
  picked,
  hover,
  onPick,
  onHover,
  focus = NO_KEYS,
  hidden = NO_KEYS,
  restores = null,
  objectExtra,
  onObject,
  children,
  tools,
  spotDistance = NEAR * 0.7,
  plain: plainGiven,
  markingsLegend,
  onArea,
  onLayer,
  paint,
  paths = null,
  previewMoves = null,
  carriedUndone = false,
}: MapView3DProps) {
  const footRef = useViewFoot();
  const { t, api, patchChoices, scannedAt, lang } = useSession();
  // The spots pinned to solve later, read while drawing.
  const pinsNow = useRef<Set<string>>(new Set());
  pinsNow.current = pinsOf(patchChoices);
  // The choices, for a layer of objects made later (moves, ADR 0060).
  const choicesNow = useRef(patchChoices);
  choicesNow.current = patchChoices;
  const frame = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const overlay = useRef<HTMLCanvasElement>(null);
  const scene = useRef<Scene | null>(null);
  const [size, setSize] = useState({ width: 800, height: 600 });
  // The true height of the land: the game's own world is drawn as it is.
  const [exaggeration] = useState(1);
  // The land on a block with walls, so that it cannot be seen from below.
  const [withBase, setWithBase] = useState(true);
  // The game's own level of detail: its land and towns, finer up close.
  const [withLod, setWithLod] = useState(true);
  const lod = useRef<LodLayer | null>(null);
  const coveredKey = useRef<string | null>(null);
  // The objects themselves, around the point the camera looks at (ADR 0038).
  const [withObjects, setWithObjects] = useState(true);
  const area = useRef<AreaLayer | null>(null);
  // Objects located from a card beside the view: where they stand and
  // until when an arrow at the edge points to them while out of sight.
  const located = useRef<{ at: [number, number, number]; until: number } | null>(null);
  // Where and how high they stand, for the level of detail (ADR 0074).
  const tops = useRef<RealTops | null>(null);
  // The repair of paths shown, taken out and laid new (ADR 0058).
  const pathsLayer = useRef<PathsLayer | null>(null);
  const pathsNow = useRef<PathsOverlay | null>(paths);
  pathsNow.current = paths;
  // The height band of the paths: shown only between two heights, so that a net buried
  // deep (or high) does not hide the one looked at. Its ends are metres above the lowest path.
  const [bandOn, setBandOn] = useHeightCutOn("exterior");
  const [upperMetres, setUpperMetres] = useState<number | null>(null);
  const [lowerMetres, setLowerMetres] = useState(0);
  // The world as last drawn, for the effects that only run when it changes.
  const worldNow = useRef(world);
  worldNow.current = world;
  // The game's own ground under them (ADR 0041).
  const land = useRef<LandLayer | null>(null);
  const areaAt = useRef<[number, number, number] | null>(null);
  // How far the models of the area have come, and the object picked.
  const [areaProgress, setAreaProgress] = useState<{ done: number; total: number } | null>(null);
  const progressKey = useRef("");
  // How far the game's level of detail for the view has come (ADR 0085).
  const [lodProgress, setLodProgress] = useState<{ done: number; total: number } | null>(null);
  const lodProgressKey = useRef("");
  // What is picked (ADR 0094): what the magic wand takes along with the
  // object clicked (ADR 0055), with what Shift and Ctrl add or take out.
  const redrawSoon = useRef<() => void>(() => {});
  const picking = useViewSelection(area, () => redrawSoon.current());
  const { selection, card: pickedObject, level, setLevel, preview, setPreviewLevel } = picking;
  const areaTimer = useRef<number | null>(null);
  const [areaState, setAreaState] = useState<"far" | "loading" | number>("far");
  const wantArea = useRef<(target: Vec3, distance: number) => void>(() => {});
  /** How the relief was last drawn, to pick objects with. */
  const lastView = useRef<{ matrix: Mat4; raise: number } | null>(null);
  /** How big things near the camera are while it flies freely; null while it orbits. */
  const flightScale = useRef<() => number | null>(() => null);
  /** Ends the free flight, for what moves the camera by itself. */
  const stopFlight = useRef<() => void>(() => {});
  // What clicks pick: objects, or pieces of path (ADR 0095).
  const viewPaths = useViewPaths();
  const editing = usePathEditing({
    source: viewPaths,
    unit: CELL,
    raise: () => lastView.current?.raise ?? 1,
    place: world.name,
    interior: false,
  });
  const editingNow = useRef(editing);
  editingNow.current = editing;
  const shownPaths = useMemo(() => withPieces(paths, editing.drawn), [paths, editing.drawn]);
  pathsNow.current = shownPaths;
  const pathsHeights = useMemo(
    () =>
      heightRangeOf([
        ...(shownPaths?.groups ?? []).map((group) => group.corners),
        [...(shownPaths?.removed ?? []), ...(shownPaths?.added ?? [])].flatMap((triangle) =>
          triangle.slice(0, 3).flatMap((corner) => [0, 0, corner[2] ?? 0]),
        ),
      ]),
    [shownPaths],
  );
  const bandSpan = pathsHeights === null ? 1 : cutSpan(pathsHeights[0], pathsHeights[1]);
  const bandUpper = clampMetres(upperMetres ?? bandSpan, bandSpan);
  const bandLower = clampLower(lowerMetres, bandUpper, bandSpan);
  const bandShown =
    bandOn && pathsHeights !== null
      ? bandSlice({ lower: bandLower, upper: bandUpper }, pathsHeights[0], true)
      : null;
  const bandNow = useRef(bandShown);
  bandNow.current = bandShown;
  // The tools of the bar, by the rules of "Tools each view keeps" (bar-tools.ts).
  const bar = reliefBarTools({
    room: false,
    editTargetAvailable: editing.available,
    target: editing.target,
    withObjects,
    floors: 0,
    pageTools: tools !== undefined && tools !== null,
  });
  const bandKey = bandShown === null ? "" : bandShown.join(",");
  const bandFrame = useRef({ low: 0, span: 1, on: false, lower: 0 });
  bandFrame.current = {
    low: pathsHeights?.[0] ?? 0,
    span: bandSpan,
    on: bandShown !== null,
    lower: bandLower,
  };
  const [failed, setFailed] = useState(false);
  // What the view could not read or make, for the quiet chip in its foot.
  const [gaps, setGaps] = useState<ViewGaps>(NO_GAPS);
  const noteGap = useCallback((gap: ViewGap) => setGaps((now) => withGap(now, gap)), []);
  const mesh = useMemo(() => buildMesh(terrain), [terrain]);
  // How each object of the area is drawn, by its key.
  const marked = useMemo(
    () =>
      new Set(
        spots.flatMap((spot) =>
          (spot.parts ?? []).map((part) => objectKey(part.object.plugin, part.object.localId)),
        ),
      ),
    [spots],
  );
  // The markings and the trees, the same in every view; a page may set
  // how plain the view is itself.
  const [marks] = useMarkings();
  const plain = plainGiven ?? !marks;
  const [treesShown] = useTreesShown();
  const flora = useRef<Set<string>>(new Set());
  const lookOf = useRef<(key: string) => Look>(() => LOOK.plain);
  lookOf.current = (key) =>
    !treesShown && flora.current.has(key)
      ? LOOK.gone
      : hidden.has(key)
        ? plain
          ? LOOK.gone
          : LOOK.ghost
        : plain
          ? LOOK.plain
          : focus.has(key)
            ? LOOK.focus
            : marked.has(key)
              ? LOOK.marked
              : LOOK.plain;
  const told = useRef(onArea);
  told.current = onArea;
  const toldLayer = useRef(onLayer);
  toldLayer.current = onLayer;

  // The camera looks at where the places and mods' cells are, which can
  // be a small part of the world's land.
  const fitted = useCallback((): Camera => {
    const area = contentBounds({ cells: world.cells, markers: world.markers }) ?? {
      minX: terrain.west,
      maxX: terrain.west + terrain.columns - 1,
      minY: terrain.south,
      maxY: terrain.south + terrain.rows - 1,
    };
    const columns = area.maxX - area.minX + 1;
    const rows = area.maxY - area.minY + 1;
    return {
      target: [
        area.minX + columns / 2,
        area.minY + rows / 2,
        (((terrain.lowest + terrain.highest) / 2) * exaggeration) / CELL,
      ],
      distance: Math.max(columns, rows) * 1.05,
      yaw: 0,
      pitch: 0.95,
    };
  }, [terrain, exaggeration, world.cells, world.markers]);
  const camera = useRef<Camera>(fitted());
  const animation = useRef<number | null>(null);
  const pending = useRef<number | null>(null);
  /** What more to draw over the relief, read while drawing. */
  const paintNow = useRef(paint);
  paintNow.current = paint;
  /**
   * Which objects are named, read while drawing: with the names switched on
   * (the T of the views' toolbar) every marked one, else only the one
   * pointed at and those in `focus` (ADR 0121).
   */
  const [namesMode] = useNamesMode();
  const namesNow = useRef(namesMode);
  namesNow.current = namesMode;
  /** The name of the object under the pointer, for the tooltip while the names are not all written. */
  const overName = useRef<string | null>(null);
  const tip = usePointerTip();
  /** The object under the pointer, by {@link objectKey}, whose name shows while it is there. */
  const overObject = useRef<string | null>(null);
  const overChecked = useRef(0);
  const overPlace = useRef<string | null>(null);
  // With the names off or on places only, what the pointer is on is named in a tooltip.
  const showTip = () => {
    tip.set(
      writesObjects(namesNow.current)
        ? null
        : (overName.current ?? (writesPlaces(namesNow.current) ? null : overPlace.current)),
    );
  };
  // The places where characters do something, drawn last (ADR 0069).
  const actionsShown = useActionIconsShown();
  const actionsShownNow = useRef(actionsShown);
  actionsShownNow.current = actionsShown;
  const actionHits = useRef<ActionHit[]>([]);
  const characterHits = useRef<CharacterHit[]>([]);
  const hiddenNow = useRef(hidden);
  hiddenNow.current = hidden;
  const pickedKeyNow = useRef<string | null>(null);
  pickedKeyNow.current = pickedObject === null ? null : matchKey(pickedObject.id);
  /** Where each pin's head was drawn last, for picking. */
  const heads = useRef<{ pin: Pin; x: number; y: number }[]>([]);
  const state = useRef({
    pins: [] as Pin[],
    picked,
    hover,
    exaggeration,
    showCells,
    withBase,
    withLod,
    withObjects,
    size,
    picture,
    focus,
    plain,
  });
  state.current = {
    ...state.current,
    focus,
    plain,
    picked,
    hover,
    exaggeration,
    showCells,
    withBase,
    withLod,
    withObjects,
    size,
    picture,
  };

  // Asks for the objects around `target` once the camera is close and has
  // come to rest somewhere new.
  wantArea.current = (target, distance) => {
    if (!withObjects || distance > NEAR) {
      if (areaState !== "far") {
        setAreaState("far");
      }
      return;
    }
    const radius = Math.min(AREA[1], Math.max(AREA[0], distance * 0.6));
    const at = areaAt.current;
    if (
      at !== null &&
      Math.hypot(at[0] - target[0], at[1] - target[1]) < at[2] * 0.35 &&
      radius <= at[2] + 0.5
    ) {
      return;
    }
    if (areaTimer.current !== null) {
      window.clearTimeout(areaTimer.current);
    }
    const [x, y] = target;
    areaTimer.current = window.setTimeout(
      () => {
        areaTimer.current = null;
        const layer = area.current;
        if (layer === null) {
          return;
        }
        areaAt.current = [x, y, radius];
        setAreaState("loading");
        land.current?.load(x * CELL, y * CELL, radius * CELL);
        api
          .areaObjects(world.name, x * CELL, y * CELL, radius * CELL)
          .then((found) => {
            if (found === null || area.current !== layer) {
              return;
            }
            flora.current = floraOf(found);
            noteGap({ kind: "unreadable", names: found.unreadable });
            layer.show(found, lookOf.current);
            told.current?.(found);
            setAreaState(found.objects.length);
            redraw();
          })
          .catch((error: unknown) => {
            console.warn("objects of the area unavailable", error);
            noteGap({ kind: "failed", layer: "objects" });
            setAreaState("far");
          });
      },
      at === null ? FIRST_AREA_WAIT : AREA_WAIT,
    );
  };

  // The canvas fills the space the window leaves it.
  useEffect(() => {
    const element = frame.current;
    if (element === null) {
      return;
    }
    const measure = () => {
      setSize({
        width: Math.max(320, Math.floor(element.clientWidth)),
        // What is laid out beside the canvas (a legend) takes its share.
        height: Math.max(
          LEAST_HEIGHT,
          roomBelow(element) -
            [...element.children]
              .filter(
                (child) =>
                  child !== canvas.current && getComputedStyle(child).position === "static",
              )
              .reduce((sum, child) => sum + (child as HTMLElement).offsetHeight, 0),
        ),
      });
    };
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    window.addEventListener("resize", measure);
    measure();
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", measure);
    };
  }, []);

  const draw = useCallback(() => {
    const current = scene.current;
    const target = overlay.current;
    if (current === null || target === null) {
      return;
    }
    const { gl } = current;
    const ratio = window.devicePixelRatio || 1;
    // The canvas fills the frame; its size is measured here, so that a
    // drawing never uses a size the window has left behind.
    const element = gl.canvas as HTMLCanvasElement;
    const width = Math.max(1, element.clientWidth || state.current.size.width);
    const height = Math.max(1, element.clientHeight || state.current.size.height);
    const wanted = [Math.round(width * ratio), Math.round(height * ratio)];
    if (element.width !== wanted[0] || element.height !== wanted[1]) {
      element.width = wanted[0] ?? element.width;
      element.height = wanted[1] ?? element.height;
    }
    gl.viewport(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

    const view = camera.current;
    const lifted = Math.max(state.current.exaggeration, 1e-6);
    editingNow.current.look([
      view.target[0] * CELL,
      view.target[1] * CELL,
      (view.target[2] / lifted) * CELL,
    ]);
    const level = Math.cos(view.pitch) * view.distance;
    const eye: Vec3 = [
      view.target[0] - Math.sin(view.yaw) * level,
      view.target[1] - Math.cos(view.yaw) * level,
      view.target[2] + Math.sin(view.pitch) * view.distance,
    ];
    const clip = flightScale.current() ?? view.distance;
    const matrix: Mat4 = multiply(
      perspective(FIELD_OF_VIEW, width / height, clip * 0.02, clip * 6 + 400),
      lookAt(eye, view.target, [0, 0, 1]),
    );
    const {
      exaggeration: raise,
      showCells: tinted,
      withBase,
      withLod,
      withObjects: near,
    } = state.current;
    wantArea.current(view.target, view.distance);
    const shownArea = near && view.distance <= NEAR * 1.5 ? (area.current?.area ?? null) : null;
    // The reduced objects make room where the place up close is drawn
    // (ADR 0074, ADR 0101); outside it they stay.
    const realObjects =
      shownArea !== null && area.current !== null && withLod
        ? (tops.current?.update(area.current) ?? null)
        : null;
    // The whole land of a world without level of detail is drawn from any
    // distance; the land around the camera only up close.
    const fineLand =
      land.current?.whole === true || shownArea !== null ? (land.current?.covers ?? null) : null;
    const fineHoles = fineLand === null ? [] : (land.current?.coverHoles ?? []);
    if (area.current !== null) {
      const progress = area.current.progress;
      const key = `${progress.done}/${progress.total}`;
      if (key !== progressKey.current) {
        progressKey.current = key;
        setAreaProgress(progress.total === 0 ? null : progress);
      }
    }
    const span = Math.max(MIN_COLOUR_SPAN, terrain.highest - terrain.lowest);

    gl.enable(gl.DEPTH_TEST);
    const style = getComputedStyle(target);
    const css = (name: string) => colour(style.getPropertyValue(name));
    // The game's blocks first; they tell which cells the coarse land leaves.
    const layer = withLod ? lod.current : null;
    const lodView = {
      matrix,
      eye,
      exaggeration: raise,
      water: css("--map-water"),
      showCells: tinted,
      cells: current.cells,
      cellsRect: [terrain.west, terrain.south, terrain.columns, terrain.rows] as [
        number,
        number,
        number,
        number,
      ],
      realObjects,
      fineLand,
      fineHoles,
    };
    if (layer !== null) {
      layer.draw(lodView);
      if (layer.drawnKey !== coveredKey.current) {
        coveredKey.current = layer.drawnKey;
        uploadCovered(gl, current.covered, terrain, layer.drawnTiles);
      }
      const { done, total } = layer.progress;
      const shownKey = done < total ? `${done}/${total}` : "";
      if (shownKey !== lodProgressKey.current) {
        lodProgressKey.current = shownKey;
        setLodProgress(done < total ? { done, total } : null);
      }
    }
    const lodDrawn = layer !== null && layer.drawnTiles.length > 0;
    const drawTerrain = (side: GroundSide) => {
      // biome-ignore lint/correctness/useHookAtTopLevel: WebGL's useProgram is no React hook.
      gl.useProgram(current.terrain);
      const terrainUniform = (name: string) => gl.getUniformLocation(current.terrain, name);
      gl.uniformMatrix4fv(terrainUniform("u_matrix"), false, matrix);
      gl.uniform1f(terrainUniform("u_exaggeration"), raise);
      gl.uniform1f(terrainUniform("u_lowest"), terrain.lowest);
      gl.uniform1f(terrainUniform("u_span"), span);
      gl.uniform1i(terrainUniform("u_lod"), lodDrawn ? 1 : 0);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, current.covered);
      gl.uniform1i(terrainUniform("u_covered"), 2);
      gl.uniform4f(terrainUniform("u_fine"), ...(fineLand ?? [0, 0, 0, 0]));
      gl.uniform2fv(terrainUniform("u_holes"), holesBuffer(fineHoles));
      gl.uniform1i(terrainUniform("u_holeCount"), Math.min(fineHoles.length, MAX_HOLES));
      gl.uniform3fv(terrainUniform("u_low"), css("--map-low"));
      gl.uniform3fv(terrainUniform("u_high"), css("--map-high"));
      gl.uniform3fv(terrainUniform("u_water"), css("--map-water"));
      gl.uniform1i(terrainUniform("u_hasPicture"), current.picture === null ? 0 : 1);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, current.picture ?? current.cells);
      gl.uniform1i(terrainUniform("u_picture"), 0);
      const picture = state.current.picture;
      if (picture !== null) {
        gl.uniform4f(
          terrainUniform("u_pictureRect"),
          picture.meta.west,
          picture.meta.south,
          picture.meta.columns,
          picture.meta.rows,
        );
      }
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, current.cells);
      gl.uniform1i(terrainUniform("u_cells"), 1);
      gl.uniform1i(terrainUniform("u_showCells"), tinted ? 1 : 0);
      gl.uniform4f(
        terrainUniform("u_cellsRect"),
        terrain.west,
        terrain.south,
        terrain.columns,
        terrain.rows,
      );
      gl.uniform1i(terrainUniform("u_side"), side);
      gl.uniform1i(terrainUniform("u_base"), withBase ? 1 : 0);
      gl.bindVertexArray(current.terrainVao);
      // The underside has no walls of the base.
      gl.drawElements(
        gl.TRIANGLES,
        withBase && side !== UNDERSIDE_ONLY ? current.indexCount : current.landIndices,
        gl.UNSIGNED_INT,
        0,
      );
    };
    drawTerrain(TOP_ONLY);

    if (fineLand !== null) {
      land.current?.draw(matrix, raise, TOP_ONLY);
    }
    if (shownArea !== null && area.current !== null) {
      area.current.draw(matrix, raise, {
        mark: css("--accent"),
        focus: css("--spot-focus"),
        ghost: css("--spot-ghost"),
      });
    }
    pathsLayer.current?.draw(matrix, raise);
    lastView.current = { matrix, raise };
    // From under the water or the ground, the undersides are drawn faintly over the rest (ground-sides.ts).
    const surfaceUnder = land.current?.heightAt(eye[0] * CELL, eye[1] * CELL) ?? null;
    const coarseUnder = groundHeight(mesh, terrain)(eye[0], eye[1]);
    if (
      isBelowSurface(eye[2], [
        (coarseUnder / CELL) * raise,
        surfaceUnder === null ? null : (surfaceUnder / CELL) * raise,
      ])
    ) {
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
      gl.depthMask(false);
      layer?.veil(lodView);
      drawTerrain(UNDERSIDE_ONLY);
      if (fineLand !== null) {
        land.current?.draw(matrix, raise, UNDERSIDE_ONLY);
      }
      gl.depthMask(true);
      gl.disable(gl.BLEND);
    }

    // biome-ignore lint/correctness/useHookAtTopLevel: WebGL's useProgram is no React hook.
    gl.useProgram(current.pins);
    const pinUniform = (name: string) => gl.getUniformLocation(current.pins, name);
    gl.uniformMatrix4fv(pinUniform("u_matrix"), false, matrix);
    gl.uniform1f(pinUniform("u_exaggeration"), raise);
    gl.uniform1f(pinUniform("u_pin"), PIN * Math.max(1, view.distance / 40));
    gl.uniform3fv(pinUniform("u_edge"), css("--place-edge"));
    gl.uniform1i(pinUniform("u_points"), 0);
    gl.bindVertexArray(current.pinVao);
    gl.drawArrays(gl.LINES, 0, current.pinCount);
    gl.uniform1i(pinUniform("u_points"), 1);
    gl.bindVertexArray(current.headVao);
    gl.drawArrays(gl.POINTS, 0, current.headCount);
    gl.bindVertexArray(null);

    // Names and highlights are drawn flat on top.
    target.width = width * ratio;
    target.height = height * ratio;
    const context = target.getContext("2d");
    if (context === null) {
      return;
    }
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    context.clearRect(0, 0, width, height);
    const lift = PIN * Math.max(1, view.distance / 40);
    const placed: { pin: Pin; x: number; y: number }[] = [];
    const labels: Label[] = [];
    const close = view.distance < 45;
    for (const pin of state.current.pins) {
      const top = project(
        matrix,
        [pin.position[0], pin.position[1], (pin.position[2] / CELL) * raise + lift],
        width,
        height,
      );
      if (top === null || top.depth > 1 || top.x < -40 || top.y < -40) {
        continue;
      }
      if (top.x > width + 40 || top.y > height + 40) {
        continue;
      }
      placed.push({ pin, x: top.x, y: top.y });
      const shown =
        samePick(pin.picked, state.current.picked) || samePick(pin.picked, state.current.hover);
      if (writesPlaces(namesNow.current) && pin.label !== "" && (shown || pin.major || close)) {
        labels.push({ x: top.x, y: top.y - pin.size / 2 - 4, text: pin.label, strong: shown });
      }
    }
    heads.current = placed;
    // Spots pinned to solve later get a pushpin of their own (ADR 0050).
    for (const { pin, x, y } of placed) {
      if (pin.picked.type === "spot" && pinsNow.current.has(spotKey(pin.picked.spot) ?? "")) {
        drawPin(context, x, y, PIN_COLOUR);
      }
    }
    // The parts of collisions among the objects, by name: of the one
    // looked at, if one is.
    if (shownArea !== null && area.current !== null && !state.current.plain) {
      const named = state.current.focus;
      const all = writesObjects(namesNow.current);
      for (const shown of area.current.shown) {
        const { plugin, localId } = shown.object.id;
        const key = objectKey(plugin, localId);
        const inFocus = named.has(key) || overObject.current === key;
        // Without all the names nothing is written: the object under the pointer is named in a tooltip.
        if (!all || !(shown.marked || inFocus)) {
          continue;
        }
        const [x, y, z] = shown.centre;
        const top = project(matrix, [x / CELL, y / CELL, (z / CELL) * raise], width, height);
        if (top === null || top.depth > 1) {
          continue;
        }
        labels.push({
          x: top.x,
          y: top.y - 10,
          text: shown.object.name ?? shown.object.model.split("/").pop() ?? "",
          strong: true,
        });
      }
    }
    drawLabels(context, labels);
    // Where the objects themselves are drawn: a dashed square on the ground.
    if (shownArea !== null) {
      const [cx, cy] = shownArea.centre;
      const r = shownArea.radius;
      const ground = groundHeight(mesh, terrain);
      const corners = [
        [cx - r, cy - r],
        [cx + r, cy - r],
        [cx + r, cy + r],
        [cx - r, cy + r],
      ];
      context.save();
      context.setLineDash([6, 5]);
      context.lineWidth = 1.5;
      context.strokeStyle = "rgb(255 255 255 / 70%)";
      context.beginPath();
      let started = false;
      for (let side = 0; side < 4; side++) {
        const [ax, ay] = corners[side] ?? [0, 0];
        const [bx, by] = corners[(side + 1) % 4] ?? [0, 0];
        for (let step = 0; step <= 16; step++) {
          const px = (ax ?? 0) + (((bx ?? 0) - (ax ?? 0)) * step) / 16;
          const py = (ay ?? 0) + (((by ?? 0) - (ay ?? 0)) * step) / 16;
          const point = project(
            matrix,
            [px / CELL, py / CELL, (ground(px / CELL, py / CELL) / CELL) * raise],
            width,
            height,
          );
          if (point === null || point.depth > 1) {
            started = false;
            continue;
          }
          if (started) {
            context.lineTo(point.x, point.y);
          } else {
            context.moveTo(point.x, point.y);
            started = true;
          }
        }
      }
      context.stroke();
      context.restore();
    }
    for (const [shown, lineWidth] of [
      [state.current.hover, 1.5],
      [state.current.picked, 3],
    ] as const) {
      const found = placed.find((head) => samePick(head.pin.picked, shown));
      if (found !== undefined) {
        context.strokeStyle = "#ffffff";
        context.lineWidth = lineWidth;
        context.beginPath();
        context.arc(found.x, found.y, found.pin.size / 2 + 5, 0, Math.PI * 2);
        context.stroke();
      }
    }
    const toScreen = (point: [number, number, number]) => {
      const shown = project(
        matrix,
        [point[0] / CELL, point[1] / CELL, (point[2] / CELL) * raise],
        width,
        height,
      );
      return shown === null || shown.depth > 1 ? null : shown;
    };
    // The ways characters walk, under what the page paints (ADR 0106).
    paintRoutes(context, toScreen, pathsNow.current?.routes);
    paintNow.current?.(context, toScreen);
    // The places where characters do something, over everything (ADR 0069).
    const actionArea = area.current?.area;
    actionHits.current =
      actionsShownNow.current && state.current.withObjects && actionArea != null
        ? paintActionPlaces(context, toScreen, actionArea.actions ?? [], {
            moves: (object) =>
              area.current === null
                ? moveOf(choicesNow.current, object)
                : area.current.drawnMove(object),
            hidden: (object) => hiddenNow.current.has(objectKey(object.plugin, object.localId)),
            picked: pickedKeyNow.current,
          })
        : [];
    // The characters placed in the place, as figures (package 16).
    characterHits.current =
      actionsShownNow.current && state.current.withObjects && actionArea != null
        ? paintCharacters(context, toScreen, actionArea.characters ?? [], {
            moves: (object) =>
              area.current === null
                ? moveOf(choicesNow.current, object)
                : area.current.drawnMove(object),
            hidden: (object) => hiddenNow.current.has(objectKey(object.plugin, object.localId)),
            picked: pickedKeyNow.current,
            key: (object) => objectKey(object.plugin, object.localId),
          })
        : [];
    // Located objects out of sight: an arrow at the edge points to them.
    const shownLocated = located.current;
    if (shownLocated !== null && performance.now() < shownLocated.until) {
      const [x, y, z] = shownLocated.at;
      const pointer = edgePointer(matrix, [x / CELL, y / CELL, (z / CELL) * raise], width, height);
      if (pointer !== null) {
        paintEdgePointer(context, pointer, style.getPropertyValue("--spot-focus") || "#ffd54a");
      }
    }
  }, [terrain, mesh]);

  const redraw = useCallback(() => {
    if (pending.current !== null) {
      return;
    }
    pending.current = requestAnimationFrame(() => {
      pending.current = null;
      draw();
    });
  }, [draw]);
  const drawNow = useRef(draw);
  drawNow.current = draw;
  redrawSoon.current = redraw;

  useEffect(() => {
    pathsLayer.current?.set(shownPaths);
    redraw();
  }, [shownPaths, redraw]);

  // A pin set or cleared shows at once.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the choices hold the pins.
  useEffect(() => {
    redraw();
  }, [patchChoices, redraw]);

  // Names switched on or off show at once.
  // biome-ignore lint/correctness/useExhaustiveDependencies: read while drawing.
  useEffect(() => {
    redraw();
  }, [namesMode, redraw]);

  // The context and the land are made once per worldspace, and anew after a
  // scan so that the level of detail and what stands up close are read from
  // the setup as it now is.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new scan makes new layers.
  useEffect(() => {
    const element = canvas.current;
    if (element === null || mesh === null) {
      return;
    }
    const gl = element.getContext("webgl2", { antialias: true });
    if (gl === null) {
      setFailed(true);
      return;
    }
    let made: Scene;
    // Everything made here, to be deleted again when the view closes.
    const buffers: WebGLBuffer[] = [];
    const arrays: WebGLVertexArrayObject[] = [];
    try {
      const terrainProgram = program(gl, TERRAIN_VERTEX, TERRAIN_FRAGMENT);
      const pinProgram = program(gl, PIN_VERTEX, PIN_FRAGMENT);
      const buffer = (
        data: Float32Array,
        attribute: string,
        count: number,
        shader: WebGLProgram,
      ) => {
        const made = gl.createBuffer();
        buffers.push(made);
        gl.bindBuffer(gl.ARRAY_BUFFER, made);
        gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
        const location = gl.getAttribLocation(shader, attribute);
        if (location >= 0) {
          gl.enableVertexAttribArray(location);
          gl.vertexAttribPointer(location, count, gl.FLOAT, false, 0, 0);
        }
        return made;
      };
      const terrainVao = gl.createVertexArray();
      arrays.push(terrainVao);
      gl.bindVertexArray(terrainVao);
      buffer(mesh.xy, "a_xy", 2, terrainProgram);
      buffer(mesh.heights, "a_height", 1, terrainProgram);
      buffer(mesh.kinds, "a_kind", 1, terrainProgram);
      const normalBuffer = buffer(
        normals(mesh, terrain.samples, state.current.exaggeration),
        "a_normal",
        3,
        terrainProgram,
      );
      const indexBuffer = gl.createBuffer();
      buffers.push(indexBuffer);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, indexBuffer);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, mesh.indices, gl.STATIC_DRAW);
      gl.bindVertexArray(null);

      const pinLayout = (vao: WebGLVertexArrayObject, data: WebGLBuffer) => {
        gl.bindVertexArray(vao);
        gl.bindBuffer(gl.ARRAY_BUFFER, data);
        const bytes = Float32Array.BYTES_PER_ELEMENT;
        for (const [name, count, offset] of [
          ["a_position", 3, 0],
          ["a_lift", 1, 3],
          ["a_colour", 3, 4],
          ["a_style", 2, 7],
          ["a_size", 1, 9],
        ] as const) {
          const location = gl.getAttribLocation(pinProgram, name);
          if (location >= 0) {
            gl.enableVertexAttribArray(location);
            gl.vertexAttribPointer(
              location,
              count,
              gl.FLOAT,
              false,
              STRIDE * bytes,
              offset * bytes,
            );
          }
        }
        gl.bindVertexArray(null);
      };
      const pinVao = gl.createVertexArray();
      const pinBuffer = gl.createBuffer();
      pinLayout(pinVao, pinBuffer);
      arrays.push(pinVao);
      buffers.push(pinBuffer);
      const headVao = gl.createVertexArray();
      const headBuffer = gl.createBuffer();
      pinLayout(headVao, headBuffer);
      arrays.push(headVao);
      buffers.push(headBuffer);

      const cells = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, cells);
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        gl.RGBA,
        1,
        1,
        0,
        gl.RGBA,
        gl.UNSIGNED_BYTE,
        new Uint8Array([0, 0, 0, 0]),
      );
      const covered = gl.createTexture();
      made = {
        gl,
        covered,
        terrain: terrainProgram,
        pins: pinProgram,
        terrainVao,
        normalBuffer,
        indexCount: mesh.indices.length,
        landIndices: mesh.landIndices,
        picture: null,
        cells,
        pinVao,
        pinBuffer,
        pinCount: 0,
        headVao,
        headBuffer,
        headCount: 0,
      };
    } catch {
      setFailed(true);
      return;
    }
    scene.current = made;
    setGaps(NO_GAPS);
    redraw();
    try {
      area.current = new AreaLayer(gl, api, redraw);
      area.current.setMoves(moveKeysOf(choicesNow.current));
      area.current.setRestores(restoresOf(choicesNow.current));
    } catch (error: unknown) {
      console.warn("layer of the objects could not be made", error);
      noteGap({ kind: "failed", layer: "area" });
      area.current = null;
    }
    toldLayer.current?.(area.current);
    tops.current = new RealTops(gl);
    const unwatch = watchView("map", gl, () => drawNow.current());
    try {
      pathsLayer.current = new PathsLayer(gl);
      pathsLayer.current.set(pathsNow.current);
      pathsLayer.current.setSlice(bandNow.current);
    } catch (error: unknown) {
      console.warn("layer of the paths could not be made", error);
      noteGap({ kind: "failed", layer: "paths" });
      pathsLayer.current = null;
    }
    try {
      land.current = new LandLayer(gl, api, world.name, redraw, noteGap);
    } catch (error: unknown) {
      console.warn("layer of the land could not be made", error);
      noteGap({ kind: "failed", layer: "land" });
      land.current = null;
    }
    areaAt.current = null;
    // The game's own level of detail, where the setup has it.
    let gone = false;
    // Without level of detail, a small world is drawn from its land.
    const fromLand = () => {
      const shown = worldNow.current;
      if (shown.bounds && (shown.landCells ?? 0) <= WHOLE_LAND_CELLS) {
        land.current?.loadWorld(shown.bounds, () => redraw());
      }
    };
    // A failed call, an answer without tiles and a layer that cannot be used
    // all fall back to the land (where the world is small enough); a failed
    // call also notes the gap, as does a found answer's unreadable tiles.
    api.lodTiles(world.name).then(
      (found) => {
        if (gone) {
          return;
        }
        noteGap({ kind: "unreadable", names: found.unreadable });
        if (found.tiles.length === 0) {
          fromLand();
          return;
        }
        try {
          const layer = new LodLayer(gl, api, world.name, found.tiles, redraw, noteGap);
          if (layer.usable) {
            lod.current = layer;
            coveredKey.current = null;
            redraw();
          } else {
            layer.dispose();
            fromLand();
          }
        } catch (error: unknown) {
          // The relief of the height samples stays.
          console.warn("level of detail could not be drawn", error);
          noteGap({ kind: "failed", layer: "level" });
          fromLand();
        }
      },
      (error: unknown) => {
        // The level of detail could not be read: the land stands in for it.
        if (!gone) {
          console.warn("level of detail unavailable", error);
          noteGap({ kind: "failed", layer: "level" });
          fromLand();
        }
      },
    );
    return () => {
      gone = true;
      unwatch();
      lod.current?.dispose();
      lod.current = null;
      toldLayer.current?.(null);
      area.current?.dispose();
      tops.current?.dispose();
      tops.current = null;
      pathsLayer.current?.dispose();
      pathsLayer.current = null;
      area.current = null;
      land.current?.dispose();
      land.current = null;
      areaAt.current = null;
      // Frees the graphics memory at once rather than when collected.
      for (const made of buffers) {
        gl.deleteBuffer(made);
      }
      for (const made of arrays) {
        gl.deleteVertexArray(made);
      }
      gl.deleteTexture(made.cells);
      gl.deleteTexture(made.covered);
      gl.deleteTexture(made.picture);
      gl.deleteProgram(made.terrain);
      gl.deleteProgram(made.pins);
      scene.current = null;
    };
  }, [mesh, terrain, redraw, api, world.name, scannedAt, noteGap]);

  // The game's picture of the land, laid over it.
  useEffect(() => {
    const current = scene.current;
    if (current === null) {
      return;
    }
    const { gl } = current;
    if (current.picture !== null) {
      gl.deleteTexture(current.picture);
      current.picture = null;
    }
    if (picture !== null) {
      const texture = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, picture.image);
      gl.generateMipmap(gl.TEXTURE_2D);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      current.picture = texture;
    }
    redraw();
  }, [picture, redraw]);

  // The cells of mods, one pixel per cell, tinted by how many meet.
  useEffect(() => {
    const current = scene.current;
    const element = overlay.current;
    if (current === null || element === null) {
      return;
    }
    const { gl } = current;
    const style = getComputedStyle(element);
    const heat = [1, 2, 3, 4].map((level) =>
      colour(style.getPropertyValue(`--heat-${level}`)).map((value) => value * 255),
    );
    const pixels = new Uint8Array(terrain.columns * terrain.rows * 4);
    const north = terrain.south + terrain.rows - 1;
    for (const cell of world.cells) {
      if (owner >= 0 && !cell.owners.includes(owner)) {
        continue;
      }
      const column = cell.x - terrain.west;
      const row = north - cell.y;
      if (column < 0 || row < 0 || column >= terrain.columns || row >= terrain.rows) {
        continue;
      }
      const tint = heat[Math.min(cell.owners.length, 4) - 1] ?? [255, 255, 255];
      pixels.set(
        [tint[0] ?? 0, tint[1] ?? 0, tint[2] ?? 0, 95],
        (row * terrain.columns + column) * 4,
      );
    }
    gl.bindTexture(gl.TEXTURE_2D, current.cells);
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      gl.RGBA,
      terrain.columns,
      terrain.rows,
      0,
      gl.RGBA,
      gl.UNSIGNED_BYTE,
      pixels,
    );
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    redraw();
  }, [world.cells, owner, terrain, redraw]);

  // The normals follow how far the land is raised.
  useEffect(() => {
    const current = scene.current;
    if (current === null || mesh === null) {
      return;
    }
    const { gl } = current;
    gl.bindBuffer(gl.ARRAY_BUFFER, current.normalBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, normals(mesh, terrain.samples, exaggeration), gl.STATIC_DRAW);
    redraw();
  }, [exaggeration, mesh, terrain.samples, redraw]);

  // The pins of places and collisions.
  useEffect(() => {
    const current = scene.current;
    const element = overlay.current;
    if (current === null || element === null) {
      return;
    }
    const style = getComputedStyle(element);
    const css = (name: string) => colour(style.getPropertyValue(name));
    const ground = groundHeight(mesh, terrain);
    const pins: Pin[] = [];
    for (const marker of markers) {
      const [x, y, z] = marker.position;
      pins.push({
        picked: { type: "place", marker },
        position: [x / CELL, y / CELL, z],
        colour: css(`--place-${marker.origin}`),
        shape: { square: 0, triangle: 1, circle: 2 }[shapeOf(marker.kind)],
        hollow: marker.origin === "removed",
        size: isMajor(marker.kind) ? 15 : 11,
        label: marker.name,
        major: isMajor(marker.kind),
      });
    }
    for (const spot of spots) {
      const at = spotPosition(spot);
      if (at === null) {
        continue;
      }
      const z = spot.position ? at[2] : ground(at[0] / CELL, at[1] / CELL);
      pins.push({
        picked: { type: "spot", spot },
        position: [at[0] / CELL, at[1] / CELL, z],
        colour: css(`--spot-${spot.kind ?? "overlap"}`),
        shape: 2,
        hollow: false,
        size: spot.kind === "touch" ? 9 : 13,
        label: "",
        major: false,
      });
    }
    state.current.pins = pins;
    const lines = new Float32Array(pins.length * 2 * STRIDE);
    const points = new Float32Array(pins.length * STRIDE);
    pins.forEach((pin, index) => {
      const vertex = (lift: number) => [
        ...pin.position,
        lift,
        ...pin.colour,
        pin.shape,
        pin.hollow ? 1 : 0,
        pin.size,
      ];
      lines.set([...vertex(0), ...vertex(1)], index * 2 * STRIDE);
      points.set(vertex(1), index * STRIDE);
    });
    const { gl } = current;
    gl.bindBuffer(gl.ARRAY_BUFFER, current.pinBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, lines, gl.DYNAMIC_DRAW);
    gl.bindBuffer(gl.ARRAY_BUFFER, current.headBuffer);
    gl.bufferData(gl.ARRAY_BUFFER, points, gl.DYNAMIC_DRAW);
    current.pinCount = pins.length * 2;
    current.headCount = pins.length;
    redraw();
  }, [markers, spots, mesh, terrain, redraw]);

  // What is drawn over the relief shows at once.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new painter triggers a redraw.
  useEffect(() => {
    redraw();
  }, [paint, redraw]);

  // The versions taken back are drawn as previewed, else as decided.
  useEffect(() => {
    area.current?.setRestores(restores ?? restoresOf(patchChoices));
    redraw();
  }, [restores, patchChoices, redraw]);

  // The objects are drawn anew when what is looked at or hidden changes.
  // biome-ignore lint/correctness/useExhaustiveDependencies: these change how objects look.
  useEffect(() => {
    area.current?.restyle(lookOf.current);
    redraw();
  }, [focus, hidden, marked, plain, treesShown, redraw]);

  // The drawing follows size, highlights and the controls, which it reads
  // from a ref so that drawing need not be made anew for each.
  // biome-ignore lint/correctness/useExhaustiveDependencies: these trigger a redraw.
  useEffect(() => {
    redraw();
  }, [
    size,
    picked,
    hover,
    showCells,
    withBase,
    withLod,
    withObjects,
    exaggeration,
    actionsShown,
    redraw,
  ]);

  // Whatever changes the canvas's size, it is drawn anew at its new size.
  useEffect(() => {
    const element = canvas.current;
    if (element === null) {
      return;
    }
    const observer = new ResizeObserver(() => redraw());
    observer.observe(element);
    return () => observer.disconnect();
  }, [redraw]);

  /** Moves the camera smoothly to `goal`, or at once where motion is reduced. */
  const fly = useCallback(
    (goal: Camera) => {
      stopFlight.current();
      if (animation.current !== null) {
        cancelAnimationFrame(animation.current);
      }
      const start = { ...camera.current, target: [...camera.current.target] as Vec3 };
      const began = performance.now();
      // Where the system asks for reduced motion, the camera is there at once.
      const still = reducedMotion();
      const step = (now: number) => {
        const ease = flightShare(now - began, still);
        const mix = (a: number, b: number) => a + (b - a) * ease;
        camera.current = {
          target: [
            mix(start.target[0], goal.target[0]),
            mix(start.target[1], goal.target[1]),
            mix(start.target[2], goal.target[2]),
          ],
          distance: mix(start.distance, goal.distance),
          yaw: mix(start.yaw, goal.yaw),
          pitch: mix(start.pitch, goal.pitch),
        };
        draw();
        animation.current = ease < 1 ? requestAnimationFrame(step) : null;
      };
      animation.current = requestAnimationFrame(step);
    },
    [draw],
  );
  useEffect(
    () => () => {
      if (animation.current !== null) {
        cancelAnimationFrame(animation.current);
        animation.current = null;
      }
      if (pending.current !== null) {
        cancelAnimationFrame(pending.current);
        pending.current = null;
      }
    },
    [],
  );

  // A place or collision picked elsewhere is flown to.
  useEffect(() => {
    if (picked === null || picked.type === "cell") {
      return;
    }
    const position = picked.type === "place" ? picked.marker.position : spotPosition(picked.spot);
    if (position === null) {
      return;
    }
    const raise = state.current.exaggeration;
    fly({
      ...camera.current,
      target: [position[0] / CELL, position[1] / CELL, (position[2] / CELL) * raise],
      // A collision is looked at up close, with the objects themselves.
      distance: Math.min(camera.current.distance, picked.type === "spot" ? spotDistance : 28),
    });
  }, [picked, fly, spotDistance]);

  // A door chosen in the panel of the tools of paths is flown to, up close.
  // A request made before the view opened is not flown.
  const flight = editing.flight;
  const flightNow = useRef(flight);
  flightNow.current = flight;
  const flown = useRef(flight?.seq ?? null);
  const flightSeq = flight?.seq ?? null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new request flies, not a new object.
  useEffect(() => {
    const goal = flightNow.current;
    if (goal === null || flown.current === goal.seq) {
      return;
    }
    flown.current = goal.seq;
    const [x, y, z] = goal.position;
    fly({
      ...camera.current,
      target: [x / CELL, y / CELL, (z / CELL) * state.current.exaggeration],
      distance: Math.min(camera.current.distance, spotDistance),
    });
  }, [flightSeq, fly, spotDistance]);

  // Objects located from a card beside the view glow where they stand; the
  // camera stays where the user put it. Out of sight, an arrow at the edge
  // of the view points to them. Where the view does not hold them yet, it
  // points to where they stand and tries again as they come in.
  useEffect(() => {
    const timers: number[] = [];
    const point = (at: readonly number[]) => {
      located.current = {
        at: [at[0] ?? 0, at[1] ?? 0, at[2] ?? 0],
        until: performance.now() + LOCATE_MS,
      };
      redraw();
      timers.push(window.setTimeout(() => redraw(), LOCATE_MS + 50));
    };
    const stop = registerLocator((objects, at) => {
      for (const timer of timers.splice(0)) {
        window.clearTimeout(timer);
      }
      const found = area.current?.pulse(objects) ?? [];
      const frame = framing(found.map((object) => object.position));
      if (frame !== null) {
        point(frame.target);
        return;
      }
      if (at === undefined || at === null || at.length < 3) {
        return;
      }
      point(at);
      for (let tries = 1; tries <= 5; tries += 1) {
        timers.push(
          window.setTimeout(() => {
            const later = framing((area.current?.pulse(objects) ?? []).map((o) => o.position));
            if (later !== null) {
              for (const timer of timers.splice(0)) {
                window.clearTimeout(timer);
              }
              point(later.target);
            }
          }, tries * 700),
        );
      }
    });
    return () => {
      stop();
      for (const timer of timers) {
        window.clearTimeout(timer);
      }
    };
  }, [redraw]);

  const pickAt = (clientX: number, clientY: number): Picked | null => {
    const rect = overlay.current?.getBoundingClientRect();
    if (rect === undefined) {
      return null;
    }
    const x = clientX - rect.left;
    const y = clientY - rect.top;
    let best: { picked: Picked; distance: number } | null = null;
    for (const head of heads.current) {
      const distance = Math.hypot(head.x - x, head.y - y);
      if (distance <= HIT && (best === null || distance < best.distance)) {
        best = { picked: head.pin.picked, distance };
      }
    }
    return best?.picked ?? null;
  };

  /** The place where characters do something whose icon lies under a point, if any. */
  const actionAtPointer = (clientX: number, clientY: number) => {
    const rect = overlay.current?.getBoundingClientRect();
    return rect === undefined
      ? null
      : actionAt(actionHits.current, clientX - rect.left, clientY - rect.top);
  };

  /** The object drawn at a point of the screen, if any. */
  /** The character whose figure lies under a point, if any. */
  const characterAtPointer = (clientX: number, clientY: number) => {
    const rect = overlay.current?.getBoundingClientRect();
    return rect === undefined
      ? null
      : characterUnder(characterHits.current, clientX - rect.left, clientY - rect.top);
  };

  /** The object drawn at a point of the screen, if any. */
  const objectAt = (clientX: number, clientY: number): AreaObject | null => {
    const element = canvas.current;
    const view = lastView.current;
    const layer = area.current;
    if (element === null || view === null || layer === null) {
      return null;
    }
    const rect = element.getBoundingClientRect();
    const scaleX = element.width / Math.max(1, rect.width);
    const scaleY = element.height / Math.max(1, rect.height);
    const x = Math.floor((clientX - rect.left) * scaleX);
    const y = Math.floor(element.height - (clientY - rect.top) * scaleY - 1);
    const found = layer.pick(view.matrix, view.raise, x, y, element.width, element.height);
    redraw();
    return found;
  };

  // Moving what is picked together (ADR 0094).
  const move = useMoveMode({
    layer: area,
    selection,
    steps: picking.steps,
    place: world.name,
    interior: false,
    view: {
      groundAt: (clientX, clientY, height) => {
        const element = canvas.current;
        const view = lastView.current;
        if (element === null || view === null) {
          return null;
        }
        const rect = element.getBoundingClientRect();
        const x = ((clientX - rect.left) / Math.max(1, rect.width)) * 2 - 1;
        const y = 1 - ((clientY - rect.top) / Math.max(1, rect.height)) * 2;
        return groundAt(view.matrix, [x, y], height, CELL, view.raise);
      },
      // A place where characters do something and a placed character have
      // no model to take hold of: their sign is what is dragged.
      objectAt: (clientX, clientY) => {
        const action = actionAtPointer(clientX, clientY);
        if (action !== null) {
          return asAreaObject(action, area.current?.area ?? null);
        }
        const character = characterAtPointer(clientX, clientY);
        return character !== null ? characterObject(character) : objectAt(clientX, clientY);
      },
      yaw: () => camera.current.yaw,
      heightAt: (x, y) => land.current?.heightAt(x, y) ?? null,
      waterAt: (x, y) => land.current?.waterAt(x, y) ?? null,
    },
  });
  // Moved objects stand where their moves put them (ADR 0060), and a move
  // being made where it puts them.
  useEffect(() => {
    area.current?.setMoves(movesDrawn(move.drawn, previewMoves, carriedUndone));
    redraw();
  }, [move.drawn, previewMoves, carriedUndone, redraw]);
  // The paths mode draws what the move does to the paths (ADR 0096).
  useEffect(() => {
    pathsLayer.current?.set(withCarried(shownPaths, carriedUndone ? null : move.carried));
    redraw();
  }, [shownPaths, move.carried, carriedUndone, redraw]);
  // The band of heights shown.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `bandKey` stands for the band.
  useEffect(() => {
    pathsLayer.current?.setSlice(bandNow.current);
    redraw();
  }, [bandKey, redraw]);

  // The ring of tools, the active tool's dials and their hints (ADR 0095).
  const objectTools = useObjectTools({ picking, move, place: world.name });
  const extraTools = useExtraViewTools();
  const control = useToolControl({
    frame,
    tools: [...objectTools, ...extraTools, ...editing.tools],
    target: editing.target,
  });
  /** How near an edge a click picks it, in pixels of the view (ADR 0095). */
  const edgeShare = () => {
    const element = canvas.current;
    const matrix = lastView.current?.matrix;
    if (element === null || matrix === null || matrix === undefined) {
      return undefined;
    }
    const rect = element.getBoundingClientRect();
    return edgeShareOnScreen(matrix, [rect.width, rect.height]);
  };
  /** The ray through a point of the window, for picking pieces of path. */
  const rayAtPointer = (clientX: number, clientY: number) => {
    const element = canvas.current;
    const view = lastView.current;
    if (element === null || view === null) {
      return null;
    }
    const rect = element.getBoundingClientRect();
    const x = ((clientX - rect.left) / Math.max(1, rect.width)) * 2 - 1;
    const y = 1 - ((clientY - rect.top) / Math.max(1, rect.height)) * 2;
    return rayAt(view.matrix, [x, y]);
  };
  const controlNow = useRef(control);
  controlNow.current = control;

  /** The height of the ground as drawn at a point (in cells): the fine land where it is read, else the relief. */
  const drawnGround = (x: number, y: number): number => {
    const fine = land.current?.heightAt(x * CELL, y * CELL) ?? null;
    const game = fine ?? groundHeight(mesh, terrain)(x, y);
    return (game / CELL) * state.current.exaggeration;
  };
  /** A double-click with the band on sets its level just above the ground clicked. */
  const onDoubleClick = (event: MouseEvent<HTMLCanvasElement>) => {
    const frame = bandFrame.current;
    if (!frame.on || editing.target === "paths") {
      return;
    }
    const ray = rayAtPointer(event.clientX, event.clientY);
    if (ray === null) {
      return;
    }
    const length = Math.hypot(...ray.direction) || 1;
    const direction: [number, number, number] = [
      ray.direction[0] / length,
      ray.direction[1] / length,
      ray.direction[2] / length,
    ];
    const reach = Math.max(camera.current.distance, 0.05);
    const hit = hitAlongRay(ray.origin, direction, drawnGround, reach / 64, reach * 8);
    if (hit === null) {
      return;
    }
    const z = ray.origin[2] + direction[2] * hit;
    const band = pickBand(
      (z / Math.max(state.current.exaggeration, 1e-6)) * CELL,
      frame.low,
      frame.span,
      { lower: frame.lower, upper: 0 },
    );
    setUpperMetres(band.upper);
    setLowerMetres(band.lower);
  };

  // Free flight: the camera goes where the keys send it (the keys of the flight, the mouse looks).
  const free = useFlight({
    camera,
    frame,
    redraw,
    blocked: move.on,
    halt: () => {
      if (animation.current !== null) {
        cancelAnimationFrame(animation.current);
        animation.current = null;
      }
    },
    groundAt: drawnGround,
  });
  const freeNow = useRef(free);
  freeNow.current = free;
  stopFlight.current = free.stop;
  flightScale.current = free.scale;
  const flightButton = useFlightButton(free);

  const drag = useRef<{
    x: number;
    y: number;
    turn: boolean;
    button: number;
    moved: boolean;
    /** Whether the press may be a drag of the active tool's level (ADR 0095). */
    tool: boolean;
    camera: Camera;
  } | null>(null);
  const onPointerDown = (event: PointerEvent<HTMLCanvasElement>) => {
    event.currentTarget.setPointerCapture(event.pointerId);
    frame.current?.focus({ preventScroll: true });
    if (move.onPointerDown(event)) {
      drag.current = null;
      return;
    }
    const tool = control.onPointerDown(event);
    drag.current = {
      x: event.clientX,
      y: event.clientY,
      turn: !tool && (event.button === 2 || event.shiftKey || event.ctrlKey),
      button: event.button,
      moved: false,
      tool,
      camera: { ...camera.current, target: [...camera.current.target] as Vec3 },
    };
    freeNow.current.lookStart(event.clientX, event.clientY);
  };
  const onPointerMove = (event: PointerEvent<HTMLCanvasElement>) => {
    if (control.onPointerMove(event)) {
      if (drag.current !== null) {
        drag.current.moved = true;
      }
      return;
    }
    if (move.onPointerMove(event)) {
      return;
    }
    const start = drag.current;
    if (start === null) {
      if (editing.target === "paths") {
        editing.point(rayAtPointer(event.clientX, event.clientY), edgeShare());
        return;
      }
      const found = pickAt(event.clientX, event.clientY);
      if (!samePick(found, hover)) {
        onHover(found);
      }
      overPlace.current = found?.type === "place" ? found.marker.name : null;
      tip.move(event.clientX, event.clientY, frame);
      // The name of the object under the pointer shows while it is there;
      // looked up a few times a second, as the lookup reads the picture.
      // A place pin under the pointer is what is pointed at: the name of an
      // object behind it must not stay in the tooltip.
      const now = performance.now();
      if (found?.type === "place") {
        const pinned = objectOverOnPin(overObject.current);
        overName.current = pinned.name;
        if (pinned.redraw) {
          overObject.current = pinned.key;
          redraw();
        }
      } else if (area.current !== null && now - overChecked.current > 80) {
        overChecked.current = now;
        const over = objectAt(event.clientX, event.clientY);
        const key = over === null ? null : objectKey(over.id.plugin, over.id.localId);
        overName.current =
          over === null ? null : (over.name ?? over.model.split("/").pop() ?? null);
        if (key !== overObject.current) {
          overObject.current = key;
          redraw();
        }
      }
      showTip();
      return;
    }
    if (start.tool) {
      return;
    }
    const dx = event.clientX - start.x;
    const dy = event.clientY - start.y;
    if (Math.abs(dx) + Math.abs(dy) > 3) {
      start.moved = true;
    }
    // While flying, a held button looks around instead of turning or sliding.
    if (freeNow.current.on) {
      freeNow.current.lookMove(event.clientX, event.clientY);
      return;
    }
    const from = start.camera;
    if (start.turn) {
      camera.current = {
        ...from,
        yaw: from.yaw - dx * 0.008,
        pitch: Math.min(MAX_PITCH, Math.max(MIN_PITCH, from.pitch + dy * 0.006)),
      };
    } else {
      // One pixel moves the land by as much as it covers at the target.
      const perPixel = (2 * Math.tan(FIELD_OF_VIEW / 2) * from.distance) / size.height;
      const forward = [Math.sin(from.yaw), Math.cos(from.yaw)];
      const right = [Math.cos(from.yaw), -Math.sin(from.yaw)];
      const along = dy / Math.max(0.35, Math.abs(Math.sin(from.pitch)));
      camera.current = {
        ...from,
        target: (() => {
          const x = from.target[0] - ((right[0] ?? 0) * dx - (forward[0] ?? 0) * along) * perPixel;
          const y = from.target[1] - ((right[1] ?? 0) * dx - (forward[1] ?? 0) * along) * perPixel;
          const ground = groundHeight(mesh, terrain)(x, y);
          return [x, y, (ground / CELL) * state.current.exaggeration] as Vec3;
        })(),
      };
    }
    redraw();
  };
  const onPointerUp = (event: PointerEvent<HTMLCanvasElement>) => {
    if (move.onPointerUp()) {
      return;
    }
    if (control.onPointerUp()) {
      drag.current = null;
      return;
    }
    const start = drag.current;
    drag.current = null;
    if (start !== null && !start.moved && editing.target === "paths") {
      // On paths a click picks pieces of path, never an object (ADR 0095).
      if (start.button !== 2) {
        editing.pick(rayAtPointer(event.clientX, event.clientY), pickHowOf(event), edgeShare());
      }
      return;
    }
    if (start !== null && !start.moved) {
      // Shift and Ctrl pick as in the lists (ADR 0094); the right button picks nothing.
      const how = pickHowOf(event);
      const right = start.button === 2;
      const found = pickAt(event.clientX, event.clientY);
      if (!right && (found !== null || how === "only")) {
        onPick(found);
      }
      if (found === null && !right) {
        const action = actionAtPointer(event.clientX, event.clientY);
        const character = action === null ? characterAtPointer(event.clientX, event.clientY) : null;
        const object =
          action !== null
            ? asAreaObject(action, area.current?.area ?? null)
            : character !== null
              ? characterObject(character)
              : objectAt(event.clientX, event.clientY);
        if (how === "only") {
          onObject?.(object);
        }
        picking.pick(object, how);
      }
    }
  };
  // Esc picks nothing; in the move mode the keys move what is picked.
  useViewKeys(frame, picking, move, (action, press) => {
    const now = editingNow.current;
    if (action === "view.editTarget" && now.available) {
      now.setTarget(now.target === "objects" ? "paths" : "objects");
      return true;
    }
    if (now.target === "paths" && action === "view.pickNothing" && now.pieces.length > 0) {
      now.clear();
      return true;
    }
    if (now.target === "paths" && action === "view.moveMode") {
      return true;
    }
    return controlNow.current.onAction(action, press);
  });
  // On paths nothing is moved: clicks pick no objects there.
  // biome-ignore lint/correctness/useExhaustiveDependencies: leaving only sets state.
  useEffect(() => {
    if (editing.target === "paths" && move.on) {
      move.leave();
    }
  }, [editing.target, move.on]);

  // The wheel zooms; attached directly so that the page does not scroll.
  useEffect(() => {
    const element = overlay.current;
    if (element === null) {
      return;
    }
    const onWheel = (event: WheelEvent) => {
      event.preventDefault();
      // With the modifier held the wheel turns the active tool's strength (ADR 0095).
      if (controlNow.current.onWheel(event)) {
        return;
      }
      // While flying the wheel sets the speed.
      if (freeNow.current.wheel(event.deltaY)) {
        return;
      }
      camera.current = {
        ...camera.current,
        distance: zoomedDistance(
          camera.current.distance,
          Math.exp(event.deltaY * 0.0012),
          terrain.columns,
          terrain.rows,
        ),
      };
      redraw();
    };
    element.addEventListener("wheel", onWheel, { passive: false });
    return () => element.removeEventListener("wheel", onWheel);
  }, [terrain, redraw]);

  if (mesh === null || failed) {
    return (
      <div className="map-frame map-missing">
        <p className="empty">{t.mapNoRelief}</p>
      </div>
    );
  }
  const zoom = (factor: number) => {
    fly({
      ...camera.current,
      distance: zoomedDistance(camera.current.distance, factor, terrain.columns, terrain.rows),
    });
  };
  return (
    <div className="map-frame relief-frame" ref={frame} tabIndex={-1}>
      <canvas
        className="relief-canvas"
        ref={canvas}
        style={{ width: "100%", height: size.height }}
      />
      <canvas
        className="map-canvas relief-overlay"
        ref={overlay}
        style={{ width: "100%", height: "100%" }}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerLeave={() => {
          onHover(null);
          overName.current = null;
          overPlace.current = null;
          tip.hide();
          if (overObject.current !== null) {
            overObject.current = null;
            redraw();
          }
        }}
        onDoubleClick={onDoubleClick}
        onContextMenu={(event) => event.preventDefault()}
      />
      {control.overlay}
      {tip.node}
      <div className="view-top">
        <ViewToolbar
          tools={bar.map((id) => {
            switch (id) {
              case "ring":
                return <Fragment key={id}>{control.button}</Fragment>;
              case "edit-target":
                return <EditTargetSwitch key={id} editing={editing} />;
              case "wand":
                return (
                  <WandTool
                    key={id}
                    level={level}
                    onLevel={setLevel}
                    preview={preview}
                    onPreview={setPreviewLevel}
                  />
                );
              case "selection":
                return (
                  <SelectionTools
                    key={id}
                    selection={selection}
                    onClear={picking.clear}
                    move={move}
                  />
                );
              case "path-tools":
                return <Fragment key={id}>{editing.bar(control)}</Fragment>;
              case "page":
                return <Fragment key={id}>{tools}</Fragment>;
              case "cut":
                return (
                  <HeightCutTool
                    key={id}
                    outside
                    on={bandOn}
                    onChange={setBandOn}
                    unavailable={pathsHeights === null}
                  />
                );
              case "trees":
                return <TreesTool key={id} />;
              case "names":
                return <NamesTool key={id} />;
              case "actions":
                return <ActionsTool key={id} />;
              case "markings":
                return <MarkingsTool key={id} legend={markingsLegend} />;
              default:
                return null;
            }
          })}
          camera={
            <CameraTools
              onZoom={zoom}
              onTop={() => fly({ ...camera.current, yaw: 0, pitch: MAX_PITCH })}
              onFit={() => fly(fitted())}
              fly={flightButton}
            />
          }
        />
        {move.on && <MovePanel state={move.panel} />}
        {!move.on && editing.target === "paths" && editing.panel}
        {!move.on && editing.target === "objects" && pickedObject !== null && (
          <div className="relief-object" role="status">
            <ObjectCardHead
              object={pickedObject}
              onClose={picking.clear}
              at={{
                type: "exterior",
                world: world.name,
                x: cellAt(pickedObject.position[0]),
                y: cellAt(pickedObject.position[1]),
              }}
            />
            {move.recorded !== null && <RecordedNote recorded={move.recorded} />}
            <CardExtras
              restore={
                <RestoreObject
                  object={pickedObject}
                  view={{
                    layer: area.current,
                    selection: [pickedObject, ...selection.filter((part) => part !== pickedObject)],
                    level,
                    setLevel,
                    pick: picking.pick,
                    cell: null,
                  }}
                />
              }
            >
              {objectExtra?.(pickedObject, {
                selection: [pickedObject, ...selection.filter((part) => part !== pickedObject)],
                level,
                layer: area.current ?? undefined,
                startMove: move.start,
              })}
            </CardExtras>
            <WhatIsHere object={pickedObject} at={{ world: world.name }} />
          </div>
        )}
      </div>
      {bandShown !== null && (
        <HeightCutSlider
          metres={bandUpper}
          span={bandSpan}
          onChange={setUpperMetres}
          lower={bandLower}
          onLower={setLowerMetres}
        />
      )}
      {children}
      <div className="relief-controls" ref={footRef}>
        <ToggleChip on={withBase} onChange={setWithBase} label={t.mapBase} />
        <span className="relief-control">
          <ToggleChip on={withLod} onChange={setWithLod} label={t.mapLod} />
          {withLod && lodProgress !== null && (
            <span className="relief-value">
              <LoadingMallet size={18} className="loading-inline" />
              {t.mapLodProgress(lodProgress.done, lodProgress.total)}
            </span>
          )}
        </span>
        <span className="relief-control">
          <ToggleChip on={withObjects} onChange={setWithObjects} label={t.mapNear} />
          <span className="relief-value">
            {withObjects &&
              (areaState === "loading" ||
                (areaProgress !== null && areaProgress.done < areaProgress.total)) && (
                <LoadingMallet size={18} className="loading-inline" />
              )}
            {!withObjects
              ? ""
              : areaState === "far"
                ? t.mapNearFar
                : areaState === "loading"
                  ? t.mapNearLoading
                  : areaProgress !== null && areaProgress.done < areaProgress.total
                    ? t.mapNearProgress(areaState, areaProgress.done, areaProgress.total)
                    : t.mapNearCount(areaState)}
          </span>
        </span>
        {gapCount(gaps) > 0 && (
          <IncompleteChip
            above
            text={
              gaps.failed.length > 0
                ? incompleteTexts[lang].viewFailed(gaps.failed.length)
                : incompleteTexts[lang].unreadable(gaps.unreadable.length)
            }
            info={[
              gaps.failed.length > 0
                ? incompleteTexts[lang].viewFailedInfo(
                    gaps.failed.map((layer) => incompleteTexts[lang].layers[layer]),
                  )
                : "",
              gaps.unreadable.length > 0
                ? incompleteTexts[lang].unreadableInfo(gaps.unreadable)
                : "",
            ]
              .filter((part) => part !== "")
              .join(" ")}
          />
        )}
        <InfoTip text={t.mapReliefHint} above />
      </div>
    </div>
  );
}

/** The trees, plants and grass of an area, by key: left out while trees are not shown. */
function floraOf(found: AreaObjects): Set<string> {
  return new Set(
    found.objects
      .filter((object) => isFlora(object.model))
      .map((object) => objectKey(object.id.plugin, object.id.localId)),
  );
}

/** Marks the cells of `tiles` in the one-pixel-per-cell texture `target`. */
function uploadCovered(
  gl: WebGL2RenderingContext,
  target: WebGLTexture,
  terrain: MapTerrain,
  tiles: { level: number; x: number; y: number }[],
) {
  const { columns, rows } = terrain;
  const pixels = new Uint8Array(columns * rows);
  const north = terrain.south + rows - 1;
  for (const tile of tiles) {
    for (let x = tile.x; x < tile.x + tile.level; x++) {
      for (let y = tile.y; y < tile.y + tile.level; y++) {
        const column = x - terrain.west;
        const row = north - y;
        if (column >= 0 && row >= 0 && column < columns && row < rows) {
          pixels[row * columns + column] = 255;
        }
      }
    }
  }
  gl.bindTexture(gl.TEXTURE_2D, target);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, columns, rows, 0, gl.RED, gl.UNSIGNED_BYTE, pixels);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
}

/** The height of the land at a point (in cells), in game units. */
function groundHeight(mesh: Mesh | null, terrain: MapTerrain) {
  return (x: number, y: number) => {
    if (mesh === null) {
      return terrain.lowest;
    }
    const column = Math.round((x - terrain.west) * terrain.samples - 0.5);
    const row = Math.round((terrain.south + terrain.rows - y) * terrain.samples - 0.5);
    const clampedColumn = Math.min(mesh.columns - 1, Math.max(0, column));
    const clampedRow = Math.min(mesh.rows - 1, Math.max(0, row));
    return mesh.heights[clampedRow * mesh.columns + clampedColumn] ?? terrain.lowest;
  };
}
