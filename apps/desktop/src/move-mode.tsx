// Picking several objects in the 3D views and moving them together
// (ADR 0094): the selection every view that shows objects keeps, made with
// the magic wand, Shift and Ctrl; the move mode that moves it as one, by
// dragging on the ground or by keys, turning it about its middle; and their
// tools in the shared bar over the views (ADR 0077). A move is recorded as
// one move per object through the decisions (ADR 0081), into the plugin of
// moves like a single move (ADR 0060). The rules are in `selection.ts`.

import { type RefObject, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useDecisions } from "./Actions";
import { type AreaLayer, isGamePlugin, objectKey } from "./area-layer";
import type { AreaObject } from "./generated/area-objects";
import type { ObjectAnchors } from "./generated/object-anchors";
import type { ObjectRef } from "./generated/rendered-report";
import { InfoTip } from "./info-tip";
import {
  AnchorList,
  CollisionLine,
  STEPS,
  stepLabel,
  TURNS,
  useAnchorsOf,
  useWalked,
} from "./move-controls";
import { groupMoves, type Move, moveKeysOf, withMoves } from "./moves";
import { useMovesTexts } from "./moves-texts";
import { matchKey, type PatchChoices } from "./patch";
import {
  cardObjectOf,
  companionsOf,
  draftBy,
  type GroupDraft,
  isStillDraft,
  middleOf,
  type PickHow,
  type PickStep,
  pickStep,
  STILL,
  selectionOf,
  summaryOf,
} from "./selection";
import { ToggleChip, UndoButton } from "./ui/kit";
import { useWandLevel, type WandPreview } from "./wand";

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
  /** The object whose card is shown: the one clicked last while it is picked. */
  card: AreaObject | null;
  /** A click on an object, or on nothing, picking as `how` says. */
  pick: (object: AreaObject | null, how: PickHow) => void;
  /** Picks nothing. */
  clear: () => void;
}

/**
 * What is picked in a 3D view (ADR 0094): the steps of clicks, made anew
 * into a selection whenever the magic wand's level changes, drawn as
 * picked in the view; what a level pointed at would take is lit faintly.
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
  const take = (at: number) => (object: AreaObject) => layer.current?.wand(object, at) ?? [object];
  const redrawNow = useRef(redraw);
  redrawNow.current = redraw;
  // biome-ignore lint/correctness/useExhaustiveDependencies: the layer is read when the steps or the level change.
  useEffect(() => {
    const found = selectionOf(steps, take(level), keyOfObject);
    setSelection(found);
    const card = cardObjectOf(steps, found, keyOfObject);
    const shown = previewLevel === null || card === null ? null : take(previewLevel)(card);
    setPreview(previewLevel === null ? null : { level: previewLevel, parts: shown });
    layer.current?.select(found.map(keyOfObject));
    layer.current?.showChain(shown ?? []);
    redrawNow.current();
  }, [steps, level, previewLevel]);
  const card = useMemo(() => cardObjectOf(steps, selection, keyOfObject), [steps, selection]);
  const clear = useCallback(() => setSteps([]), []);
  return {
    level,
    setLevel,
    preview,
    setPreviewLevel,
    selection,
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
}

/** The move mode of a view, made by {@link useMoveMode}. */
export interface MoveMode {
  on: boolean;
  start: (against?: ObjectRef[]) => void;
  leave: () => void;
  /** The moves to draw: those decided, with the move being made. */
  drawn: Map<string, Move>;
  /** The pointer and the keys, each true where the move mode took the event. */
  onPointerDown: (event: { button: number; clientX: number; clientY: number }) => boolean;
  onPointerMove: (event: { clientX: number; clientY: number }) => boolean;
  onPointerUp: () => boolean;
  onKeyDown: (event: { key: string; shiftKey: boolean }) => boolean;
  /** What the panel shows and does. */
  panel: MovePanelState;
}

