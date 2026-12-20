// An interior cell in 3D (ADR 0042): everything placed in it, each object
// with its own mesh where the game places it, framed on a point. No land
// and no level of detail: an interior has neither.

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
import { EditTargetSwitch, usePathEditing, withPieces } from "./edit-target";
import { useFlight, useFlightButton } from "./flight";
import { FloorTool } from "./floor-tool";
import {
  type FloorSource,
  floorAt,
  floorCount,
  floorFocus,
  floorSlice,
  floorsOfPlace,
  neighbour,
  samplesOfHeights,
  samplesOfOverlay,
} from "./floors";
import type { AreaObject, AreaObjects } from "./generated/area-objects";
import type { ObjectRef } from "./generated/rendered-report";
import { colour, lookAt, type Mat4, multiply, perspective, project, type Vec3 } from "./gl";
import {
  bandSlice,
  clampLower,
  clampMetres,
  cutHeight,
  cutSpan,
  intersect,
  isCutAway,
  pickBand,
  startMetres,
} from "./height-cut";
import {
  type BarTools,
  HeightCutSlider,
  HeightCutTool,
  useFadeAbove,
  useHeightCutOn,
} from "./height-cut-controls";
import { InfoTip } from "./info-tip";
import { interiorTexts } from "./interior-texts";
import { LoadingMallet } from "./LoadingMallet";
import { registerLocator } from "./locate";
import { edgePointer, framing, LOCATE_MS, paintEdgePointer } from "./locate-frame";
import { CELL, drawLabels, type Label } from "./map-places";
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
import { writesObjects } from "./names-mode";
import { CardExtras, ObjectCardHead } from "./object-card";
import { useObjectTools } from "./object-tools";
import { matchKey } from "./patch";
import { edgeShareOnScreen, rayAt } from "./path-picking";
import { movesDrawn } from "./paths-game-view";
import { PathsLayer, type PathsOverlay } from "./paths-layer";
import { usePointerTip } from "./pointer-tip";
import { watchView } from "./render-stats";
import { RestoreObject } from "./restore-object";
import { type Restore, restoresOf } from "./restores";
import { paintRoutes } from "./routes-view";
import { groundAt, pickHowOf } from "./selection";
import { ToggleChip } from "./ui/kit";
import { useViewFoot } from "./view-foot";
import { useExtraViewTools, useToolControl, useViewPaths } from "./view-tool-control";
import {
  ActionsTool,
  CameraTools,
  MarkingsTool,
  NamesTool,
  TreesTool,
  useNamesMode,
  useTreesShown,
} from "./view-tools";
import { ViewToolbar, WandTool } from "./wand";
import { WhatIsHere } from "./what-is-here";

export interface InteriorViewProps {
  /** The interior cell, by its editor ID. */
  cell: string;
  /** The point to look at first, in game units; the middle of the cell if `null`. */
  centre: [number, number, number] | null;
  /** The objects of the collision looked at, by {@link objectKey}: drawn lit up. */
  focus: Set<string>;
  /** The objects the patch would hide, by {@link objectKey}: drawn as ghosts. */
  hidden: Set<string>;
  /**
   * The versions taken back that the view draws (ADR 0117), while one is
   * previewed; the decided ones where not given.
   */
  restores?: ReadonlyMap<string, { object: ObjectRef; restore: Restore }> | null;
  /**
   * Shows the objects as the game would: nothing tinted, and what is
   * hidden left out rather than drawn as a ghost.
   */
  plain: boolean;
  /** Moves drawn over the decided ones without being recorded, by object key. */
  previewMoves?: ReadonlyMap<string, Move> | null;
  /** The game's own picture: no move being made is drawn, nor the paths it carries. */
  carriedUndone?: boolean;
  /** What the markings mean here, beside their switch; a general sentence where none. */
  markingsLegend?: ReactNode;
  /** More for the card of a picked object, such as what to do with it. */
  objectExtra?: (object: AreaObject, tools: PartTools) => ReactNode;
  /** Told about each object picked in the view, or none. */
  onObject?: (object: AreaObject | null) => void;
  /** Told about the objects of the cell once they are read, `null` if they cannot be. */
  onArea?: (area: AreaObjects | null) => void;
  /**
   * Told about the layer of objects the view draws, once it is made, and
   * null when it goes: to measure the structures of what it shows.
   */
  onLayer?: (layer: AreaLayer | null) => void;
  /** Shown over the view. */
  children?: ReactNode;
  /** More tools for the bar along the top of the view, after the magic wand. */
  tools?: BarTools;
  /** The repair of paths to show over the view (ADR 0058), if any. */
  paths?: PathsOverlay | null;
  /**
   * What says where the floors are, when the paths drawn are only some of the
   * nets (a display mode leaves some out): every net of the place, whatever is shown.
   */
  floorPaths?: FloorSource | null;
  /** Draws more over the view after everything else; see `MapView3D`. */
  paint?: (
    context: CanvasRenderingContext2D,
    toScreen: (point: [number, number, number]) => { x: number; y: number } | null,
  ) => void;
}

