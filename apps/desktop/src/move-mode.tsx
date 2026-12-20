// Picking several objects in the 3D views and moving them together
// (ADR 0094): the selection every view that shows objects keeps, made with
// the magic wand, Shift and Ctrl; the move mode that moves it as one, by
// dragging on the ground or by keys, turning it about its middle; and their
// tools in the shared bar over the views (ADR 0077). A move is recorded as
// one move per object through the decisions (ADR 0081), into the plugin of
// moves like a single move (ADR 0060). The rules are in `selection.ts`.

import {
  ArrowDown,
  ArrowDownToLine,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  ArrowUpToLine,
  RotateCcw,
  RotateCw,
  X,
} from "lucide-react";
import {
  type ReactNode,
  type RefObject,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useDecisions, useSession } from "./Actions";
import { actionPlaceOf } from "./action-places";
import { isLocked } from "./anchor-lookup";
import { generationGuard } from "./apart.ts";
import { type ApartTexts, useApartTexts } from "./apart-texts";
import { type AreaLayer, isGamePlugin, objectKey } from "./area-layer";
import { useCarriedAlong, withAlong } from "./carried-moves";
import { reachLost } from "./carried-paths";
import { thingOf } from "./carry-things.ts";
import type { AreaObject } from "./generated/area-objects";
import type { MovedPaths } from "./generated/moved-paths";
import type { ObjectAnchors } from "./generated/object-anchors";
import type { ObjectRef } from "./generated/rendered-report";
import { followGround, lowestOf, withGround } from "./ground-follow";
import { MovePathsGaps } from "./incomplete-chip";
import { InfoTip } from "./info-tip";
import {
  flightOpen,
  flyKeyOf,
  type KeyAction,
  type KeyPress,
  markMoveModeOpen,
  moveKeyOf,
  nextStep,
  stepOnGround,
  viewKeyOf,
} from "./key-bindings";
import {
  currentBindings,
  currentDirections,
  firstKey,
  moveKeysHint,
  toggleDirections,
  useDirections,
  useKeyBindings,
  useKeyHint,
} from "./key-settings";
import { useKeyTexts } from "./key-texts";
import { LookupUnknown } from "./lookup-unknown";
import {
  AnchorList,
  CollisionBadge,
  moveStep,
  moveTurn,
  STEPS,
  stepLabel,
  TURNS,
  useAnchorsLookup,
  useCarriedPaths,
  useCollisionAfter,
  useWalked,
} from "./move-controls";
import { groupMoves, type Move, moveKeysOf, withMoves } from "./moves";
import { length, useMovesTexts } from "./moves-texts";
import { countKinds, kindOf, type ObjectKind } from "./object-kinds";
import { matchKey, type PatchChoices, pairsOf } from "./patch";
import { mergedRelay, withPathBuild } from "./path-builds";
import { type RelayArea, relayBuild, worldOf } from "./paths-relay";
import { layAfterMove } from "./relay-after.ts";
import {
  cardObjectOf,
  companionsOf,
  draftBy,
  type GroupDraft,
  isStillDraft,
  keepsDraft,
  middleOf,
  type PickHow,
  type PickStep,
  pickStep,
  pressDrags,
  STILL,
  selectionOf,
  summaryOf,
} from "./selection";
import { Select } from "./ui/controls";
import { Icon } from "./ui/icon";
import { BadgeRow, IconBadge, IconToggle, IconValue } from "./ui/icon-badge";
import { ToggleChip, UndoButton } from "./ui/kit";
import {
  AnchorIcon,
  DoorIcon,
  EffectIcon,
  HeadingIcon,
  HouseIcon,
  LeanIcon,
  LightIcon,
  LockIcon,
  MarkerIcon,
  MoveIcon,
  PersonIcon,
  PickedIcon,
  PlantIcon,
  RulerIcon,
  SitIcon,
  SleepIcon,
  TurnIcon,
  UpDownIcon,
  WorkIcon,
} from "./ui/view-icons";
import { useShared } from "./use-shared";
import { useViewControlTexts } from "./view-control-texts";
import { PathIcon } from "./walkways";
import { useLayerArrivals, useWandLevel, type WandPreview } from "./wand";

/** An object's key in the views. */
const keyOfObject = (object: AreaObject) => objectKey(object.id.plugin, object.id.localId);

/** The mod an object belongs to, by name as written: the one that placed it, or the one whose version wins. */
const modOf = (object: AreaObject) =>
  isGamePlugin(object.id.plugin) || object.plugin.toLowerCase() === object.id.plugin.toLowerCase()
    ? object.plugin
    : object.id.plugin;

/** How far around the middle of a group what goes along with it is looked for, in game units (about 30 m). */
const AROUND = 2048;

/** What a view keeps of what is picked in it, made by {@link useViewSelection}. */
export interface ViewSelection {
  /** The magic wand's level, and its change. */
  level: number;
  setLevel: (level: number) => void;
  /** A level pointed at on the wand, and what it would take. */
  preview: WandPreview | null;
  setPreviewLevel: (level: number | null) => void;
  /** Everything picked, each once. */
  selection: AreaObject[];
  /** The clicks that made it. */
  steps: PickStep<AreaObject>[];
  /** The object whose card is shown: the one clicked last while it is picked. */
  card: AreaObject | null;
  /** A click on an object, or on nothing, picking as `how` says. */
  pick: (object: AreaObject | null, how: PickHow) => void;
  /** Picks nothing. */
  clear: () => void;
}