/** What {@link MovePanel} shows of a move being made, and what it does. */
export interface MovePanelState {
  selection: AreaObject[];
  draft: GroupDraft;
  companions: number;
  /** How many picked objects the game relies on staying where they are; undefined while asking. */
  locked: number;
  /** What ties the objects the game may miss where they stand. */
  careful: ObjectAnchors[];
  /** How many pieces of path characters walk on lie on the picked objects; null while asking. */
  walked: number | null;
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
  /** Moves along the ground relative to the camera: forward and right, in steps. */
  nudgeScreen: (forward: number, right: number) => void;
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
  place,
  interior,
  view,
}: {
  layer: RefObject<AreaLayer | null>;
  selection: AreaObject[];
  /** The worldspace or interior cell shown. */
  place: string | null;
  interior: boolean;
  view: MoveModeView;
}): MoveMode & {
  /** The last move recorded, to undo it once. */
  recorded: { count: number; undo: () => void } | null;
} {
  const { decisions, setChoices } = useDecisions();
  const [on, setOn] = useState(false);
  const [against, setAgainst] = useState<ObjectRef[] | undefined>(undefined);
  const [draft, setDraft] = useState<GroupDraft>(STILL);
  const [history, setHistory] = useState<GroupDraft[]>([]);
  const [step, setStep] = useState(STEPS[1] ?? 35);
  const [turn, setTurn] = useState(TURNS[1] ?? 5);
  const [last, setLast] = useState<{
    before: { object: ObjectRef; move: Move | null }[];
    spots: string[];
  } | null>(null);
  const anchors = useAnchorsOf(on ? place : null, selection);
  const walked = useWalked(on ? place : null, interior, selection);
  // Without an answer, the placed objects' own flags decide.
  const locked = selection.filter((part, index) =>
    anchors === null || anchors === undefined
      ? part.anchored === true
      : anchors[index]?.verdict === "locked",
  ).length;
  const careful = (anchors ?? []).filter((found) => found.verdict === "careful");
  const draftNow = useRef(draft);
  draftNow.current = draft;
  const drag = useRef<{ from: [number, number]; height: number; start: GroupDraft } | null>(null);

  const base = (object: AreaObject) => decisions.moveOf(object.id);
  const offsetOf = (object: AreaObject): [number, number, number] | null => {
    const move = base(object);
    return move === null ? null : [move.dx, move.dy, move.dz];
  };
  const pivot = middleOf(selection, offsetOf);
  const selectionKey = selection.map(keyOfObject).join(",");
  // What has nothing to draw and stands in what is picked goes along.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the key stands for the selection.
  const companions = useMemo(() => {
    const current = layer.current;
    if (!on || current === null || selection.length === 0) {
      return [];
    }
    return companionsOf(
      selection,
      current.undrawnNear(pivot, AROUND),
      (object) => current.boxOf(object, base(object)),
      keyOfObject,
    );
  }, [on, selectionKey, decisions]);
  const moving = useMemo(() => [...selection, ...companions], [selection, companions]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the pivot and the moves so far follow the selection and the decisions.
  const changes = useMemo(
    () =>
      groupMoves(
        moving,
        [pivot[0], pivot[1]],
        draft.offset,
        draft.degrees,
        interior ? place : null,
        base,
      ),
    [moving, draft, interior, place, decisions],
  );
  const drawn = useMemo(() => {
    const decided = moveKeysOf(decisions.choices);
    if (!on || isStillDraft(draft)) {
      return decided;
    }
    const next = new Map(decided);
    for (const { object, move } of changes) {
      next.set(matchKey(object), move);
    }
    return next;
  }, [decisions, on, draft, changes]);
  const whatIf = useMemo(
    () => (on ? withMoves(decisions.choices, changes) : decisions.choices),
    [on, decisions, changes],
  );

  const leave = () => {
    setOn(false);
    setDraft(STILL);
    setHistory([]);
    drag.current = null;
  };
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
    const yaw = view.yaw();
    const [fx, fy] = [Math.sin(yaw), Math.cos(yaw)];
    const [rx, ry] = [Math.cos(yaw), -Math.sin(yaw)];
    nudge([(fx * forward + rx * right) * step, (fy * forward + ry * right) * step, 0], 0);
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
      }
    },
    leave,
    drawn,
    recorded:
      last === null
        ? null
        : {
            count: last.before.length,
            undo: () => {
              const next = { ...decisions.move(last.before) };
              for (const key of last.spots) {
                delete next[key];
              }
              setChoices(next);
              setLast(null);
            },
          },
    onPointerDown: (event) => {
      if (!on || event.button !== 0) {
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
      const big = event.shiftKey ? 5 : 1;
      switch (event.key) {
        case "ArrowUp":
          nudgeScreen(big, 0);
          return true;
        case "ArrowDown":
          nudgeScreen(-big, 0);
          return true;
        case "ArrowLeft":
          nudgeScreen(0, -big);
          return true;
        case "ArrowRight":
          nudgeScreen(0, big);
          return true;
        case "PageUp":
          nudge([0, 0, step * big], 0);
          return true;
        case "PageDown":
          nudge([0, 0, -step * big], 0);
          return true;
        case "q":
        case "Q":
          nudge([0, 0, 0], -turn * big);
          return true;
        case "e":
        case "E":
          nudge([0, 0, 0], turn * big);
          return true;
        case "Enter":
          // Records only what may be moved; the panel says why not.
          record();
          return true;
        case "Escape":
          leave();
          return true;
        default:
          return false;
      }
    },
    panel: {
      selection,
      draft,
      companions: companions.length,
      locked,
      careful,
      walked,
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
      nudgeScreen,
      nudge,
      canUndo: history.length > 0,
      undo,
      record,
      cancel: leave,
    },
  };
}