/**
 * Where the camera is: it looks at `target` (in cells) from `distance`
 * cells away, turned by `yaw` from north and raised by `pitch` above the
 * horizon.
 */
interface Camera {
  target: Vec3;
  distance: number;
  yaw: number;
  pitch: number;
}

const FIELD_OF_VIEW = (45 * Math.PI) / 180;
/** The camera may go below the floor: from there it looks up at what is above. */
const MIN_PITCH = -1.4;
const MAX_PITCH = 1.55;
/** The least height of the view, in pixels: it shrinks this far rather than leave the window. */
const LEAST_HEIGHT = 280;
/** The closest the camera comes, in cells: about 20 game units. */
const MIN_DISTANCE = 0.005;
/** How far from the point the camera starts, in cells: about 1200 game units. */
const START_DISTANCE = 0.3;
/** How far from a door chosen among the doors without a path the camera comes at most, in cells: about 800 game units. */
const DOOR_DISTANCE = 0.2;

/** The point at the middle of the objects, in cells, at their average height. */
function middle(area: AreaObjects): Vec3 {
  const heights = area.objects.map((object) => object.position[2]);
  const height = heights.length === 0 ? 0 : heights.reduce((a, b) => a + b, 0) / heights.length;
  return [area.centre[0] / CELL, area.centre[1] / CELL, height / CELL];
}