/** The sign of each arrow key of the move pad. */
const ARROW_ICONS = { "↑": ArrowUp, "←": ArrowLeft, "→": ArrowRight, "↓": ArrowDown } as const;

/**
 * What is picked in a 3D view (ADR 0094): the steps of clicks, made anew
 * into a selection whenever the magic wand's level changes or models
 * arrive, drawn as picked in the view; what a level pointed at would take
 * is lit faintly.
 */
export function useViewSelection(
  layer: RefObject<AreaLayer | null>,
  redraw: () => void,
): ViewSelection {
  const [level, setLevel] = useWandLevel();
  const [steps, setSteps] = useState<PickStep<AreaObject>[]>([]);
  const [previewLevel, setPreviewLevel] = useState<number | null>(null);
  const [selection, setSelection] = useState<AreaObject[]>([]);
  const [preview, setPreview] = useState<WandPreview | null>(null);
  const take = (at: number) => (object: AreaObject) =>
    layer.current?.pickWand(object, at) ?? [object];
  const redrawNow = useRef(redraw);
  redrawNow.current = redraw;
  // Models still arriving make the wand take more: what is picked is made
  // anew as they come, so a pick does not stay as small as the place was
  // read when it was made (ADR 0103).
  const arrived = useLayerArrivals(layer.current, steps.length > 0 && level > 0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the layer is read when the steps, the level or its models change.
  useEffect(() => {
    const found = selectionOf(steps, take(level), keyOfObject);
    setSelection(found);
    const card = cardObjectOf(steps, found, keyOfObject);
    const shown = previewLevel === null || card === null ? null : take(previewLevel)(card);
    setPreview(previewLevel === null ? null : { level: previewLevel, parts: shown });
    layer.current?.select(found.map(keyOfObject));
    layer.current?.showChain(shown ?? []);
    redrawNow.current();
  }, [steps, level, previewLevel, arrived]);
  const card = useMemo(() => cardObjectOf(steps, selection, keyOfObject), [steps, selection]);
  const clear = useCallback(() => setSteps([]), []);
  return {
    level,
    setLevel,
    preview,
    setPreviewLevel,
    selection,
    steps,
    card,
    pick: (object, how) => setSteps(pickStep(steps, selection, object, how, keyOfObject)),
    clear,
  };
}

/** What the move mode asks of the view it works in. */
export interface MoveModeView {
  /** Where a point of the window meets the level ground at `height`, in game units. */
  groundAt: (clientX: number, clientY: number, height: number) => [number, number] | null;
  /** The object drawn at a point of the window, if any. */
  objectAt: (clientX: number, clientY: number) => AreaObject | null;
  /** Which way the camera looks along the ground: east is `sin`, north `cos` of it. */
  yaw: () => number;
  /** The height of the land at a point, null where it is not known: what moved objects follow. */
  heightAt?: (x: number, y: number) => number | null;
  /** The height of the water's surface at a point, null where there is none: what floats keeps its height. */
  waterAt?: (x: number, y: number) => number | null;
}

/** What laying the paths anew after a hand move came to. */
interface RelaidAfter {
  area: RelayArea;
  /** Whether it was rated good and taken by itself. */
  taken: boolean;
  reach: { total: number; lost: number } | null;
}

/** A move that was recorded, to tell and to undo once. */
export interface RecordedMove {
  count: number;
  /** How many places that went along there are and how many characters do not reach there; null where not told. */
  reach: { total: number; lost: number } | null;
  /** Whether the paths laid anew were taken by themselves. */
  taken: boolean;
  /** Whether laying the paths anew failed: they stay as they were. */
  relayFailed: boolean;
  undo: () => void;
}

/** The move mode of a view, made by {@link useMoveMode}. */
export interface MoveMode {
  on: boolean;
  start: (against?: ObjectRef[]) => void;
  leave: () => void;
  /** The moves to draw: those decided, with the move being made. */
  drawn: Map<string, Move>;
  /** What the move does to the paths characters walk on (ADR 0096); undefined while asking. */
  carried: MovedPaths | null | undefined;
  /** The pointer and the keys, each true where the move mode took the event. */
  onPointerDown: (event: {
    button: number;
    clientX: number;
    clientY: number;
    shiftKey: boolean;
    ctrlKey: boolean;
    metaKey: boolean;
  }) => boolean;
  onPointerMove: (event: { clientX: number; clientY: number }) => boolean;
  onPointerUp: () => boolean;
  onKeyDown: (event: KeyPress) => boolean;
  /** What the panel shows and does. */
  panel: MovePanelState;
}

/** What {@link MovePanel} shows of a move being made, and what it does. */
export interface MovePanelState {
  selection: AreaObject[];
  draft: GroupDraft;
  /** What goes along without being picked: effects and markers inside what is picked. */
  companions: AreaObject[];
  /**
   * More badges of what the move changes, after those of what moves: such
   * as the paths it carries along. Set by the view, empty where none.
   */
  badges?: ReactNode;
  /** How many picked objects the game relies on staying where they are; undefined while asking. */
  locked: number;
  /** What ties the objects the game may miss where they stand. */
  careful: ObjectAnchors[];
  /** How many pieces of path characters walk on lie on the picked objects; null while asking. */
  walked: number | null;
  /** Whether where characters walk could not be read. */
  walkedFailed: boolean;
  /** Asks where characters walk again. */
  retryWalked: () => void;
  /** Whether what the game relies on could not be read. */
  anchorsFailed: boolean;
  /** The plugins that could not be read, when that is why the ties are not known. */
  anchorsPlugins: string[];
  /** What the move does to the paths (ADR 0096); undefined while asking or still. */
  carried: MovedPaths | null | undefined;
  /** The choices as they would be with the move, to check what it touches. */
  whatIf: PatchChoices;
  moving: AreaObject[];
  against: ObjectRef[] | undefined;
  layer: AreaLayer | null;
  place: string | null;
  interior: boolean;
  step: number;
  setStep: (units: number) => void;
  turn: number;
  setTurn: (degrees: number) => void;
  /** Whether what stands on the land follows it while moving; false where the view has no land. */
  follow: boolean;
  setFollow: (on: boolean) => void;
  /** Moves along the ground forward and right, in steps: along the view or by the compass, as set. */
  nudgeScreen: (forward: number, right: number) => void;
  /** Which way the camera looks along the ground, for the compass. */
  yaw: () => number;
  nudge: (offset: [number, number, number], degrees: number) => void;
  canUndo: boolean;
  undo: () => void;
  record: () => void;
  cancel: () => void;
}

/**
 * The move mode of a 3D view (ADR 0094): on, it moves everything picked
 * together. The move is drawn while it is made and recorded on "Done", one
 * move per object, with what has nothing to draw inside them (fire in a
 * brazier, markers) going along.
 */
export function useMoveMode({
  layer,
  selection,
  steps,
  place,
  interior,
  view,
}: {
  layer: RefObject<AreaLayer | null>;
  selection: AreaObject[];
  /** The clicks that made the selection: a new pick drops the move being made. */
  steps: PickStep<AreaObject>[];
  /** The worldspace or interior cell shown. */
  place: string | null;
  interior: boolean;
  view: MoveModeView;
}): MoveMode & {
  /** The last move recorded, to undo it once. */
  recorded: RecordedMove | null;
} {
  const { api, report, ignored } = useSession();
  const { decisions, setChoices } = useDecisions();
  // The choices as they are now, for what finishes after the user went on.
  const choicesNow = useRef(decisions.choices);
  choicesNow.current = decisions.choices;
  // Stale once the move was undone or another was recorded.
  const laying = useRef(generationGuard());
  const [relaid, setRelaid] = useState<RelaidAfter | null>(null);
  const [relayFailed, setRelayFailed] = useState(false);
  const [on, setOn] = useState(false);
  // While it is open, its keys are the only ones that work (ADR 0104).
  useEffect(() => (on ? markMoveModeOpen() : undefined), [on]);
  const [against, setAgainst] = useState<ObjectRef[] | undefined>(undefined);
  const [draft, setDraft] = useState<GroupDraft>(STILL);
  const [history, setHistory] = useState<GroupDraft[]>([]);
  const [step, setStep] = useShared(moveStep);
  const [turn, setTurn] = useShared(moveTurn);
  const [follow, setFollow] = useShared(followGround);
  const [last, setLast] = useState<{
    before: { object: ObjectRef; move: Move | null }[];
    spots: string[];
  } | null>(null);
  const anchorsLookup = useAnchorsLookup(on ? place : null, selection);
  const anchors = anchorsLookup?.anchors;
  const {
    pieces: walked,
    failed: walkedFailed,
    retry: retryWalked,
  } = useWalked(on ? place : null, interior, selection);
  // The game was asked and could not tell: the flags on the objects stand in, and the panel says so.
  const anchorsFailed = on && place !== null && selection.length > 0 && anchors === null;
  // Without an answer, the placed objects' own flags decide.
  const locked = selection.filter((part) => isLocked(anchors, part)).length;
  const careful = [...(anchors?.values() ?? [])].filter((found) => found.verdict === "careful");
  const draftNow = useRef(draft);
  draftNow.current = draft;
  const drag = useRef<{ from: [number, number]; height: number; start: GroupDraft } | null>(null);

  // What stands on a moved object and has no move of its own goes with it
  // (`carried-moves.ts`): drawn with the moves, and the start of a move of its own.
  const along = useCarriedAlong(api, layer, interior, decisions.choices);
  const base = (object: AreaObject) =>
    decisions.moveOf(object.id) ?? along.get(matchKey(object.id)) ?? null;
  const offsetOf = (object: AreaObject): [number, number, number] | null => {
    const move = base(object);
    return move === null ? null : [move.dx, move.dy, move.dz];
  };
  // The middle the group turns about is taken when the move starts, so
  // that taking an object out does not swing the rest about another point.
  const [origin, setOrigin] = useState<[number, number, number] | null>(null);
  const pivot = on && origin !== null ? origin : middleOf(selection, offsetOf);
  const selectionKey = selection.map(keyOfObject).join(",");
  // What has nothing to draw and stands in what is picked goes along; so
  // does what stands on it: furniture, markers and characters (package 16,
  // `carry.ts`). Asked again when more models are read, and not while a
  // move is being made: what is carried is told from where things stand
  // before it.
  const [modelsRead, setModelsRead] = useState(0);
  useEffect(
    () => (on ? layer.current?.watch(() => setModelsRead((count) => count + 1)) : undefined),
    [on, layer],
  );
  const carriedBefore = useRef<AreaObject[]>([]);
  const carriedFor = useRef("");
  // biome-ignore lint/correctness/useExhaustiveDependencies: the key stands for the selection.
  const companions = useMemo(() => {
    const current = layer.current;
    if (!on || current === null || selection.length === 0) {
      carriedBefore.current = [];
      carriedFor.current = "";
      return carriedBefore.current;
    }
    const cacheKey = `${selectionKey}|${modelsRead}`;
    if (!isStillDraft(draftNow.current) && carriedFor.current === cacheKey) {
      return carriedBefore.current;
    }
    const inside = companionsOf(
      selection,
      current.undrawnNear(pivot, AROUND),
      (object) => current.boxOf(object, base(object)),
      keyOfObject,
      offsetOf,
    );
    const standing = current.carriedAlong(selection, view.heightAt ?? null);
    const known = new Set(inside.map(keyOfObject));
    carriedFor.current = cacheKey;
    carriedBefore.current = [
      ...inside,
      ...standing.filter((object) => !known.has(keyOfObject(object))),
    ];
    return carriedBefore.current;
  }, [on, selectionKey, decisions, modelsRead]);
  const moving = useMemo(() => [...selection, ...companions], [selection, companions]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the pivot and the moves so far follow the selection and the decisions.
  const changes = useMemo(() => {
    const moved = groupMoves(
      moving,
      [pivot[0], pivot[1]],
      draft.offset,
      draft.degrees,
      interior ? place : null,
      base,
    );
    const { heightAt } = view;
    // What stands on the land follows it up and down (ground-follow.ts).
    if (!follow || heightAt === undefined || isStillDraft(draft)) {
      return moved;
    }
    return withGround(moved, moving, base, {
      heightAt,
      waterAt: view.waterAt,
      lowestOf: (object, move) => {
        const box = layer.current?.boxOf(object, move);
        return box === null || box === undefined ? null : lowestOf(box);
      },
    });
  }, [moving, draft, interior, place, decisions, follow]);
  // The paths carried along, once the move rests (ADR 0096).
  const carried = useCarriedPaths(
    on && !isStillDraft(draft) ? place : null,
    interior,
    on && !isStillDraft(draft) ? changes : [],
  );
  const drawn = useMemo(() => {
    const decided = withAlong(moveKeysOf(decisions.choices), along);
    if (!on || isStillDraft(draft)) {
      return decided;
    }
    const next = new Map(decided);
    for (const { object, move } of changes) {
      next.set(matchKey(object), move);
    }
    return next;
  }, [decisions, on, draft, changes, along]);
  const whatIf = useMemo(
    () => (on ? withMoves(decisions.choices, changes) : decisions.choices),
    [on, decisions, changes],
  );

  const leave = () => {
    setOn(false);
    setDraft(STILL);
    setHistory([]);
    setOrigin(null);
    drag.current = null;
  };
  // A move drafted for what was picked is not carried over to a new pick:
  // the new selection starts still. Taking objects out keeps it.
  const stepsBefore = useRef(steps);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only a change of the clicks counts.
  useEffect(() => {
    const before = stepsBefore.current;
    stepsBefore.current = steps;
    if (on && !keepsDraft(before, steps)) {
      setDraft(STILL);
      setHistory([]);
      setOrigin(null);
      drag.current = null;
    }
  }, [steps]);
  // The new selection's middle, once it is made from the new clicks.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the key stands for the selection.
  useEffect(() => {
    if (on && origin === null && selection.length > 0) {
      setOrigin(middleOf(selection, offsetOf));
    }
  }, [on, origin, selectionKey]);
  // Nothing picked, nothing to move.
  // biome-ignore lint/correctness/useExhaustiveDependencies: leaving only sets state.
  useEffect(() => {
    if (on && selection.length === 0) {
      leave();
    }
  }, [on, selection.length]);
  // A new selection forgets what can be undone of the last move.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the key stands for the selection.
  useEffect(() => setLast(null), [selectionKey]);

  const nudge = (offset: [number, number, number], degrees: number) => {
    setHistory([...history, draft]);
    setDraft(draftBy(draft, offset, degrees));
  };
  const nudgeScreen = (forward: number, right: number) => {
    const [east, north] = stepOnGround(currentDirections(), view.yaw(), forward, right);
    nudge([east * step, north * step, 0], 0);
  };
  const undo = () => {
    const previous = history[history.length - 1];
    if (previous !== undefined) {
      setDraft(previous);
      setHistory(history.slice(0, -1));
    }
  };
  const record = () => {
    if (locked > 0) {
      return;
    }
    if (!isStillDraft(draft)) {
      const before = moving.map((object) => ({ object: object.id, move: base(object) }));
      const next = decisions.move(changes);
      // The collisions the move kept both of, to undo with it.
      const spots = Object.keys(next).filter(
        (key) => !(key in decisions.choices) && !key.startsWith("move:"),
      );
      setChoices(next);
      setLast({ before, spots });
      setRelaid(null);
      setRelayFailed(false);
      const ticket = laying.current.next();
      // On the land, the paths are laid anew around the move, as after
      // moving apart: by themselves where rated good, else offered.
      if (place !== null && !interior) {
        layAfterMove({
          api,
          place,
          centre: [pivot[0], pivot[1]],
          parts: changes.map(({ object, move }) => ({
            object,
            from: move.at,
            offset: [move.dx, move.dy, move.dz],
          })),
          conflicts: report?.pathConflicts ?? [],
          stacks: report?.pathStacks ?? [],
          world: report == null ? undefined : worldOf(pairsOf(report, ignored), next),
          asked: changes
            .filter(({ object }) => actionPlaceOf(object) !== null)
            .map(({ object, move }) => ({
              object,
              at: [move.at[0] + move.dx, move.at[1] + move.dy, move.at[2] + move.dz],
            })),
          stale: () => !laying.current.current(ticket),
          onArea: () => undefined,
        })
          .then((result) => {
            if (result === null) {
              return;
            }
            if (result.good) {
              const kept = mergedRelay(choicesNow.current, relayBuild(result.area));
              setChoices(withPathBuild(choicesNow.current, kept, true));
            }
            setRelaid({ area: result.area, taken: result.good, reach: result.reach });
          })
          .catch(() => {
            // The move stands; its paths are not laid anew, and the note says so.
            if (laying.current.current(ticket)) {
              setRelayFailed(true);
            }
          });
      }
    }
    leave();
  };

  const selected = new Set(selection.map(keyOfObject));
  return {
    on,
    start: (others) => {
      if (selection.length > 0) {
        setAgainst(others);
        setOn(true);
        setDraft(STILL);
        setHistory([]);
        setOrigin(null);
      }
    },
    leave,
    drawn,
    carried,
    recorded:
      last === null
        ? null
        : {
            count: last.before.length,
            reach: relaid?.reach ?? null,
            taken: relaid?.taken ?? false,
            relayFailed,
            undo: () => {
              laying.current.next();
              let next = { ...decisions.move(last.before) };
              for (const key of last.spots) {
                delete next[key];
              }
              if (relaid?.taken) {
                next = withPathBuild(next, relayBuild(relaid.area), false);
              }
              setChoices(next);
              setLast(null);
              setRelaid(null);
              setRelayFailed(false);
            },
          },
    onPointerDown: (event) => {
      // With Shift or Ctrl held a press picks, also in the move mode.
      if (!on || event.button !== 0 || !pressDrags(event)) {
        return false;
      }
      const hit = view.objectAt(event.clientX, event.clientY);
      if (hit === null || !selected.has(keyOfObject(hit))) {
        return false;
      }
      const from = view.groundAt(event.clientX, event.clientY, pivot[2]);
      if (from === null) {
        return false;
      }
      drag.current = { from, height: pivot[2], start: draftNow.current };
      return true;
    },
    onPointerMove: (event) => {
      const now = drag.current;
      if (now === null) {
        return false;
      }
      const at = view.groundAt(event.clientX, event.clientY, now.height);
      if (at !== null) {
        setDraft(draftBy(now.start, [at[0] - now.from[0], at[1] - now.from[1], 0]));
      }
      return true;
    },
    onPointerUp: () => {
      const now = drag.current;
      if (now === null) {
        return false;
      }
      drag.current = null;
      const moved = draftNow.current;
      if (
        moved.offset.some((value, axis) => value !== now.start.offset[axis]) ||
        moved.degrees !== now.start.degrees
      ) {
        setHistory((before) => [...before, now.start]);
      }
      return true;
    },
    onKeyDown: (event) => {
      if (!on) {
        return false;
      }
      const found = moveKeyOf(currentBindings(), event);
      if (found === null) {
        return false;
      }
      const big = found.scale;
      switch (found.action) {
        case "move.forward":
          nudgeScreen(big, 0);
          return true;
        case "move.back":
          nudgeScreen(-big, 0);
          return true;
        case "move.left":
          nudgeScreen(0, -big);
          return true;
        case "move.right":
          nudgeScreen(0, big);
          return true;
        case "move.up":
          nudge([0, 0, step * big], 0);
          return true;
        case "move.down":
          nudge([0, 0, -step * big], 0);
          return true;
        case "move.turnLeft":
          nudge([0, 0, 0], -turn * big);
          return true;
        case "move.turnRight":
          nudge([0, 0, 0], turn * big);
          return true;
        case "move.stepSmaller":
          setStep((now) => nextStep(STEPS, now, -1));
          return true;
        case "move.stepBigger":
          setStep((now) => nextStep(STEPS, now, 1));
          return true;
        case "move.directions":
          toggleDirections();
          return true;
        case "move.undo":
          undo();
          return true;
        case "move.done":
          // Records only what may be moved; the panel says why not.
          record();
          return true;
        case "move.cancel":
          leave();
          return true;
        default:
          return false;
      }
    },
    panel: {
      selection,
      draft,
      companions,
      locked,
      careful,
      walked,
      walkedFailed,
      retryWalked,
      anchorsFailed,
      anchorsPlugins: anchorsLookup?.plugins ?? [],
      carried,
      whatIf,
      moving,
      against,
      layer: layer.current,
      place,
      interior,
      step,
      setStep,
      turn,
      setTurn,
      follow: follow && view.heightAt !== undefined,
      setFollow,
      nudgeScreen,
      yaw: view.yaw,
      nudge,
      canUndo: history.length > 0,
      undo,
      record,
      cancel: leave,
    },
  };
}

/**
 * The keys of a view (ADR 0094, 0095), as bound in the settings: Esc
 * picks nothing, G moves what is picked, and in the move mode the keys
 * move it. Taken while the focus is in the view or
 * nowhere (as after a button of its card went away), and the move mode's
 * from anywhere while it is open (ADR 0104); never from a field or the
 * ring of tools, nor Enter and Space from a button, which press it.
 */
export function useViewKeys(
  frame: RefObject<HTMLElement | null>,
  picking: ViewSelection,
  move: MoveMode,
  /** More keys of the view, such as its tool menu (ADR 0095): true where it took the action. */
  onAction?: (action: KeyAction, press: KeyPress) => boolean,
) {
  const now = useRef({ picking, move, onAction });
  now.current = { picking, move, onAction };
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target instanceof HTMLElement ? event.target : null;
      if (
        target?.closest("input, select, textarea, .radial-layer, .height-cut-track") != null ||
        ((event.key === "Enter" || event.key === " ") && target?.closest("button, a") != null)
      ) {
        return;
      }
      const { picking: picked, move: moving, onAction: more } = now.current;
      // While the move mode is open, its keys are its own wherever the
      // focus is: heard first and by nothing else, so that an arrow never
      // also goes to the next spot or back a page (ADR 0104).
      if (moving.on && moving.onKeyDown(event)) {
        event.preventDefault();
        event.stopImmediatePropagation();
        return;
      }
      const active = document.activeElement;
      const element = frame.current;
      if (
        element === null ||
        !(active === null || active === document.body || element.contains(active))
      ) {
        return;
      }
      // While flying, the keys of the flight are its own (not the paths switch, not the ring).
      if (flightOpen() && flyKeyOf(currentBindings(), event) !== null) {
        return;
      }
      const action = viewKeyOf(currentBindings(), event);
      if (action === null) {
        return;
      }
      // Keys other than Esc act only on the view looked at: focused, or under the mouse,
      // so that Space still scrolls the page elsewhere.
      if (
        action !== "view.pickNothing" &&
        !element.contains(active) &&
        !element.matches(":hover")
      ) {
        return;
      }
      if (more?.(action, event) === true) {
        event.preventDefault();
        return;
      }
      if (action === "view.pickNothing" && picked.selection.length > 0) {
        event.preventDefault();
        picked.clear();
      } else if (action === "view.moveMode" && picked.selection.length > 0 && !moving.on) {
        event.preventDefault();
        moving.start();
      }
    };
    // Heard before the keys of the page and the window (ADR 0104).
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [frame]);
}