/**
 * The keys of a view (ADR 0094): Esc picks nothing, and in the move mode
 * the keys move what is picked. Taken while the focus is in the view or
 * nowhere (as after a button of its card went away); never from a field,
 * nor Enter and Space from a button, which press it.
 */
export function useViewKeys(
  frame: RefObject<HTMLElement | null>,
  picking: ViewSelection,
  move: MoveMode,
) {
  const now = useRef({ picking, move });
  now.current = { picking, move };
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target instanceof HTMLElement ? event.target : null;
      if (
        target?.closest("input, select, textarea") != null ||
        ((event.key === "Enter" || event.key === " ") && target?.closest("button, a") != null)
      ) {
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
      const { picking: picked, move: moving } = now.current;
      if (moving.onKeyDown(event)) {
        event.preventDefault();
        return;
      }
      if (event.key === "Escape" && picked.selection.length > 0) {
        event.preventDefault();
        picked.clear();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [frame]);
}

/** Four arrows outward: the sign of moving. */
function MoveIcon() {
  return (
    <svg className="move-icon" viewBox="0 0 24 24" aria-hidden="true">
      <path d="M12 3v18M3 12h18" />
      <path d="M9 6l3-3 3 3M9 18l3 3 3-3M6 9l-3 3 3 3M18 9l3 3-3 3" />
    </svg>
  );
}

/**
 * The tools of picking and moving in the bar over a view: how many objects
 * are picked, with a way to pick none, and the switch of the move mode.
 */
export function SelectionTools({
  selection,
  onClear,
  move,
}: {
  selection: AreaObject[];
  onClear: () => void;
  move: MoveMode;
}) {
  const m = useMovesTexts();
  const count = selection.length;
  return (
    <>
      <span className="view-tool move-tool">
        <ToggleChip
          on={move.on}
          onChange={(on) => (on ? move.start() : move.leave())}
          icon={<MoveIcon />}
          label={m.moveMode}
          hint={count === 0 && !move.on ? m.moveModeEmpty : m.moveModeHint}
          disabled={count === 0 && !move.on}
        />
      </span>
      {count > 0 && (
        <span className="view-tool picked-tool" role="status">
          <span className="picked-count">{m.picked(count)}</span>
          <button
            type="button"
            className="small quiet"
            title={m.clearPicked}
            aria-label={m.clearPicked}
            onClick={onClear}
          >
            ✕
          </button>
          <InfoTip text={m.pickHint} />
        </span>
      )}
    </>
  );
}

/**
 * What a move being made does, and its controls, in place of the object's
 * card while the move mode is on: one line saying what moves how far, the
 * offset in numbers, warnings where characters walk or the game relies on
 * an object, what it touches afterwards, and Undo, Cancel and Done.
 */
export function MovePanel({ state }: { state: MovePanelState }) {
  const m = useMovesTexts();
  const { selection, draft, locked, careful, walked } = state;
  const summary = summaryOf(selection, draft, modOf, state.companions);
  const still = isStillDraft(draft);
  return (
    <section className="relief-object move-panel" aria-label={m.moveMode}>
      <div className="relief-object-head">
        <strong>{m.moveMode}</strong>
        <InfoTip text={m.moveModeHint} />
      </div>
      <p className="move-summary" role="status">
        {m.groupSummary(summary)}
      </p>
      <p className="move-readout">
        {m.readout(draft.offset[0], draft.offset[1], draft.offset[2], draft.degrees)}
      </p>
      {locked > 0 && <p className="aside relief-object-warning">{m.lockedTakeOut(locked)}</p>}
      {careful.length > 0 && <AnchorList careful={careful} />}
      {walked !== null && walked > 0 && (
        <p className="aside relief-object-warning move-walked">{m.walked(walked)}</p>
      )}
      {!still && (
        <CollisionLine
          layer={state.layer}
          moved={state.moving}
          choices={state.whatIf}
          against={state.against}
        />
      )}
      <p className="aside">{m.dragHint}</p>
      <div className="move-pad">
        <fieldset className="move-arrows">
          {(
            [
              { label: m.forward, text: "↑", go: [1, 0] },
              { label: m.left, text: "←", go: [0, -1] },
              { label: m.right, text: "→", go: [0, 1] },
              { label: m.backward, text: "↓", go: [-1, 0] },
            ] as const
          ).map((arrow) => (
            <button
              key={arrow.label}
              type="button"
              className="small move-arrow"
              data-direction={arrow.text}
              title={arrow.label}
              aria-label={arrow.label}
              onClick={() => state.nudgeScreen(arrow.go[0], arrow.go[1])}
            >
              {arrow.text}
            </button>
          ))}
        </fieldset>
        <fieldset className="move-column">
          <button
            type="button"
            className="small"
            title={m.up}
            aria-label={m.up}
            onClick={() => state.nudge([0, 0, state.step], 0)}
          >
            ⤒
          </button>
          <button
            type="button"
            className="small"
            title={m.down}
            aria-label={m.down}
            onClick={() => state.nudge([0, 0, -state.step], 0)}
          >
            ⤓
          </button>
        </fieldset>
        <fieldset className="move-column">
          <button
            type="button"
            className="small"
            title={m.turnLeft}
            aria-label={m.turnLeft}
            onClick={() => state.nudge([0, 0, 0], -state.turn)}
          >
            ⟲
          </button>
          <button
            type="button"
            className="small"
            title={m.turnRight}
            aria-label={m.turnRight}
            onClick={() => state.nudge([0, 0, 0], state.turn)}
          >
            ⟳
          </button>
        </fieldset>
      </div>
      <div className="move-steps">
        <label>
          {m.step}{" "}
          <select
            value={state.step}
            onChange={(event) => state.setStep(Number(event.target.value))}
          >
            {STEPS.map((units) => (
              <option key={units} value={units}>
                {stepLabel(units)}
              </option>
            ))}
          </select>
        </label>
        <label>
          {m.turnStep}{" "}
          <select
            value={state.turn}
            onChange={(event) => state.setTurn(Number(event.target.value))}
          >
            {TURNS.map((degrees) => (
              <option key={degrees} value={degrees}>
                {degrees}°
              </option>
            ))}
          </select>
        </label>
      </div>
      <span className="relief-object-buttons">
        <UndoButton disabled={!state.canUndo} onClick={state.undo} />
        <button type="button" className="small" onClick={state.cancel}>
          {m.cancel}
        </button>
        <button
          type="button"
          className="small primary"
          title={m.recordHint}
          disabled={locked > 0}
          onClick={state.record}
        >
          {m.record}
        </button>
      </span>
    </section>
  );
}

/** After a move was recorded: how many objects moved, and undoing it once. */
export function RecordedNote({ recorded }: { recorded: { count: number; undo: () => void } }) {
  const m = useMovesTexts();
  return (
    <p className="aside move-recorded" role="status">
      {m.recorded(recorded.count)} <UndoButton label={m.undoRecorded} onClick={recorded.undo} />
    </p>
  );
}