export function InteriorView({
  cell,
  centre,
  focus,
  hidden,
  restores = null,
  previewMoves = null,
  carriedUndone = false,
  plain,
  markingsLegend,
  objectExtra,
  onObject,
  onArea,
  onLayer,
  children,
  tools,
  paths = null,
  floorPaths = null,
  paint,
}: InteriorViewProps) {
  const footRef = useViewFoot();
  const { api, lang, patchChoices, scannedAt } = useSession();
  // The choices, for a layer of objects made later (moves, ADR 0060).
  const choicesNow = useRef(patchChoices);
  choicesNow.current = patchChoices;
  const own = interiorTexts[lang];
  const frame = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const layer = useRef<AreaLayer | null>(null);
  // The repair of paths shown, taken out and laid new (ADR 0058).
  const pathsLayer = useRef<PathsLayer | null>(null);
  const paintNow = useRef(paint);
  paintNow.current = paint;
  const pathsNow = useRef<PathsOverlay | null>(paths);
  pathsNow.current = paths;
  const [height, setHeight] = useState(520);
  const [state, setState] = useState<"loading" | "missing" | "shown">("loading");
  const [area, setArea] = useState<AreaObjects | null>(null);
  const [progress, setProgress] = useState({ done: 0, total: 0 });
  // What is picked (ADR 0094): what the magic wand takes along with the
  // object clicked (ADR 0055), with what Shift and Ctrl add or take out.
  const picking = useViewSelection(layer, () => redrawNow.current());
  const {
    selection,
    card: picked,
    level,
    setLevel,
    preview,
    setPreviewLevel,
    clear: pickNothing,
  } = picking;
  const [seeInside, setSeeInside] = useState(true);
  // The point by its value, so that a new array with the same point does
  // not move the camera.
  const centreKey = centre === null ? "" : centre.join(",");
  const [failed, setFailed] = useState(false);
  const camera = useRef<Camera>({
    target: [0, 0, 0],
    distance: START_DISTANCE,
    yaw: 0,
    pitch: 0.7,
  });
  const lastMatrix = useRef<Mat4 | null>(null);
  /** How big things near the camera are while it flies freely; null while it orbits. */
  const flightScale = useRef<() => number | null>(() => null);
  // What clicks pick: objects, or pieces of path (ADR 0095).
  const viewPaths = useViewPaths();
  const editing = usePathEditing({
    source: viewPaths,
    unit: CELL,
    raise: () => 1,
    place: cell,
    interior: true,
  });
  const editingNow = useRef(editing);
  editingNow.current = editing;
  const shownPaths = useMemo(() => withPieces(paths, editing.drawn), [paths, editing.drawn]);
  pathsNow.current = shownPaths;
  // The paths are drawn over everything, so those of every floor would show
  // through a ceiling: one floor's are shown, the one looked at, unless all are wanted.
  // The floors are counted from all nets, whichever is drawn, and from the objects where there are no paths.
  const levels = useMemo(
    () =>
      floorsOfPlace(
        [...samplesOfOverlay(shownPaths), ...samplesOfOverlay(floorPaths)],
        samplesOfHeights(
          (area?.objects ?? [])
            .filter((object) => !isFlora(object.model))
            .map((object) => object.position[2]),
        ),
      ),
    [shownPaths, floorPaths, area],
  );
  const floorsCount = floorCount(levels);
  // The tools of the bar, by the rules of "Tools each view keeps" (bar-tools.ts).
  const bar = reliefBarTools({
    room: true,
    editTargetAvailable: editing.available,
    target: editing.target,
    withObjects: true,
    floors: floorsCount,
    cutAvailable: true,
    pageTools: tools !== undefined && tools !== null,
  });
  const [floorPick, setFloorPick] = useState<number | "all" | null>(null);
  // Another place to look at: the floor it is on.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new place resets the choice.
  useEffect(() => setFloorPick(null), [cell, centreKey]);
  const autoFloor = floorAt(levels, centre?.[2] ?? Number.NEGATIVE_INFINITY);
  const floor =
    floorsCount < 2
      ? null
      : floorPick === "all"
        ? null
        : Math.min(floorsCount - 1, floorPick ?? autoFloor);
  const floorNow = useRef({ floor, levels, autoFloor, count: floorsCount });
  floorNow.current = { floor, levels, autoFloor, count: floorsCount };
  // The height cut (a section view of the room): above it nothing is drawn or picked.
  const [cutOn, setCutOn] = useHeightCutOn("interior");
  // Above the line the objects are faded (light, see-through) unless the user wants them cut away.
  const [fadeAbove, setFadeAbove] = useFadeAbove("interior");
  const fadeNow = useRef(fadeAbove);
  fadeNow.current = fadeAbove;
  const [heights, setHeights] = useState<[number, number] | null>(null);
  const [cutMetres, setCutMetres] = useState<number | null>(null);
  /** The band's lower end, in metres above the lowest point; at the bottom there is none (it leaves out paths below it). */
  const [lowerMetres, setLowerMetres] = useState(0);
  const span = heights === null ? 1 : cutSpan(heights[0], heights[1]);
  const metres = clampMetres(cutMetres ?? startMetres(span), span);
  const lower = clampLower(lowerMetres, metres, span);
  const cut = cutOn && heights !== null ? cutHeight(metres, heights[0]) : null;
  const cutNow = useRef<number | null>(null);
  cutNow.current = cut;
  /** The band as heights, for what shows the paths: null where the cut is off. */
  const bandNow = useRef<[number, number] | null>(null);
  bandNow.current =
    cutOn && heights !== null ? bandSlice({ lower, upper: metres }, heights[0], true) : null;
  const lowerHeight = bandNow.current?.[0] ?? Number.NEGATIVE_INFINITY;
  const cutFrame = useRef({ low: 0, span: 1, on: false, lower: 0 });
  cutFrame.current = { low: heights?.[0] ?? 0, span, on: cutOn && heights !== null, lower };
  const heightsSeen = useRef("");
  const sliceNow = useRef<[number, number] | null>(null);
  sliceNow.current = floor === null ? null : floorSlice(levels, floor);
  /** The slice of the paths: the floor, and between the ends of the band where it is on. */
  const pathsSlice = (): [number, number] | null => intersect(sliceNow.current, bandNow.current);
  /** With all floors shown, the floor looked at stands out and the others are dimmed. */
  const focusNow = useRef<[number, number] | null>(null);
  focusNow.current = floorsCount > 1 && floor === null ? floorSlice(levels, autoFloor) : null;
  const pending = useRef<number | null>(null);
  const told = useRef(onArea);
  told.current = onArea;
  const toldLayer = useRef(onLayer);
  toldLayer.current = onLayer;
  const seeInsideNow = useRef(seeInside);
  seeInsideNow.current = seeInside;

  // The trees, the same in every view.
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
        : !plain && focus.has(key)
          ? LOOK.focus
          : LOOK.plain;

  /** The camera framed on `centre`, or else on the middle of the cell. */
  const framed = useCallback(
    (shown: AreaObjects | null): Camera => {
      const point = centreKey === "" ? null : centreKey.split(",").map(Number);
      const target: Vec3 =
        point !== null
          ? [(point[0] ?? 0) / CELL, (point[1] ?? 0) / CELL, (point[2] ?? 0) / CELL]
          : shown !== null
            ? middle(shown)
            : [0, 0, 0];
      const distance =
        point !== null || shown === null
          ? START_DISTANCE
          : Math.max(START_DISTANCE, (shown.radius / CELL) * 2.2);
      return { target, distance, yaw: 0, pitch: 0.7 };
    },
    [centreKey],
  );

  // The places where characters do something, drawn over the objects (ADR 0069).
  const overlay = useRef<HTMLCanvasElement>(null);
  const actionsShown = useActionIconsShown();
  const actionsShownNow = useRef(actionsShown);
  actionsShownNow.current = actionsShown;
  const actionHits = useRef<ActionHit[]>([]);
  // The names of the marked objects, while the names switch says everything; else
  // what is pointed at is named in a tooltip.
  const [namesMode] = useNamesMode();
  const namesNow = useRef(namesMode);
  namesNow.current = namesMode;
  const tip = usePointerTip();
  const overChecked = useRef(0);
  const hiddenNow = useRef(hidden);
  hiddenNow.current = hidden;
  const pickedKeyNow = useRef<string | null>(null);
  pickedKeyNow.current = picked === null ? null : matchKey(picked.id);
  // Objects located from a card beside the view: where they stand and
  // until when an arrow at the edge points to them while out of sight.
  const located = useRef<{ at: [number, number, number]; until: number } | null>(null);
  const drawActions = (matrix: Mat4, width: number, tall: number) => {
    const element = overlay.current;
    const context = element?.getContext("2d") ?? null;
    if (element === null || context === null) {
      return;
    }
    const ratio = window.devicePixelRatio || 1;
    const wanted = [Math.round(width * ratio), Math.round(tall * ratio)];
    if (element.width !== wanted[0] || element.height !== wanted[1]) {
      element.width = wanted[0] ?? element.width;
      element.height = wanted[1] ?? element.height;
    }
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    context.clearRect(0, 0, width, tall);
    const toScreen = (point: [number, number, number]) => {
      const at = project(matrix, [point[0] / CELL, point[1] / CELL, point[2] / CELL], width, tall);
      return at === null || at.depth > 1 ? null : at;
    };
    // The ways characters walk, under the places (ADR 0106).
    paintRoutes(context, toScreen, pathsNow.current?.routes);
    paintNow.current?.(context, toScreen);
    const shown = layer.current?.area;
    actionHits.current =
      actionsShownNow.current && shown != null
        ? paintActionPlaces(
            context,
            toScreen,
            (shown.actions ?? []).filter((place) => !isCutAway(place.position[2], cutNow.current)),
            {
              moves: (object) =>
                layer.current === null
                  ? moveOf(choicesNow.current, object)
                  : layer.current.drawnMove(object),
              hidden: (object) => hiddenNow.current.has(objectKey(object.plugin, object.localId)),
              picked: pickedKeyNow.current,
            },
          )
        : [];
    if (writesObjects(namesNow.current) && layer.current !== null) {
      const labels: Label[] = [];
      for (const { object, marked, centre } of layer.current.shown) {
        const key = objectKey(object.id.plugin, object.id.localId);
        if (!marked || hiddenNow.current.has(key) || isCutAway(centre[2], cutNow.current)) {
          continue;
        }
        const at = toScreen(centre);
        if (at !== null) {
          labels.push({
            x: at.x,
            y: at.y - 10,
            text: object.name ?? object.model.split("/").pop() ?? "",
            strong: true,
          });
        }
      }
      drawLabels(context, labels);
    }
    // Located objects out of sight: an arrow at the edge points to them.
    const shownLocated = located.current;
    if (shownLocated !== null && performance.now() < shownLocated.until) {
      const [x, y, z] = shownLocated.at;
      const pointer = edgePointer(matrix, [x / CELL, y / CELL, z / CELL], width, tall);
      if (pointer !== null) {
        const focus = getComputedStyle(element).getPropertyValue("--spot-focus");
        paintEdgePointer(context, pointer, focus || "#ffd54a");
      }
    }
  };
  const drawActionsNow = useRef(drawActions);
  drawActionsNow.current = drawActions;

  const draw = useCallback(() => {
    pending.current = null;
    const element = canvas.current;
    const current = layer.current;
    const gl = element?.getContext("webgl2") ?? null;
    if (element === null || gl === null) {
      return;
    }
    const ratio = window.devicePixelRatio || 1;
    const width = Math.max(1, element.clientWidth);
    const tall = Math.max(1, element.clientHeight);
    const wanted = [Math.round(width * ratio), Math.round(tall * ratio)];
    if (element.width !== wanted[0] || element.height !== wanted[1]) {
      element.width = wanted[0] ?? element.width;
      element.height = wanted[1] ?? element.height;
    }
    gl.viewport(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight);
    gl.clearColor(0.05, 0.06, 0.07, 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const view = camera.current;
    editingNow.current.look([view.target[0] * CELL, view.target[1] * CELL, view.target[2] * CELL]);
    const level = Math.cos(view.pitch) * view.distance;
    const eye: Vec3 = [
      view.target[0] - Math.sin(view.yaw) * level,
      view.target[1] - Math.cos(view.yaw) * level,
      view.target[2] + Math.sin(view.pitch) * view.distance,
    ];
    const reach = Math.max(1, (area?.radius ?? 0) / CELL) * 4;
    const clip = flightScale.current() ?? view.distance;
    const matrix = multiply(
      perspective(FIELD_OF_VIEW, width / tall, clip * 0.02, clip * 8 + reach),
      lookAt(eye, view.target, [0, 0, 1]),
    );
    lastMatrix.current = matrix;
    if (current === null) {
      return;
    }
    gl.enable(gl.DEPTH_TEST);
    cull(gl, seeInsideNow.current);
    current.setCut(cutNow.current, fadeNow.current);
    const seen = `${current.version}:${current.progress.done}`;
    if (seen !== heightsSeen.current) {
      heightsSeen.current = seen;
      const found = current.heightRange();
      setHeights((before) =>
        before?.[0] === found?.[0] && before?.[1] === found?.[1] ? before : found,
      );
    }
    const style = getComputedStyle(element);
    const css = (name: string) => colour(style.getPropertyValue(name));
    current.draw(matrix, 1, {
      mark: css("--accent"),
      focus: css("--spot-focus"),
      ghost: css("--spot-ghost"),
    });
    gl.disable(gl.CULL_FACE);
    pathsLayer.current?.draw(matrix, 1);
    drawActionsNow.current(matrix, width, tall);
    const now = current.progress;
    setProgress((before) =>
      before.done === now.done && before.total === now.total ? before : now,
    );
  }, [area]);

  const redraw = useCallback(() => {
    if (pending.current === null) {
      pending.current = window.requestAnimationFrame(draw);
    }
  }, [draw]);
  const redrawNow = useRef(redraw);
  redrawNow.current = redraw;
  // What the page draws over the view shows at once.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new painter triggers a redraw.
  useEffect(() => {
    redraw();
  }, [paint, redraw]);
  const drawNow = useRef(draw);
  drawNow.current = draw;

  useEffect(() => {
    pathsLayer.current?.set(shownPaths);
    redraw();
  }, [shownPaths, redraw]);

  // The floor shown, and the camera on it where the user chose it.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `floor` and `levels` stand for the slice.
  useEffect(() => {
    pathsLayer.current?.setSlice(pathsSlice());
    pathsLayer.current?.setFocus(focusNow.current);
    redraw();
  }, [floor, levels, autoFloor, cut, lowerHeight, redraw]);
  const goToFloor = (next: number) => {
    const now = floorNow.current;
    setFloorPick(next);
    const [x, y] = camera.current.target;
    camera.current = { ...camera.current, target: [x, y, floorFocus(now.levels, next) / CELL] };
    redraw();
  };
  const stepFloor = (step: 1 | -1) => {
    const now = floorNow.current;
    goToFloor(neighbour(now.levels, now.floor ?? now.autoFloor, step));
  };
  const stepFloorNow = useRef(stepFloor);
  stepFloorNow.current = stepFloor;

  // A door chosen in the panel of the tools of paths: the camera flies to
  // it, on its floor, unless every floor is shown.
  const flight = editing.flight;
  const flightSeq = flight?.seq ?? null;
  const flightNow = useRef(flight);
  flightNow.current = flight;
  // A request made before the view opened is not flown.
  const flown = useRef(flightSeq);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new request flies, not a new object.
  useEffect(() => {
    const goal = flightNow.current;
    if (goal === null || flown.current === goal.seq) {
      return;
    }
    flown.current = goal.seq;
    const [x, y, z] = goal.position;
    const now = floorNow.current;
    if (now.count >= 2 && floorPick !== "all") {
      setFloorPick(floorAt(now.levels, z));
    }
    const start = { ...camera.current, target: [...camera.current.target] as Vec3 };
    const end: Camera = {
      ...start,
      target: [x / CELL, y / CELL, z / CELL],
      distance: Math.min(start.distance, DOOR_DISTANCE),
    };
    const began = performance.now();
    const still = reducedMotion();
    let frame = 0;
    const step = (time: number) => {
      const ease = flightShare(time - began, still);
      const mix = (a: number, b: number) => a + (b - a) * ease;
      camera.current = {
        ...end,
        target: [
          mix(start.target[0], end.target[0]),
          mix(start.target[1], end.target[1]),
          mix(start.target[2], end.target[2]),
        ],
        distance: mix(start.distance, end.distance),
      };
      redrawNow.current();
      if (ease < 1) {
        frame = requestAnimationFrame(step);
      }
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [flightSeq]);

  // The canvas fills the width and the height the window leaves it.
  useEffect(() => {
    const element = frame.current;
    if (element === null) {
      return;
    }
    const measure = () => {
      const top = element.getBoundingClientRect().top;
      setHeight(Math.max(LEAST_HEIGHT, Math.floor(window.innerHeight - top - 24)));
      redrawNow.current();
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

  // One drawing context and one layer of objects for the life of the view,
  // made anew after a scan so that nothing read from the setup before stays.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new scan makes a new layer.
  useEffect(() => {
    const gl = canvas.current?.getContext("webgl2", { antialias: true }) ?? null;
    if (gl === null) {
      setFailed(true);
      return;
    }
    try {
      layer.current = new AreaLayer(gl, api, () => redrawNow.current());
      layer.current.setMoves(moveKeysOf(choicesNow.current));
      layer.current.setRestores(restoresOf(choicesNow.current));
      toldLayer.current?.(layer.current);
    } catch {
      setFailed(true);
    }
    try {
      pathsLayer.current = new PathsLayer(gl);
      pathsLayer.current.set(pathsNow.current);
      pathsLayer.current.setSlice(pathsSlice());
      pathsLayer.current.setFocus(focusNow.current);
    } catch {
      pathsLayer.current = null;
    }
    const unwatch = watchView("interior", gl, () => drawNow.current());
    return () => {
      unwatch();
      toldLayer.current?.(null);
      layer.current?.dispose();
      layer.current = null;
      pathsLayer.current?.dispose();
      pathsLayer.current = null;
      if (pending.current !== null) {
        window.cancelAnimationFrame(pending.current);
        pending.current = null;
      }
    };
  }, [api, scannedAt]);

  // The cell's objects, read anew when another cell is looked at, and after a scan.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new scan reads the cell anew.
  useEffect(() => {
    let gone = false;
    setState("loading");
    setArea(null);
    // A cut of another place does not carry over.
    setCutMetres(null);
    setLowerMetres(0);
    heightsSeen.current = "";
    pickNothing();
    api
      .interiorObjects(cell)
      .then((found) => {
        if (gone) {
          return;
        }
        const current = layer.current;
        if (found === null || current === null) {
          setState("missing");
          told.current?.(null);
          return;
        }
        flora.current = floraOf(found);
        current.show(found, lookOf.current);
        setArea(found);
        setState("shown");
        told.current?.(found);
      })
      .catch(() => {
        if (!gone) {
          setState("missing");
          told.current?.(null);
        }
      });
    return () => {
      gone = true;
    };
  }, [api, cell, pickNothing, scannedAt]);

  // The camera goes to the point whenever it or the cell changes.
  useEffect(() => {
    camera.current = framed(area);
    redraw();
  }, [area, framed, redraw]);

  // The versions taken back are drawn as previewed, else as decided.
  useEffect(() => {
    layer.current?.setRestores(restores ?? restoresOf(patchChoices));
    redraw();
  }, [restores, patchChoices, redraw]);

  // The objects are drawn anew when what is looked at or hidden changes.
  // biome-ignore lint/correctness/useExhaustiveDependencies: these change how objects look.
  useEffect(() => {
    layer.current?.restyle(lookOf.current);
    redraw();
  }, [focus, hidden, plain, treesShown, redraw]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: these change the drawing.
  useEffect(() => {
    redraw();
  }, [height, seeInside, redraw]);

  // The icons follow their switch and the pick.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a change of either redraws.
  useEffect(() => {
    redraw();
  }, [actionsShown, namesMode, picked, redraw]);
  // Objects located from a card beside the view glow where they stand; the
  // camera stays where the user put it. Out of sight, an arrow at the edge
  // of the view points to them.
  useEffect(() => {
    let timer: number | null = null;
    const stop = registerLocator((objects) => {
      const found = layer.current?.pulse(objects) ?? [];
      const frame = framing(found.map((object) => object.position));
      if (frame === null) {
        return;
      }
      located.current = { at: frame.target, until: performance.now() + LOCATE_MS };
      redrawNow.current();
      if (timer !== null) {
        window.clearTimeout(timer);
      }
      timer = window.setTimeout(() => redrawNow.current(), LOCATE_MS + 50);
    });
    return () => {
      stop();
      if (timer !== null) {
        window.clearTimeout(timer);
      }
    };
  }, []);

  /** The object drawn at a point of the screen with the height of that point, if any. */
  const pointAt = (clientX: number, clientY: number): { object: AreaObject; z: number } | null => {
    const element = canvas.current;
    const matrix = lastMatrix.current;
    const current = layer.current;
    const gl = element?.getContext("webgl2") ?? null;
    if (element === null || matrix === null || current === null || gl === null) {
      return null;
    }
    const rect = element.getBoundingClientRect();
    const x = Math.floor((clientX - rect.left) * (element.width / Math.max(1, rect.width)));
    const y = Math.floor(
      element.height - (clientY - rect.top) * (element.height / Math.max(1, rect.height)) - 1,
    );
    cull(gl, seeInsideNow.current);
    const found = current.pickAt(matrix, 1, x, y, element.width, element.height);
    gl.disable(gl.CULL_FACE);
    redraw();
    return found;
  };
  /** The object drawn at a point of the screen, if any. */
  const objectAt = (clientX: number, clientY: number): AreaObject | null =>
    pointAt(clientX, clientY)?.object ?? null;
  /** A double-click with the cut on cuts just above what was clicked. */
  const onDoubleClick = (event: MouseEvent<HTMLCanvasElement>) => {
    const frame = cutFrame.current;
    if (!frame.on || editingNow.current.target === "paths") {
      return;
    }
    const found = pointAt(event.clientX, event.clientY);
    if (found !== null) {
      const band = pickBand(found.z, frame.low, frame.span, { lower: frame.lower, upper: 0 });
      setCutMetres(band.upper);
      setLowerMetres(band.lower);
    }
  };

  // Moving what is picked together (ADR 0094).
  const move = useMoveMode({
    layer,
    selection,
    steps: picking.steps,
    place: cell,
    interior: true,
    view: {
      groundAt: (clientX, clientY, height) => {
        const element = canvas.current;
        const matrix = lastMatrix.current;
        if (element === null || matrix === null) {
          return null;
        }
        const rect = element.getBoundingClientRect();
        const x = ((clientX - rect.left) / Math.max(1, rect.width)) * 2 - 1;
        const y = 1 - ((clientY - rect.top) / Math.max(1, rect.height)) * 2;
        return groundAt(matrix, [x, y], height, CELL);
      },
      // A place where characters do something has no model to take hold
      // of: its sign is what is dragged.
      objectAt: (clientX, clientY) => {
        const rect = canvas.current?.getBoundingClientRect();
        const action =
          rect === undefined
            ? null
            : actionAt(actionHits.current, clientX - rect.left, clientY - rect.top);
        return action !== null
          ? asAreaObject(action, layer.current?.area ?? null)
          : objectAt(clientX, clientY);
      },
      yaw: () => camera.current.yaw,
    },
  });
  // Moved objects stand where their moves put them (ADR 0060), and a move
  // being made where it puts them.
  useEffect(() => {
    layer.current?.setMoves(movesDrawn(move.drawn, previewMoves, carriedUndone));
    redraw();
  }, [move.drawn, previewMoves, carriedUndone, redraw]);
  // The paths mode draws what the move does to the paths (ADR 0096).
  useEffect(() => {
    pathsLayer.current?.set(withCarried(shownPaths, carriedUndone ? null : move.carried));
    redraw();
  }, [shownPaths, move.carried, carriedUndone, redraw]);

  // The ring of tools, the active tool's dials and their hints (ADR 0095).
  const objectTools = useObjectTools({ picking, move, place: cell });
  const extraTools = useExtraViewTools();
  const control = useToolControl({
    frame,
    tools: [...objectTools, ...extraTools, ...editing.tools],
    target: editing.target,
  });
  /** How near an edge a click picks it, in pixels of the view (ADR 0095). */
  const edgeShare = () => {
    const element = canvas.current;
    const matrix = lastMatrix.current;
    if (element === null || matrix === null || matrix === undefined) {
      return undefined;
    }
    const rect = element.getBoundingClientRect();
    return edgeShareOnScreen(matrix, [rect.width, rect.height]);
  };
  /** The ray through a point of the window, for picking pieces of path. */
  const rayAtPointer = (clientX: number, clientY: number) => {
    const element = canvas.current;
    const matrix = lastMatrix.current;
    if (element === null || matrix === null) {
      return null;
    }
    const rect = element.getBoundingClientRect();
    const x = ((clientX - rect.left) / Math.max(1, rect.width)) * 2 - 1;
    const y = 1 - ((clientY - rect.top) / Math.max(1, rect.height)) * 2;
    return rayAt(matrix, [x, y]);
  };
  const controlNow = useRef(control);
  controlNow.current = control;

  // Free flight: the camera goes where the keys send it (the keys of the flight, the mouse looks).
  const free = useFlight({
    camera,
    frame,
    redraw,
    blocked: move.on,
    halt: () => {},
    // A room has no ground to look for: the point to turn round is a speed's distance ahead.
    groundAt: () => null,
  });
  const freeNow = useRef(free);
  freeNow.current = free;
  flightScale.current = free.scale;
  const flightButton = useFlightButton(free);

  const drag = useRef<{
    x: number;
    y: number;
    turn: boolean;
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
      turn: event.button === 2,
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
    if (start === null && editing.target === "paths") {
      editing.point(rayAtPointer(event.clientX, event.clientY), edgeShare(), cutNow.current);
      return;
    }
    if (start === null) {
      tip.move(event.clientX, event.clientY, frame);
      const now = performance.now();
      if (now - overChecked.current > 100) {
        overChecked.current = now;
        const over = writesObjects(namesNow.current)
          ? null
          : objectAt(event.clientX, event.clientY);
        tip.set(over === null ? null : (over.name ?? over.model.split("/").pop() ?? null));
      }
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
    if (start.turn || event.shiftKey || event.ctrlKey) {
      camera.current = {
        ...from,
        yaw: from.yaw - dx * 0.008,
        pitch: Math.min(MAX_PITCH, Math.max(MIN_PITCH, from.pitch + dy * 0.006)),
      };
    } else {
      // One pixel moves the view by as much as it covers at the target.
      const perPixel = (2 * Math.tan(FIELD_OF_VIEW / 2) * from.distance) / Math.max(1, height);
      const forward = [Math.sin(from.yaw), Math.cos(from.yaw)];
      const right = [Math.cos(from.yaw), -Math.sin(from.yaw)];
      const along = dy / Math.max(0.35, Math.abs(Math.sin(from.pitch)));
      camera.current = {
        ...from,
        target: [
          from.target[0] - ((right[0] ?? 0) * dx - (forward[0] ?? 0) * along) * perPixel,
          from.target[1] - ((right[1] ?? 0) * dx - (forward[1] ?? 0) * along) * perPixel,
          from.target[2],
        ],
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
    if (start !== null && !start.moved && !start.turn && editing.target === "paths") {
      // On paths a click picks pieces of path, never an object (ADR 0095).
      editing.pick(rayAtPointer(start.x, start.y), pickHowOf(event), edgeShare(), cutNow.current);
      return;
    }
    if (start !== null && !start.moved && !start.turn) {
      // Shift and Ctrl pick as in the lists (ADR 0094).
      const how = pickHowOf(event);
      const rect = canvas.current?.getBoundingClientRect();
      const action =
        rect === undefined
          ? null
          : actionAt(actionHits.current, start.x - rect.left, start.y - rect.top);
      const object =
        action !== null
          ? asAreaObject(action, layer.current?.area ?? null)
          : objectAt(start.x, start.y);
      if (how === "only") {
        onObject?.(object);
      }
      picking.pick(object, how);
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
    if ((action === "view.floorUp" || action === "view.floorDown") && floorNow.current.count > 1) {
      stepFloorNow.current(action === "view.floorUp" ? 1 : -1);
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
    const element = canvas.current;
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
        distance: Math.min(
          8,
          Math.max(MIN_DISTANCE, camera.current.distance * Math.exp(event.deltaY * 0.0012)),
        ),
      };
      redrawNow.current();
    };
    element.addEventListener("wheel", onWheel, { passive: false });
    return () => element.removeEventListener("wheel", onWheel);
  }, []);

  const zoom = (factor: number) => {
    free.stop();
    camera.current = {
      ...camera.current,
      distance: Math.min(8, Math.max(MIN_DISTANCE, camera.current.distance * factor)),
    };
    redraw();
  };

  return (
    <div
      className="map-frame relief-frame"
      ref={frame}
      style={{ background: "#0d0f12" }}
      tabIndex={-1}
    >
      <canvas
        className="map-canvas relief-canvas"
        ref={canvas}
        style={{ width: "100%", height }}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onDoubleClick={onDoubleClick}
        onPointerLeave={tip.hide}
        onContextMenu={(event) => event.preventDefault()}
      />
      <canvas className="action-overlay" ref={overlay} style={{ height }} />
      {tip.node}
      {(failed || state !== "shown") && (
        <p
          className="empty"
          style={{
            position: "absolute",
            inset: 0,
            margin: "auto",
            height: "fit-content",
            textAlign: "center",
          }}
        >
          {failed || state === "missing" ? (
            own.missing(cell)
          ) : (
            <>
              <LoadingMallet size={96} className="loading-centred" />
              {own.loading(cell)}
            </>
          )}
        </p>
      )}
      {control.overlay}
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
              case "floors":
                return (
                  <FloorTool
                    key={id}
                    floor={floor ?? autoFloor}
                    count={floorsCount}
                    all={floorPick === "all"}
                    onStep={stepFloor}
                    onAll={(all) => setFloorPick(all ? "all" : null)}
                  />
                );
              case "page":
                return <Fragment key={id}>{tools}</Fragment>;
              case "cut":
                return <HeightCutTool key={id} on={cutOn} onChange={setCutOn} />;
              case "trees":
                return <TreesTool key={id} />;
              case "names":
                return <NamesTool key={id} places={false} />;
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
              onTop={() => {
                free.stop();
                camera.current = { ...camera.current, yaw: 0, pitch: MAX_PITCH };
                redraw();
              }}
              onFit={() => {
                free.stop();
                camera.current = framed(area);
                redraw();
              }}
              fitLabel={own.fit}
              fly={flightButton}
            />
          }
        />
        {move.on && <MovePanel state={move.panel} />}
        {!move.on && editing.target === "paths" && editing.panel}
        {!move.on && editing.target === "objects" && picked !== null && (
          <div className="relief-object" role="status">
            <ObjectCardHead
              object={picked}
              onClose={picking.clear}
              at={{ type: "interior", cell }}
            />
            {move.recorded !== null && <RecordedNote recorded={move.recorded} />}
            <CardExtras
              restore={
                <RestoreObject
                  object={picked}
                  view={{
                    layer: layer.current,
                    selection: [picked, ...selection.filter((part) => part !== picked)],
                    level: picking.level,
                    setLevel: picking.setLevel,
                    pick: picking.pick,
                    cell,
                  }}
                />
              }
            >
              {objectExtra?.(picked, {
                selection: [picked, ...selection.filter((part) => part !== picked)],
                level,
                layer: layer.current ?? undefined,
                startMove: move.start,
              })}
            </CardExtras>
            <WhatIsHere object={picked} at={{ cell }} />
          </div>
        )}
      </div>
      {cutOn && heights !== null && (
        <HeightCutSlider
          metres={metres}
          span={span}
          onChange={setCutMetres}
          lower={lower}
          onLower={setLowerMetres}
          fade={fadeAbove}
          onFade={setFadeAbove}
        />
      )}
      {children}
      <div className="relief-controls" ref={footRef}>
        <ToggleChip
          on={seeInside}
          onChange={setSeeInside}
          label={own.seeInside}
          hint={own.seeInsideHint}
        />
        {area !== null && (
          <span className="relief-hint">
            {own.count(area.objects.length, progress.done, progress.total)}
          </span>
        )}
        <InfoTip text={own.hint} above />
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

/**
 * Leaves out the sides of surfaces that face away from the camera, or
 * draws both sides. Seen from outside, the walls and ceilings of a room
 * face away and are left out, so that one looks in.
 */
function cull(gl: WebGL2RenderingContext, seeInside: boolean) {
  if (seeInside) {
    gl.enable(gl.CULL_FACE);
    gl.cullFace(gl.BACK);
    gl.frontFace(gl.CCW);
  } else {
    gl.disable(gl.CULL_FACE);
  }
}