/** What a picked object is, for its badge. */
const kindOfPicked = (object: AreaObject) =>
  thingOf(object.id)?.kind === "character"
    ? "person"
    : kindOf(object.model, actionPlaceOf(object.id)?.kind ?? null);

/** What goes along without being picked: a marker without a model, else an effect. */
const kindOfCompanion = (object: AreaObject) =>
  thingOf(object.id)?.kind === "character"
    ? "person"
    : kindOf(object.model, actionPlaceOf(object.id)?.kind ?? null, false);

/** The signs of the kinds of objects (ADR 0095). */
export const KIND_ICON: Record<ObjectKind, () => ReactNode> = {
  object: () => <HouseIcon />,
  door: () => <DoorIcon />,
  light: () => <LightIcon />,
  effect: () => <EffectIcon />,
  marker: () => <MarkerIcon />,
  person: () => <PersonIcon />,
  sit: () => <SitIcon />,
  lean: () => <LeanIcon />,
  sleep: () => <SleepIcon />,
  work: () => <WorkIcon />,
  plant: () => <PlantIcon />,
};

/**
 * The tools of picking and moving in the bar over a view (ADR 0095): the
 * switch of the move mode, and a badge with how many objects are picked
 * with a way to pick none. The badge keeps its place while nothing is
 * picked, so that the tools after it never move.
 */
