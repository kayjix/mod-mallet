// Two mods' structures at one place, three times through one camera (ADR
// 0050): the place as it is now, with only the first structure, and with
// only the second. A structure is the parts of one mod that hang together
// (`AreaLayer.connected`), starting from the parts of a collision spot.

import { type PointerEvent, type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { useSession } from "./Actions";
import {
  type ActionHit,
  actionAt,
  asAreaObject,
  paintActionPlaces,
  useActionIconsShown,
} from "./action-places";
import { AreaLayer, isFlora, LOOK, type Look, objectKey } from "./area-layer";
import { compareBarTools } from "./bar-tools";
import { useCollisionStepTexts } from "./collision-step-texts";
import type { AreaObject, AreaObjects, ObjectRef } from "./generated/area-objects";
import { colour, lookAt, type Mat4, multiply, perspective, project, type Vec3 } from "./gl";
import { InfoTip } from "./info-tip";
import { LandLayer } from "./land-layer";
import { registerLocator } from "./locate";
import { edgePointer, LOCATE_MS, paintEdgePointer } from "./locate-frame";
import { CELL, drawLabels, type Label } from "./map-places";
import { SelectionTools, useViewSelection } from "./move-mode";
import { writesObjects } from "./names-mode";
import { isGameObject } from "./object-actions";
import { ObjectCardHead } from "./object-card";
import { PathsLayer, type PathsOverlay } from "./paths-layer";
import { cellAt } from "./place-file";
import { pluginName } from "./plugin-names";
import { usePointerTip } from "./pointer-tip";
import { noteSegments, watchView } from "./render-stats";
import { useReviewTexts } from "./review-texts";
import { findSegments, STRUCTURE_REACH, type StageGroup, type StageSegment } from "./segments";
import { pickHowOf } from "./selection";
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
import { drawPathSign, PathIcon, useWalkTexts } from "./walkways";
import { ViewToolbar, WandTool } from "./wand";
import { WhatIsHere } from "./what-is-here";

export type { StageGroup, StageSegment } from "./segments";

/** Where the structures stand: in a worldspace, or in an interior cell. */
export type StagePlace = { type: "exterior"; world: string } | { type: "interior"; cell: string };

export interface CompareStage3DProps {
  place: StagePlace;
  /** The point between the structures, in game units. */
  centre: [number, number, number];
  /**
   * The spots shown, each with the parts its structures start from: the
   * first mod's and the second's. One spot, or all spots of a cluster.
   */
  groups: StageGroup[];
  /** How far from the point the structures reach, in game units. */
  reach?: number;
  /**
   * The parts of the passage shown (ADR 0072), by {@link objectKey}: the
   * structures keep only those and the decor resting on them. None for a
   * place of spots.
   */
  within?: Set<string> | null;
  /** How far around the point objects are read, in game units. */
  radius?: number;
  /** Objects to pick out and frame, by {@link objectKey}, such as one segment's. */
  focus?: string[] | null;
  /** The two mods' names. */
  names: [string, string];
  /** What the patch hides now, by {@link objectKey}. */
  hidden: Set<string>;
  /**
   * The pieces of path characters walk on, by {@link objectKey}: those
   * objects carry a path sign wherever they are drawn (ADR 0051).
   */
  walked?: Map<string, number> | null;
  /** Told about the segments whenever they are known better. */
  onSegments?: (segments: StageSegment[]) => void;
  /**
   * Hides or shows one object from its card, in the words and with the
   * notes of the page; where several are picked, `onPickMany` does it.
   */
  onPick?: (object: AreaObject) => void;
  /** Hides (`hide`) or shows again the objects picked, all at once. */
  onPickMany?: (objects: AreaObject[], hide: boolean) => void;
  /** The repair of paths to show in the views (ADR 0058), if any. */
  paths?: PathsOverlay | null;
  /** More tools for the bar over the views, after the view's own (such as pinning and undo). */
  tools?: ReactNode;
  /**
   * Objects to show, by {@link objectKey}, with what they are: they keep
   * their looks, everything else is dimmed, and the camera frames them,
   * from above where there are many (ADR 0080).
   */
  highlight?: { keys: string[]; label: string } | null;
  /** Shows everything again, from the note over the views. */
  onClearHighlight?: () => void;
  /** Objects lit up while the pointer is on them in a list beside the views, by {@link objectKey}. */
  hover?: string[] | null;
}

/** How long finding the segments rests between two tries while models arrive, in milliseconds. */
const FIND_EVERY = 400;

/** How far around the point objects are read, in game units (about two cells across). */
const RADIUS = CELL;
const FIELD_OF_VIEW = (40 * Math.PI) / 180;
const MIN_PITCH = -0.2;
const MAX_PITCH = 1.55;
const MIN_DISTANCE = 0.005;
const START_DISTANCE = 0.25;

/** The height of the stage, in pixels, where its page does not set one (`.stage3-canvas`). */
const HEIGHT = 420;
/** The angle the camera looks down at the structures from, above the horizon. */
const FRAMING_PITCH = 0.8;

/** The first mod's colour and the second's: blue and orange (Okabe–Ito). */
const FIRST: Vec3 = [0, 0.447, 0.698];
const SECOND: Vec3 = [0.902, 0.624, 0];

interface Camera {
  target: Vec3;
  distance: number;
  yaw: number;
  pitch: number;
}

/** A structure's parts by key, for comparing two findings of it. */
const signature = (parts: AreaObject[]) =>
  parts
    .map((part) => objectKey(part.id.plugin, part.id.localId))
    .sort()
    .join(",");

export function CompareStage3D({
  place,
  centre,
  groups,
  reach = STRUCTURE_REACH,
  within = null,
  radius = RADIUS,
  focus = null,
  names,
  hidden,
  walked = null,
  onSegments,
  onPick,
  onPickMany,
  paths = null,
  tools = null,
  highlight = null,
  onClearHighlight,
  hover = null,
}: CompareStage3DProps) {
  const seeds: [ObjectRef[], ObjectRef[]] = [
    groups.flatMap((group) => group.seeds[0]),
    groups.flatMap((group) => group.seeds[1]),
  ];
  const { api, scannedAt } = useSession();
  const r = useReviewTexts();
  const c = useCollisionStepTexts();
  const w = useWalkTexts();
  const canvas = useRef<HTMLCanvasElement>(null);
  const layer = useRef<AreaLayer | null>(null);
  const land = useRef<LandLayer | null>(null);
  // The repair of paths shown, taken out and laid new (ADR 0058).
  const pathsLayer = useRef<PathsLayer | null>(null);
  const pathsNow = useRef<PathsOverlay | null>(paths);
  pathsNow.current = paths;
  const pending = useRef<number | null>(null);
  const [state, setState] = useState<"loading" | "missing" | "shown">("loading");
  // The markings and the trees, the same in every 3D view (see `view-tools.tsx`).
  const [markings] = useMarkings();
  const [trees] = useTreesShown();
  const [failed, setFailed] = useState(false);
  const structures = useRef<[Set<string>, Set<string>]>([new Set(), new Set()]);
  const [counts, setCounts] = useState<[number, number]>([0, 0]);
  /** The other mods with objects among the structures, with their objects' keys. */
  const [others, setOthers] = useState<{ plugin: string; keys: string[] }[]>([]);
  /** The other mod whose objects are picked out, if any. */
  const [shown, setShown] = useState<string | null>(null);
  /** Whether the camera is being moved: drawn at a lower resolution meanwhile. */
  const moving = useRef(false);
  const settle = useRef<number | undefined>(undefined);
  // What is known of the structures, and whether the camera framed them
  // yet: roughly while models are still read, or for good.
  const known = useRef<{
    signature: string;
    framed: "no" | "rough" | "done";
    done: number;
    at: number;
    /** How long the last try took, in milliseconds. */
    took: number;
  }>({
    signature: "",
    framed: "no",
    done: -1,
    at: 0,
    took: 0,
  });
  /** Whether the user moved the camera, which framing then leaves alone. */
  const moved = useRef(false);
  const centreNow = useRef(centre);
  centreNow.current = centre;
  /** The width of one of the three views over its height. */
  const aspectNow = useRef(0.7);
  const camera = useRef<Camera>({
    target: [centre[0] / CELL, centre[1] / CELL, centre[2] / CELL],
    distance: START_DISTANCE,
    yaw: 0.6,
    pitch: 0.55,
  });
  const toldSegments = useRef(onSegments);
  toldSegments.current = onSegments;
  const reachNow = useRef(reach);
  reachNow.current = reach;
  const withinNow = useRef(within);
  withinNow.current = within;
  const groupsNow = useRef(groups);
  groupsNow.current = groups;
  const markingsNow = useRef(markings);
  markingsNow.current = markings;
  const treesNow = useRef(trees);
  treesNow.current = trees;
  /** The trees, plants and grass of the place, by key. */
  const flora = useRef<Set<string>>(new Set());
  const hiddenNow = useRef(hidden);
  hiddenNow.current = hidden;
  const walkedNow = useRef(walked);
  walkedNow.current = walked;
  /** The path signs over the three views, drawn in 2D after each frame. */
  const signs = useRef<HTMLCanvasElement>(null);
  // The places where characters do something, drawn with the signs (ADR 0069).
  const actionsShown = useActionIconsShown();
  const [namesMode] = useNamesMode();
  const namesNow = useRef(namesMode);
  namesNow.current = namesMode;
  const tip = usePointerTip();
  const frame = useRef<HTMLDivElement>(null);
  const overChecked = useRef(0);
  const actionsShownNow = useRef(actionsShown);
  actionsShownNow.current = actionsShown;
  const actionHits = useRef<ActionHit[]>([]);
  const seedsNow = useRef(seeds);
  seedsNow.current = seeds;
  const highlightKey = highlight === null ? "" : highlight.keys.join(",");
  const highlightNow = useRef<Set<string> | null>(null);
  highlightNow.current = highlight === null ? null : new Set(highlight.keys);
  // Objects located from a list beside the views: where they stand, for
  // the arrow at the edge of a view while they are out of sight.
  const located = useRef<{ at: Vec3; until: number } | null>(null);

  /** How an object looks in view `index`: now, only the first, only the second. */
  const lookIn = (index: 0 | 1 | 2) =>
    lookFor(
      index,
      structures.current,
      markingsNow.current,
      hiddenNow.current,
      treesNow.current ? null : flora.current,
      highlightNow.current,
    );
  const lookNow = useRef(lookIn);
  lookNow.current = lookIn;

  /** Finds the two structures anew once more of the area's models are read. */
  const findStructures = useCallback(() => {
    const current = layer.current;
    const area = current?.area;
    if (current === null || area == null) {
      return;
    }
    const progress = current.progress;
    const complete = progress.done === progress.total;
    // Finding the segments costs; while models still arrive it rests a
    // moment between two tries, and longer where a try takes long, so
    // that the page is not kept busy by it (ADR 0075).
    if (
      progress.done === known.current.done ||
      (!complete &&
        known.current.done >= 0 &&
        Date.now() - known.current.at < Math.max(FIND_EVERY, known.current.took * 4))
    ) {
      return;
    }
    known.current.done = progress.done;
    const started = performance.now();

    const segments = findSegments(
      current,
      area,
      groupsNow.current,
      centreNow.current,
      reachNow.current,
      withinNow.current,
    );
    known.current.took = performance.now() - started;
    noteSegments(known.current.took);
    known.current.at = Date.now();
    const first = [
      ...new Map(
        segments
          .flatMap((segment) => segment.parts[0])
          .map((part) => [objectKey(part.id.plugin, part.id.localId), part]),
      ).values(),
    ];
    const second = [
      ...new Map(
        segments
          .flatMap((segment) => segment.parts[1])
          .map((part) => [objectKey(part.id.plugin, part.id.localId), part]),
      ).values(),
    ];
    const now = `${signature(first)}|${signature(second)}`;
    if (now !== known.current.signature) {
      toldSegments.current?.(segments);
      known.current.signature = now;
      structures.current = [
        new Set(first.map((part) => objectKey(part.id.plugin, part.id.localId))),
        new Set(second.map((part) => objectKey(part.id.plugin, part.id.localId))),
      ];
      setCounts([first.length, second.length]);
      setOthers(othersAmong(area, structures.current, seedsNow.current));
    }
    // The camera frames both structures roughly as soon as they are known,
    // and once more when every model is read, unless the user moved it.
    const wanted = progress.done === progress.total ? "done" : "rough";
    if (!moved.current && known.current.framed !== "done" && known.current.framed !== wanted) {
      const box = boxOf(current, structures.current);
      if (box !== null) {
        known.current.framed = wanted;
        camera.current = framing(box, camera.current, aspectNow.current);
      }
    }
  }, []);

  /**
   * The path sign over each object characters walk on, in each view where
   * it is drawn, while the markings are on.
   */
  const drawSigns = (third: number, tall: number, matrix: Mat4) => {
    const element = signs.current;
    const context = element?.getContext("2d") ?? null;
    if (element === null || context === null) {
      return;
    }
    const ratio = window.devicePixelRatio || 1;
    const wanted = [Math.round(third * 3 * ratio), Math.round(tall * ratio)];
    if (element.width !== wanted[0] || element.height !== wanted[1]) {
      element.width = wanted[0] ?? element.width;
      element.height = wanted[1] ?? element.height;
    }
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    context.clearRect(0, 0, third * 3, tall);
    // The places where characters do something, in each view (ADR 0069).
    const shownArea = layer.current?.area;
    actionHits.current = [];
    if (actionsShownNow.current && shownArea != null) {
      for (const index of [0, 1, 2] as const) {
        const look = lookNow.current(index);
        context.save();
        context.beginPath();
        context.rect(third * index, 0, third, tall);
        context.clip();
        actionHits.current.push(
          ...paintActionPlaces(
            context,
            (point) => {
              const at = project(
                matrix,
                [point[0] / CELL, point[1] / CELL, point[2] / CELL],
                third,
                tall,
              );
              return at === null || at.depth > 1 || at.x < 0 || at.x > third
                ? null
                : { x: at.x + third * index, y: at.y };
            },
            shownArea.actions ?? [],
            {
              moves: () => null,
              hidden: (object) => look(objectKey(object.plugin, object.localId)) === LOOK.ghost,
              skip: (object) => look(objectKey(object.plugin, object.localId)) === LOOK.gone,
              picked: null,
            },
          ),
        );
        context.restore();
      }
    }
    // Located objects out of sight: an arrow at the edge of each view points to them.
    const shownLocated = located.current;
    if (shownLocated !== null && performance.now() < shownLocated.until) {
      const target: Vec3 = [
        shownLocated.at[0] / CELL,
        shownLocated.at[1] / CELL,
        shownLocated.at[2] / CELL,
      ];
      const pointer = edgePointer(matrix, target, third, tall);
      if (pointer !== null) {
        const colour =
          getComputedStyle(element).getPropertyValue("--spot-focus").trim() || "#ffd54a";
        for (const index of [0, 1, 2] as const) {
          context.save();
          context.beginPath();
          context.rect(third * index, 0, third, tall);
          context.clip();
          paintEdgePointer(context, { ...pointer, x: pointer.x + third * index }, colour);
          context.restore();
        }
      }
    }
    // The names of the marked objects, in each view where they are drawn.
    if (writesObjects(namesNow.current) && layer.current !== null) {
      const looks = [lookNow.current(0), lookNow.current(1), lookNow.current(2)] as const;
      for (const index of [0, 1, 2] as const) {
        const labels: Label[] = [];
        for (const { object, marked, centre } of layer.current.shown) {
          if (
            !marked ||
            looks[index](objectKey(object.id.plugin, object.id.localId)) === LOOK.gone
          ) {
            continue;
          }
          const at = project(
            matrix,
            [centre[0] / CELL, centre[1] / CELL, centre[2] / CELL],
            third,
            tall,
          );
          if (at !== null && at.depth <= 1 && at.x >= 0 && at.x <= third) {
            labels.push({
              x: third * index + at.x,
              y: at.y - 10,
              text: object.name ?? object.model.split("/").pop() ?? "",
              strong: true,
            });
          }
        }
        context.save();
        context.beginPath();
        context.rect(third * index, 0, third, tall);
        context.clip();
        drawLabels(context, labels);
        context.restore();
      }
    }
    const walkedHere = walkedNow.current;
    const current = layer.current;
    if (walkedHere == null || walkedHere.size === 0 || current === null || !markingsNow.current) {
      return;
    }
    const looks = [lookNow.current(0), lookNow.current(1), lookNow.current(2)] as const;
    for (const { object, centre } of current.shown) {
      const key = objectKey(object.id.plugin, object.id.localId);
      if (!walkedHere.has(key)) {
        continue;
      }
      for (const index of [0, 1, 2] as const) {
        if (looks[index](key) === LOOK.gone) {
          continue;
        }
        const at = project(
          matrix,
          [centre[0] / CELL, centre[1] / CELL, centre[2] / CELL],
          third,
          tall,
        );
        if (
          at !== null &&
          at.depth <= 1 &&
          at.x >= 0 &&
          at.x <= third &&
          at.y >= 0 &&
          at.y <= tall
        ) {
          context.save();
          context.beginPath();
          context.rect(third * index, 0, third, tall);
          context.clip();
          drawPathSign(context, third * index + at.x, at.y, 18);
          context.restore();
        }
      }
    }
  };
  const drawSignsNow = useRef(drawSigns);
  drawSignsNow.current = drawSigns;

  const draw = useCallback(() => {
    pending.current = null;
    const element = canvas.current;
    const current = layer.current;
    const gl = element?.getContext("webgl2") ?? null;
    if (element === null || gl === null) {
      return;
    }
    findStructures();
    const ratio = Math.min(1.5, window.devicePixelRatio || 1) * (moving.current ? 0.5 : 1);
    const width = Math.max(3, element.clientWidth);
    const tall = Math.max(1, element.clientHeight);
    const wanted = [Math.round(width * ratio), Math.round(tall * ratio)];
    if (element.width !== wanted[0] || element.height !== wanted[1]) {
      element.width = wanted[0] ?? element.width;
      element.height = wanted[1] ?? element.height;
    }
    const third = gl.drawingBufferWidth / 3;
    aspectNow.current = width / 3 / tall;
    const matrix = matrixOf(camera.current, width / 3 / tall);
    const style = getComputedStyle(element);
    const ghost = colour(style.getPropertyValue("--spot-ghost"));
    gl.enable(gl.SCISSOR_TEST);
    gl.enable(gl.DEPTH_TEST);
    for (const index of [0, 1, 2] as const) {
      const left = Math.round(third * index);
      const span = Math.round(third * (index + 1)) - left;
      gl.viewport(left, 0, span, gl.drawingBufferHeight);
      gl.scissor(left, 0, span, gl.drawingBufferHeight);
      const shade = index === 0 ? 0.07 : 0.055;
      gl.clearColor(shade, shade + 0.01, shade + 0.02, 1);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      land.current?.draw(matrix, 1);
      if (current !== null) {
        // Each view keeps its own looks: only what changed is sent to the card.
        current.restyle(lookNow.current(index), index);
        current.draw(matrix, 1, { mark: SECOND, focus: FIRST, ghost }, index);
      }
      pathsLayer.current?.draw(matrix, 1);
    }
    gl.disable(gl.SCISSOR_TEST);
    drawSignsNow.current(width / 3, tall, matrix);
  }, [findStructures]);

  const redraw = useCallback(() => {
    if (pending.current === null) {
      pending.current = window.requestAnimationFrame(draw);
    }
  }, [draw]);
  const redrawNow = useRef(redraw);
  redrawNow.current = redraw;
  // What is picked (ADR 0094): the object clicked and what the magic wand
  // takes along, with its card, as in every other 3D view.
  const picking = useViewSelection(layer, () => redrawNow.current());
  const { selection, card: cardObject } = picking;
  const selectionKey = selection
    .map((part) => objectKey(part.id.plugin, part.id.localId))
    .join(",");
  const drawNow = useRef(draw);
  drawNow.current = draw;

  useEffect(() => {
    pathsLayer.current?.set(paths);
    redraw();
  }, [paths, redraw]);
  // The structures are found as the models arrive, whether or not the
  // stage is drawn just then (a hidden window draws nothing).
  const findNow = useRef(findStructures);
  findNow.current = findStructures;

  // One drawing context with its layers for the life of the stage, made
  // anew after a scan so that nothing read from the setup before stays.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new scan makes new layers.
  useEffect(() => {
    const gl = canvas.current?.getContext("webgl2", { antialias: true }) ?? null;
    if (gl === null) {
      setFailed(true);
      return;
    }
    try {
      layer.current = new AreaLayer(gl, api, () => {
        findNow.current();
        redrawNow.current();
      });
    } catch {
      setFailed(true);
    }
    try {
      pathsLayer.current = new PathsLayer(gl);
      pathsLayer.current.set(pathsNow.current);
    } catch {
      pathsLayer.current = null;
    }
    const unwatch = watchView("compare", gl, () => drawNow.current());
    return () => {
      unwatch();
      layer.current?.dispose();
      layer.current = null;
      pathsLayer.current?.dispose();
      pathsLayer.current = null;
      land.current?.dispose();
      land.current = null;
      if (pending.current !== null) {
        window.cancelAnimationFrame(pending.current);
        pending.current = null;
      }
    };
  }, [api, scannedAt]);

  // What stands around the point, read anew for another place and after a scan.
  const placeKey = place.type === "exterior" ? `w:${place.world}` : `i:${place.cell}`;
  const [cx, cy, cz] = centre;
  // biome-ignore lint/correctness/useExhaustiveDependencies: the place is compared by its key.
  useEffect(() => {
    let gone = false;
    const current = layer.current;
    const gl = canvas.current?.getContext("webgl2") ?? null;
    setState("loading");
    structures.current = [new Set(), new Set()];
    known.current = { signature: "", framed: "no", done: -1, at: 0, took: 0 };
    moved.current = false;
    setCounts([0, 0]);
    camera.current = {
      target: [cx / CELL, cy / CELL, cz / CELL],
      distance: START_DISTANCE,
      yaw: 0.6,
      pitch: 0.55,
    };
    land.current?.dispose();
    land.current = null;
    if (place.type === "exterior" && gl !== null) {
      try {
        land.current = new LandLayer(gl, api, place.world, () => redrawNow.current());
        land.current.load(cx, cy, radius);
      } catch {
        land.current = null;
      }
    }
    const read =
      place.type === "exterior"
        ? api.areaObjects(place.world, cx, cy, radius)
        : api.interiorObjects(place.cell);
    read
      .then((found) => {
        if (gone || current === null) {
          return;
        }
        if (found === null) {
          setState("missing");
          return;
        }
        flora.current = new Set(
          found.objects
            .filter((object) => isFlora(object.model))
            .map((object) => objectKey(object.id.plugin, object.id.localId)),
        );
        current.show(found, lookNow.current(0));
        findNow.current();
        setState("shown");
        redrawNow.current();
      })
      .catch(() => {
        if (!gone) {
          setState("missing");
        }
      });
    return () => {
      gone = true;
    };
  }, [api, placeKey, cx, cy, cz, scannedAt]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: these change how objects look.
  useEffect(() => {
    redraw();
  }, [markings, trees, hidden, walked, actionsShown, namesMode, highlightKey, redraw]);

  // The canvas follows the width of its frame.
  useEffect(() => {
    const element = canvas.current;
    if (element === null) {
      return;
    }
    const observer = new ResizeObserver(() => redrawNow.current());
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const drag = useRef<{
    x: number;
    y: number;
    move: boolean;
    /** Whether the pointer stayed put: a click, not a drag. */
    still: boolean;
    camera: Camera;
  } | null>(null);
  /** The object drawn at a point of the screen, in whichever of the three views. */
  const objectAt = (clientX: number, clientY: number): AreaObject | null => {
    const element = canvas.current;
    const current = layer.current;
    if (element === null || current === null) {
      return null;
    }
    const rect = element.getBoundingClientRect();
    const x = (clientX - rect.left) * (element.width / Math.max(1, rect.width));
    const y =
      element.height - (clientY - rect.top) * (element.height / Math.max(1, rect.height)) - 1;
    const third = element.width / 3;
    const index = Math.min(2, Math.max(0, Math.floor(x / third)));
    const left = Math.round(third * index);
    const span = Math.round(third * (index + 1)) - left;
    const found = current.pick(
      matrixOf(camera.current, span / Math.max(1, element.height)),
      1,
      Math.floor(x - left),
      Math.floor(y),
      span,
      element.height,
      index,
    );
    redraw();
    return found;
  };
  const onPointerDown = (event: PointerEvent<HTMLCanvasElement>) => {
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = {
      x: event.clientX,
      y: event.clientY,
      move: event.button === 2 || event.shiftKey,
      still: true,
      camera: { ...camera.current, target: [...camera.current.target] as Vec3 },
    };
  };
  const onPointerMove = (event: PointerEvent<HTMLCanvasElement>) => {
    const start = drag.current;
    if (start === null) {
      // What the pointer is on is named in a tooltip, unless all names are written.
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
    const dx = event.clientX - start.x;
    const dy = event.clientY - start.y;
    if (Math.abs(dx) + Math.abs(dy) <= 3) {
      return;
    }
    start.still = false;
    moved.current = true;
    moving.current = true;
    const from = start.camera;
    if (!start.move) {
      camera.current = {
        ...from,
        yaw: from.yaw - dx * 0.008,
        pitch: Math.min(MAX_PITCH, Math.max(MIN_PITCH, from.pitch + dy * 0.006)),
      };
    } else {
      const perPixel =
        (2 * Math.tan(FIELD_OF_VIEW / 2) * from.distance) /
        (canvas.current?.clientHeight ?? HEIGHT);
      const forward = [Math.sin(from.yaw), Math.cos(from.yaw)];
      const right = [Math.cos(from.yaw), -Math.sin(from.yaw)];
      camera.current = {
        ...from,
        target: [
          from.target[0] - ((right[0] ?? 0) * dx - (forward[0] ?? 0) * dy) * perPixel,
          from.target[1] - ((right[1] ?? 0) * dx - (forward[1] ?? 0) * dy) * perPixel,
          from.target[2],
        ],
      };
    }
    redraw();
  };
  const onPointerUp = (event: PointerEvent<HTMLCanvasElement>) => {
    const start = drag.current;
    drag.current = null;
    if (start?.still === true && !start.move) {
      const rect = signs.current?.getBoundingClientRect();
      const action =
        rect === undefined
          ? null
          : actionAt(actionHits.current, start.x - rect.left, start.y - rect.top);
      const found =
        action !== null
          ? asAreaObject(action, layer.current?.area ?? null)
          : objectAt(start.x, start.y);
      // Shift and Ctrl pick as in the lists (ADR 0094).
      picking.pick(found, pickHowOf(event));
    }
    rest();
  };
  /** Back to the full resolution a moment after the camera stops. */
  const rest = () => {
    window.clearTimeout(settle.current);
    settle.current = window.setTimeout(() => {
      moving.current = false;
      redrawNow.current();
    }, 180);
  };
  const restNow = useRef(rest);
  restNow.current = rest;

  // The wheel zooms; attached directly so that the page does not scroll.
  useEffect(() => {
    const element = canvas.current;
    if (element === null) {
      return;
    }
    const onWheel = (event: WheelEvent) => {
      event.preventDefault();
      moved.current = true;
      moving.current = true;
      restNow.current();
      camera.current = {
        ...camera.current,
        distance: Math.min(
          4,
          Math.max(MIN_DISTANCE, camera.current.distance * Math.exp(event.deltaY * 0.0012)),
        ),
      };
      redrawNow.current();
    };
    element.addEventListener("wheel", onWheel, { passive: false });
    return () => element.removeEventListener("wheel", onWheel);
  }, []);

  const focusKey = focus === null ? "" : focus.join(",");
  const hoverKey = hover === null ? "" : hover.join(",");
  // biome-ignore lint/correctness/useExhaustiveDependencies: the keys belong to the mod shown.
  useEffect(() => {
    const picked = focusKey === "" ? null : focusKey.split(",");
    const pointed = hoverKey === "" ? null : hoverKey.split(",");
    // What is picked is drawn as picked; the list's pointer comes before it.
    layer.current?.select(
      pointed ??
        (selectionKey === "" ? null : selectionKey.split(",")) ??
        picked ??
        others.find((other) => other.plugin === shown)?.keys ??
        [],
    );
    redraw();
  }, [shown, focusKey, hoverKey, selectionKey, redraw]);
  // A segment picked out is framed.
  useEffect(() => {
    const current = layer.current;
    if (focusKey === "" || current === null) {
      return;
    }
    const box = boxOf(current, [new Set(focusKey.split(",")), new Set()]);
    if (box !== null) {
      camera.current = framing(box, camera.current, aspectNow.current);
      redraw();
    }
  }, [focusKey, redraw]);
  // Objects shown with the rest dimmed are framed: from above where there
  // are many, so that a whole group can be seen at once.
  useEffect(() => {
    const current = layer.current;
    if (highlightKey === "" || current === null) {
      return;
    }
    const keys = new Set(highlightKey.split(","));
    const box = boxOf(current, [keys, new Set()], NEAR_ROOM);
    if (box !== null) {
      const framed = framing(box, camera.current, aspectNow.current);
      camera.current = keys.size > GROUP ? { ...framed, pitch: ABOVE_PITCH } : framed;
      redraw();
    }
  }, [highlightKey, redraw]);
  // Objects located from a list beside the views glow where they stand;
  // the camera stays where the user put it (ADR 0055).
  useEffect(() => {
    let timer: number | undefined;
    const stop = registerLocator((objects, at) => {
      const found = layer.current?.pulse(objects) ?? [];
      const middle = found.length > 0 ? middleOf(found.map((object) => object.position)) : at;
      window.clearTimeout(timer);
      located.current =
        middle == null || middle.length < 3
          ? null
          : {
              at: [middle[0] ?? 0, middle[1] ?? 0, middle[2] ?? 0],
              until: performance.now() + LOCATE_MS,
            };
      redrawNow.current();
      timer = window.setTimeout(() => redrawNow.current(), LOCATE_MS + 50);
    });
    return () => {
      stop();
      window.clearTimeout(timer);
    };
  }, []);

  const fit = () => {
    const current = layer.current;
    const box = current === null ? null : boxOf(current, structures.current);
    if (box !== null) {
      camera.current = framing(box, camera.current, aspectNow.current);
      redraw();
    }
  };

  const labels = [r.viewNow, r.viewOnly(names[0]), r.viewOnly(names[1])];
  return (
    <div className="stage3">
      <ViewToolbar
        tools={compareBarTools({ pageTools: tools !== null }).map((id) => {
          switch (id) {
            case "wand":
              return (
                <WandTool
                  key={id}
                  level={picking.level}
                  onLevel={picking.setLevel}
                  preview={picking.preview}
                  onPreview={picking.setPreviewLevel}
                />
              );
            case "selection":
              return <SelectionTools key={id} selection={selection} onClear={picking.clear} />;
            case "trees":
              return <TreesTool key={id} />;
            case "names":
              return <NamesTool key={id} places={false} />;
            case "actions":
              return <ActionsTool key={id} />;
            case "markings":
              return <MarkingsTool key={id} legend={null} />;
            case "page":
              return (
                <span key={id} className="view-tool stage3-own-tools">
                  {tools}
                </span>
              );
            default:
              return null;
          }
        })}
        camera={
          <CameraTools
            onZoom={(factor) => {
              camera.current = {
                ...camera.current,
                distance: Math.min(4, Math.max(MIN_DISTANCE, camera.current.distance * factor)),
              };
              redraw();
            }}
            onTop={() => {
              camera.current = { ...camera.current, yaw: 0, pitch: MAX_PITCH };
              redraw();
            }}
            onFit={fit}
            fitLabel={r.fit}
          />
        }
      />
      <div className="stage3-frame" ref={frame}>
        <canvas
          ref={canvas}
          className="stage3-canvas"
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerLeave={tip.hide}
          onContextMenu={(event) => event.preventDefault()}
        />
        <canvas ref={signs} className="stage3-walk" />
        {tip.node}
        <div className="stage3-labels" aria-hidden="true">
          {labels.map((label, index) => (
            <span key={label} className="stage3-label" data-view={index}>
              {label}
            </span>
          ))}
        </div>
        {(failed || state !== "shown") && (
          <p className="stage3-state">{failed || state === "missing" ? r.missing : r.loading}</p>
        )}
        {cardObject !== null && (
          <div className="relief-object stage3-card" role="status">
            <ObjectCardHead
              object={cardObject}
              onClose={picking.clear}
              at={
                place.type === "interior"
                  ? { type: "interior", cell: place.cell }
                  : {
                      type: "exterior",
                      world: place.world,
                      x: cellAt(cardObject.position[0]),
                      y: cellAt(cardObject.position[1]),
                    }
              }
            />
            {(onPick !== undefined || onPickMany !== undefined) && (
              <div className="stage3-card-actions">
                <button
                  type="button"
                  className="small"
                  onClick={() => {
                    const isHidden = hidden.has(
                      objectKey(cardObject.id.plugin, cardObject.id.localId),
                    );
                    if (selection.length > 1 && onPickMany !== undefined) {
                      onPickMany(selection, !isHidden);
                    } else {
                      onPick?.(cardObject);
                    }
                  }}
                >
                  {hidden.has(objectKey(cardObject.id.plugin, cardObject.id.localId))
                    ? c.showPicked
                    : c.hidePicked}
                  {selection.length > 1 && ` (${selection.length})`}
                </button>
              </div>
            )}
            <WhatIsHere
              object={cardObject}
              at={place.type === "interior" ? { cell: place.cell } : { world: place.world }}
            />
          </div>
        )}
        {highlight !== null && (
          <p className="stage3-showing" role="status">
            <span>{c.showing(highlight.label)}</span>
            {onClearHighlight !== undefined && (
              <button type="button" className="small" onClick={onClearHighlight}>
                {c.showAll}
              </button>
            )}
          </p>
        )}
      </div>
      <div className="stage3-controls">
        <span className="stage3-swatch" data-side="0">
          {r.parts(names[0], counts[0])}
        </span>
        <span className="stage3-swatch" data-side="1">
          {r.parts(names[1], counts[1])}
        </span>
        {markings && (
          <span className="stage3-legend aside">
            <span className="stage3-key" data-key="hidden" /> {c.legendHidden}
          </span>
        )}
        {markings && walked != null && walked.size > 0 && (
          <span className="stage3-legend aside">
            <PathIcon /> {w.legend}
          </span>
        )}
        {others.length > 0 && <span className="aside">{c.alsoHere}</span>}
        {others.map((other) => (
          <button
            type="button"
            key={other.plugin}
            className="small stage3-other"
            aria-pressed={shown === other.plugin}
            title={r.othersShow(pluginName(other.plugin))}
            onClick={() => setShown(shown === other.plugin ? null : other.plugin)}
          >
            {r.othersCount(pluginName(other.plugin), other.keys.length)}
          </button>
        ))}
        <span className="spacer" />
        <InfoTip text={`${r.stageHint} · ${r.pickHint}`} />
      </div>
    </div>
  );
}

/** The camera's matrix (cells, heights as drawn) for a view `aspect` wide per unit high. */
function matrixOf(view: Camera, aspect: number): Mat4 {
  const level = Math.cos(view.pitch) * view.distance;
  const eye: Vec3 = [
    view.target[0] - Math.sin(view.yaw) * level,
    view.target[1] - Math.cos(view.yaw) * level,
    view.target[2] + Math.sin(view.pitch) * view.distance,
  ];
  return multiply(
    perspective(FIELD_OF_VIEW, aspect, view.distance * 0.02, view.distance * 8 + 2),
    lookAt(eye, view.target, [0, 0, 1]),
  );
}

/** How far around the structures other mods' objects count as being there, in game units (4 m). */
const AROUND = 280;

/**
 * The mods besides the two whose objects stand among the structures (in
 * the box around them, a little wider), the most first: at a town's gate
 * a third and fourth mod may have built there too. The game's own objects
 * and trees do not count.
 */
function othersAmong(
  area: AreaObjects,
  [first, second]: [Set<string>, Set<string>],
  seeds: [ObjectRef[], ObjectRef[]],
): { plugin: string; keys: string[] }[] {
  const inside = area.objects.filter((object) =>
    [first, second].some((set) => set.has(objectKey(object.id.plugin, object.id.localId))),
  );
  if (inside.length === 0) {
    return [];
  }
  const low = [0, 1, 2].map((axis) => Math.min(...inside.map((o) => o.position[axis] ?? 0)));
  const high = [0, 1, 2].map((axis) => Math.max(...inside.map((o) => o.position[axis] ?? 0)));
  const sides = new Set(seeds.flat().map((seed) => seed.plugin.toLowerCase()));
  const found = new Map<string, string[]>();
  for (const object of area.objects) {
    const plugin = object.id.plugin;
    if (sides.has(plugin.toLowerCase()) || isGameObject(object) || isFlora(object.model)) {
      continue;
    }
    const within = [0, 1, 2].every(
      (axis) =>
        (object.position[axis] ?? 0) >= (low[axis] ?? 0) - AROUND &&
        (object.position[axis] ?? 0) <= (high[axis] ?? 0) + AROUND,
    );
    if (within) {
      found.set(plugin, [...(found.get(plugin) ?? []), objectKey(plugin, object.id.localId)]);
    }
  }
  return [...found.entries()]
    .map(([plugin, keys]) => ({ plugin, keys }))
    .sort((a, b) => b.keys.length - a.keys.length || a.plugin.localeCompare(b.plugin));
}

/**
 * How an object looks in view `index` (now, only the first structure,
 * only the second): the other structure left out, what the patch hides as
 * a ghost or left out, the two structures in their colours, and the trees
 * in `flora` left out (unless they are part of a structure).
 */
function lookFor(
  index: 0 | 1 | 2,
  [first, second]: [Set<string>, Set<string>],
  marks: boolean,
  hidden: Set<string>,
  flora: Set<string> | null,
  shownApart: Set<string> | null = null,
): (key: string) => Look {
  const plain = lookPlain(index, [first, second], marks, hidden, flora);
  if (shownApart === null) {
    return plain;
  }
  return (key) => {
    const look = plain(key);
    return shownApart.has(key) || look === LOOK.gone ? look : LOOK.dim;
  };
}

/** How an object looks in view `index` with nothing shown apart (see {@link lookFor}). */
function lookPlain(
  index: 0 | 1 | 2,
  [first, second]: [Set<string>, Set<string>],
  marks: boolean,
  hidden: Set<string>,
  flora: Set<string> | null,
): (key: string) => Look {
  return (key) => {
    const inFirst = first.has(key);
    const inSecond = second.has(key) && !inFirst;
    if (flora?.has(key) && !inFirst && !inSecond) {
      return LOOK.gone;
    }
    if ((index === 1 && inSecond) || (index === 2 && inFirst)) {
      return LOOK.gone;
    }
    const shownAnyway = (index === 1 && inFirst) || (index === 2 && inSecond);
    if (hidden.has(key) && !shownAnyway) {
      return marks ? LOOK.ghost : LOOK.gone;
    }
    if (!marks) {
      return LOOK.plain;
    }
    return inFirst ? LOOK.focus : inSecond ? LOOK.marked : LOOK.plain;
  };
}

/** A box in game units: lowest and highest corner. */
type Box = [Vec3, Vec3];

/**
 * How much room the camera leaves around the structures, in game units
 * (about 12 m): enough to see where they stand, not only themselves.
 */
const ROOM = 850;

/**
 * The box around both structures' parts, from where their models' middles
 * stand, widened by some room around them; none before they are known.
 */
function boxOf(
  layer: AreaLayer,
  [first, second]: [Set<string>, Set<string>],
  room = ROOM,
): Box | null {
  const low: Vec3 = [Infinity, Infinity, Infinity];
  const high: Vec3 = [-Infinity, -Infinity, -Infinity];
  for (const { object, centre } of layer.shown) {
    const key = objectKey(object.id.plugin, object.id.localId);
    if (!first.has(key) && !second.has(key)) {
      continue;
    }
    for (const axis of [0, 1, 2] as const) {
      low[axis] = Math.min(low[axis], centre[axis]);
      high[axis] = Math.max(high[axis], centre[axis]);
    }
  }
  if (!Number.isFinite(low[0])) {
    return null;
  }
  return [
    [low[0] - room, low[1] - room, low[2] - 120],
    [high[0] + room, high[1] + room, high[2] + 120],
  ];
}

/** The room left around objects shown apart, in game units (about 4 m). */
const NEAR_ROOM = 280;

/** From how many objects shown apart on the camera looks at them from above. */
const GROUP = 24;

/** The angle the camera looks down at a group shown apart from: nearly straight down. */
const ABOVE_PITCH = 1.3;

/** The middle of some positions in game units; null for none. */
function middleOf(positions: readonly (readonly number[])[]): number[] | null {
  if (positions.length === 0) {
    return null;
  }
  return [0, 1, 2].map(
    (axis) =>
      positions.reduce((sum, position) => sum + (position[axis] ?? 0), 0) / positions.length,
  );
}

/**
 * The camera turned as before, looking down at an angle at the middle of
 * `box` from far enough that all of it fits into a view `aspect` wide
 * for each unit high.
 */
function framing([low, high]: Box, from: Camera, aspect: number): Camera {
  const middle: Vec3 = [(low[0] + high[0]) / 2, (low[1] + high[1]) / 2, (low[2] + high[2]) / 2];
  const radius = Math.hypot(high[0] - low[0], high[1] - low[1], high[2] - low[2]) / 2;
  const half = FIELD_OF_VIEW / 2;
  const across = Math.atan(Math.tan(half) * Math.max(0.2, aspect));
  const distance = (radius / Math.sin(Math.min(half, across))) * 1.05;
  return {
    ...from,
    target: [middle[0] / CELL, middle[1] / CELL, middle[2] / CELL],
    distance: Math.max(MIN_DISTANCE, distance / CELL),
    pitch: FRAMING_PITCH,
  };
}