export function SelectionTools({
  selection,
  onClear,
  move,
}: {
  selection: AreaObject[];
  onClear: () => void;
  /** The view's move mode; a view without one shows no button for it. */
  move?: MoveMode;
}) {
  const m = useMovesTexts();
  const pickNothingKey = useKeyHint("view.pickNothing");
  const c = useViewControlTexts();
  const count = selection.length;
  const kinds = countKinds(selection, kindOfPicked).map(({ kind, count: some }) =>
    c.kinds[kind](some),
  );
  return (
    <>
      {move !== undefined && (
        <span className="view-tool move-tool">
          <IconToggle
            on={move.on}
            onChange={(on) => (on ? move.start() : move.leave())}
            icon={<MoveIcon />}
            label={`${m.moveMode}: ${count === 0 && !move.on ? m.moveModeEmpty : m.moveModeHint}`}
            disabled={count === 0 && !move.on}
          />
        </span>
      )}
      <span className="view-tool picked-tool" data-empty={count === 0 || undefined}>
        <IconBadge
          icon={<PickedIcon />}
          count={count}
          label={`${c.pickedAll(count, kinds)}. ${m.pickHint}`}
        />
        <button
          type="button"
          className="small quiet picked-clear"
          title={`${m.clearPicked}${pickNothingKey}`}
          aria-label={`${m.clearPicked}${pickNothingKey}`}
          disabled={count === 0}
          onClick={onClear}
        >
          <Icon of={X} />
        </button>
      </span>
    </>
  );
}

/** Which badge of the move panel has its words open below the panel. */
type Opened = "locked" | "careful" | "walked" | "carried" | null;

/**
 * What a move being made does, and its controls, in place of the object's
 * card while the move mode is on (ADR 0095): badges of what moves, the
 * controls, and below them badges of how far it went and what to mind.
 * The controls come first and the panel keeps its width, so that nothing
 * a move changes makes them jump; the words are in the badges' tooltips.
 */
export function MovePanel({ state }: { state: MovePanelState }) {
  const m = useMovesTexts();
  const c = useViewControlTexts();
  const { lang } = useSession();
  const { selection, draft, locked, careful, walked, carried } = state;
  const { walkedFailed, retryWalked, anchorsFailed, anchorsPlugins } = state;
  const carriedLine =
    carried === undefined || carried === null ? { lost: 0, longer: 0 } : reachLost(carried);
  const [opened, setOpened] = useState<Opened>(null);
  const summary = summaryOf(selection, draft, modOf, state.companions.length);
  const still = isStillDraft(draft);
  const collision = useCollisionAfter(state.layer, state.moving, state.whatIf, state.against);
  const open = (which: Exclude<Opened, null>) => setOpened(opened === which ? null : which);
  const said = m.groupSummary(summary);
  const turn = summary.turn;
  const k = useKeyTexts();
  const [bindings] = useKeyBindings();
  const [directions, setDirections] = useDirections();
  const compass = directions === "compass";
  const key = (action: KeyAction) => {
    const first = keyLabelOf(bindings, action, k);
    return first === "" ? "" : ` (${first})`;
  };
  return (
    <section className="relief-object move-panel" aria-label={m.moveMode}>
      <div className="relief-object-head">
        <strong className="move-panel-title">
          <MoveIcon />
          {m.moveMode}
        </strong>
        <InfoTip text={`${m.moveModeHint} ${m.dragHint} ${moveKeysHint(bindings, k)}`} />
      </div>
      <BadgeRow label={said}>
        {countKinds(selection, kindOfPicked).map(({ kind, count }) => (
          <IconBadge
            key={kind}
            icon={KIND_ICON[kind]()}
            count={count}
            label={c.pickedKind(c.kinds[kind](count))}
          />
        ))}
        {countKinds(state.companions, kindOfCompanion).map(({ kind, count }) => (
          <IconBadge
            key={`along-${kind}`}
            icon={KIND_ICON[kind]()}
            count={`+${count}`}
            label={c.alongKind(c.kinds[kind](count))}
          />
        ))}
        {state.badges}
      </BadgeRow>
      <div className="move-pad">
        <fieldset className="move-arrows">
          {(
            [
              {
                label: compass ? m.north : m.forward,
                action: "move.forward",
                text: "↑",
                go: [1, 0],
              },
              { label: compass ? m.west : m.left, action: "move.left", text: "←", go: [0, -1] },
              { label: compass ? m.east : m.right, action: "move.right", text: "→", go: [0, 1] },
              {
                label: compass ? m.south : m.backward,
                action: "move.back",
                text: "↓",
                go: [-1, 0],
              },
            ] as const
          ).map((arrow) => (
            <button
              key={arrow.text}
              type="button"
              className="small move-arrow"
              data-direction={arrow.text}
              title={`${arrow.label}${key(arrow.action)}`}
              aria-label={arrow.label}
              onClick={() => state.nudgeScreen(arrow.go[0], arrow.go[1])}
            >
              <Icon of={ARROW_ICONS[arrow.text]} />
            </button>
          ))}
          <CompassButton
            yaw={state.yaw}
            compass={compass}
            label={`${k.directions}: ${compass ? k.directionsCompass : k.directionsView}${key("move.directions")}. ${k.directionsHint}`}
            north={k.compassNorth}
            onToggle={() => setDirections(compass ? "view" : "compass")}
          />
        </fieldset>
        <fieldset className="move-column">
          <button
            type="button"
            className="small"
            title={`${m.up}${key("move.up")}`}
            aria-label={m.up}
            onClick={() => state.nudge([0, 0, state.step], 0)}
          >
            <Icon of={ArrowUpToLine} />
          </button>
          <button
            type="button"
            className="small"
            title={`${m.down}${key("move.down")}`}
            aria-label={m.down}
            onClick={() => state.nudge([0, 0, -state.step], 0)}
          >
            <Icon of={ArrowDownToLine} />
          </button>
        </fieldset>
        <fieldset className="move-column">
          <button
            type="button"
            className="small"
            title={`${m.turnLeft}${key("move.turnLeft")}`}
            aria-label={m.turnLeft}
            onClick={() => state.nudge([0, 0, 0], -state.turn)}
          >
            <Icon of={RotateCcw} />
          </button>
          <button
            type="button"
            className="small"
            title={`${m.turnRight}${key("move.turnRight")}`}
            aria-label={m.turnRight}
            onClick={() => state.nudge([0, 0, 0], state.turn)}
          >
            <Icon of={RotateCw} />
          </button>
        </fieldset>
        <div className="move-steps">
          <label title={`${m.step}${key("move.stepSmaller")}${key("move.stepBigger")}`}>
            <RulerIcon />
            <span className="visually-hidden">{m.step}</span>
            <Select
              value={state.step}
              onChange={(event) => state.setStep(Number(event.target.value))}
            >
              {STEPS.map((units) => (
                <option key={units} value={units}>
                  {stepLabel(units, lang)}
                </option>
              ))}
            </Select>
          </label>
          <label title={m.turnStep}>
            <TurnIcon />
            <span className="visually-hidden">{m.turnStep}</span>
            <Select
              value={state.turn}
              onChange={(event) => state.setTurn(Number(event.target.value))}
            >
              {TURNS.map((degrees) => (
                <option key={degrees} value={degrees}>
                  {degrees}°
                </option>
              ))}
            </Select>
          </label>
          <ToggleChip
            on={state.follow}
            onChange={state.setFollow}
            label={m.followGround}
            hint={m.followGroundHint}
          />
        </div>
      </div>
      <span className="relief-object-buttons">
        <UndoButton disabled={!state.canUndo} onClick={state.undo} />
        <button type="button" className="small" onClick={state.cancel}>
          {m.cancel}
        </button>
        <button
          type="button"
          className="small primary"
          title={locked > 0 ? m.lockedTakeOut(locked) : m.recordHint}
          disabled={locked > 0}
          onClick={state.record}
        >
          {m.record}
        </button>
      </span>
      <BadgeRow label={said}>
        <span className="move-readout" title={said} role="status" aria-label={said}>
          <IconValue
            icon={<HeadingIcon degrees={summary.heading === null ? null : bearingOf(draft)} />}
            value={length(summary.along, lang)}
            label={`${c.heading}: ${said}`}
          />
          <IconValue
            icon={<UpDownIcon />}
            value={`${summary.up < 0 ? "−" : summary.up > 0 ? "+" : ""}${length(summary.up, lang)}`}
            label={c.height}
            width={7}
          />
          <IconValue
            icon={<TurnIcon back={turn < 0} />}
            value={`${Math.abs(turn)}°`}
            label={c.turned}
            width={4}
          />
        </span>
        {locked > 0 && (
          <IconBadge
            icon={<LockIcon />}
            count={locked}
            tone="warning"
            label={m.lockedTakeOut(locked)}
            open={opened === "locked"}
            onClick={() => open("locked")}
          />
        )}
        {careful.length > 0 && (
          <IconBadge
            icon={<AnchorIcon />}
            count={careful.length}
            tone="warning"
            label={m.careful}
            open={opened === "careful"}
            onClick={() => open("careful")}
          />
        )}
        {walked !== null && walked > 0 && (
          <IconBadge
            icon={<PathIcon />}
            count={walked}
            tone="warning"
            label={m.walked(walked)}
            open={opened === "walked"}
            onClick={() => open("walked")}
          />
        )}
        {carried !== undefined && carried !== null && (
          <IconBadge
            icon={<PathIcon />}
            count={carried.carried > 0 ? carried.carried : undefined}
            tone={carriedLine.lost > 0 || carried.open > 0 ? "warning" : "ok"}
            label={m.carried({ ...carried, ...carriedLine })}
            open={opened === "carried"}
            onClick={() => open("carried")}
          />
        )}
        {!still && <CollisionBadge collision={collision} />}
      </BadgeRow>
      {carried !== undefined && carried !== null && <MovePathsGaps paths={carried} />}
      {walkedFailed && <LookupUnknown what="walks" lang={lang} onRetry={retryWalked} />}
      {anchorsFailed && <LookupUnknown what="anchors" lang={lang} plugins={anchorsPlugins} />}
      {opened === "locked" && locked > 0 && (
        <p className="aside relief-object-warning">{m.lockedTakeOut(locked)}</p>
      )}
      {opened === "careful" && careful.length > 0 && <AnchorList careful={careful} />}
      {opened === "walked" && walked !== null && walked > 0 && (
        <p className="aside relief-object-warning move-walked">{m.walked(walked)}</p>
      )}
      {opened === "carried" && carried !== undefined && carried !== null && (
        <p className="aside move-carried" role="status">
          {m.carried({ ...carried, ...carriedLine })}
        </p>
      )}
    </section>
  );
}

/** The first key of an action for people, or nothing. */
function keyLabelOf(
  bindings: ReturnType<typeof useKeyBindings>[0],
  action: KeyAction,
  k: ReturnType<typeof useKeyTexts>,
): string {
  return firstKey(bindings, action, k);
}

/** Which way the camera looks along the ground, followed while shown, in whole degrees. */
function useYawDegrees(yaw: () => number): number {
  const [degrees, setDegrees] = useState(() => Math.round((yaw() * 180) / Math.PI));
  const read = useRef(yaw);
  read.current = yaw;
  useEffect(() => {
    let frame = 0;
    const follow = () => {
      const now = Math.round((read.current() * 180) / Math.PI);
      setDegrees((before) => (before === now ? before : now));
      frame = window.requestAnimationFrame(follow);
    };
    frame = window.requestAnimationFrame(follow);
    return () => window.cancelAnimationFrame(frame);
  }, []);
  return degrees;
}

/**
 * The compass between the arrows (ADR 0095): its needle shows where north
 * is in the view as the camera turns. A click switches the arrows between
 * along the view and by the compass; by the compass the ring is filled and
 * north is lit.
 */
function CompassButton({
  yaw,
  compass,
  label,
  north,
  onToggle,
}: {
  yaw: () => number;
  compass: boolean;
  label: string;
  north: string;
  onToggle: () => void;
}) {
  const degrees = useYawDegrees(yaw);
  return (
    <button
      type="button"
      className="move-compass"
      aria-pressed={compass}
      title={label}
      aria-label={label}
      onClick={onToggle}
    >
      <svg viewBox="0 0 32 32" aria-hidden="true">
        <circle className="move-compass-ring" cx="16" cy="16" r="14" />
        <g transform={`rotate(${-degrees} 16 16)`}>
          <path className="move-compass-north" d="M16 9l3.5 7h-7z" />
          <path className="move-compass-south" d="M16 24l3.5-8h-7z" />
          <text className="move-compass-n" x="16" y="8" textAnchor="middle">
            {north}
          </text>
        </g>
      </svg>
    </button>
  );
}

/** Which way a draft goes, in degrees clockwise from north. */
function bearingOf(draft: GroupDraft): number {
  return ((Math.atan2(draft.offset[0], draft.offset[1]) * 180) / Math.PI + 360) % 360;
}

/** After a move was recorded: how many objects moved, and undoing it once. */
export function RecordedNote({ recorded }: { recorded: RecordedMove }) {
  const m = useMovesTexts();
  const a: ApartTexts = useApartTexts();
  const { reach } = recorded;
  return (
    <>
      <p className="aside move-recorded" role="status">
        {m.recorded(recorded.count)} <UndoButton label={m.undoRecorded} onClick={recorded.undo} />
      </p>
      {recorded.relayFailed && (
        <p className="aside move-recorded" role="status">
          {a.relayFailed}
        </p>
      )}
      {reach !== null && reach.total > 0 && (
        <p className="aside move-recorded" role="status">
          {(recorded.taken ? a.reachLaid : a.reachOffered)(reach.total, reach.lost)}
        </p>
      )}
    </>
  );
}
