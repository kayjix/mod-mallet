// Tools of the 3D views controlled more like Blender (ADR 0095, 0104): a
// key opens a ring of tools around the mouse; one of them is the active
// tool, whose level a held modifier changes with the mouse moved up or
// down or the wheel turned. In the ring, the wheel over a tool changes its
// level, with the modifier held its strength. Each change says what it
// does over the view in the words the bar and the ring use for the same
// value, and the first times a tool is chosen a line says how to change
// it. Every tool stays in the bar above the view as well, so that the
// mouse alone reaches all of it.
//
// A view hands its tools in as specs: those of objects (`object-tools.tsx`),
// what its page adds through {@link ExtraViewTools}, and what other code
// registers for an edit target (`tool-registry.ts`).

import "./view-tool-control.css";
import {
  type CSSProperties,
  createContext,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import type { AreaPaths } from "./generated/area-paths";
import {
  type Held,
  holds,
  type KeyAction,
  type KeyPress,
  keyName,
  keysOf,
  modifierOf,
} from "./key-bindings";
import { currentBindings, keyLabel, useKeyBindings } from "./key-settings";
import { useKeyTexts } from "./key-texts";
import {
  dialIndex,
  dialLine,
  dragSteps,
  GESTURE_TIPS,
  hintLine,
  ringIndex,
  wheelSteps,
} from "./tool-dials";
import { useViewControlTexts } from "./view-control-texts";

/** What clicks in a 3D view pick: placed objects, or pieces of path (ADR 0095). */
export type EditTarget = "objects" | "paths";

/** A setting of a tool that steps through values: its level or its strength. */
export interface ToolDial {
  /** What it is, as the hint names it: "Level", "Reach". */
  name: string;
  /** The values it steps through, smallest first. */
  values: readonly number[];
  value: number;
  set: (value: number) => void;
  /** What a value does, in a few words. */
  say: (value: number) => string;
}

/** A tool of a 3D view, as the bar, the ring and the dials know it. */
export interface ViewToolSpec {
  id: string;
  /** Its name, for the ring and the hints. */
  label: string;
  icon: ReactNode;
  /** The edit target it belongs to; "both" for what only shows or hides (the default). */
  target?: EditTarget | "both";
  /** Whether it is on, for a tool that switches. */
  on?: boolean;
  /**
   * What choosing it does besides making it the active tool where it has
   * dials, such as switching it; the words of what happened, for the hint.
   */
  choose?: () => string | undefined;
  /**
   * Its main value, the one the bar shows: changed over the view with the
   * modifier held and the mouse moved up or down or the wheel turned, in
   * the ring by the wheel over the tool.
   */
  level?: ToolDial;
  /** A second value, changed in the ring by the wheel over the tool with the modifier held; the level where it has none. */
  strength?: ToolDial;
  disabled?: boolean;
  /** Why it is greyed out, for its tooltip. */
  why?: string;
  /** Where it stands in the ring: lower first. */
  order?: number;
  /** The key that chooses it without the ring, as choosing it there does (a switch switches). */
  key?: KeyAction;
}

const hasDials = (tool: ViewToolSpec) => tool.level !== undefined || tool.strength !== undefined;

/** The tools a page adds to the views it shows, such as its paths overlay or the radius around a spot. */
const ExtraTools = createContext<ViewToolSpec[]>([]);

/** The paths a page shows in its views, which the edit target "paths" picks pieces of. */
export interface ViewPathsSource {
  /** The paths read for the area shown; null while off or unread. */
  paths: AreaPaths | null;
  /** Shows the paths, for picking their pieces. */
  show: () => void;
}

const PathsSource = createContext<ViewPathsSource | null>(null);

/** Gives the 3D views inside it more tools for their ring and dials, and the paths they show. */
export function ExtraViewTools({
  tools,
  paths,
  children,
}: {
  tools: ViewToolSpec[];
  paths?: ViewPathsSource;
  children: ReactNode;
}) {
  const outer = useContext(ExtraTools);
  const outerPaths = useContext(PathsSource);
  return (
    <ExtraTools.Provider value={[...outer, ...tools]}>
      <PathsSource.Provider value={paths ?? outerPaths}>{children}</PathsSource.Provider>
    </ExtraTools.Provider>
  );
}

/** The paths the page shows in the view, if it shows any. */
export function useViewPaths(): ViewPathsSource | null {
  return useContext(PathsSource);
}

/** The tools the page adds. */
export function useExtraViewTools(): ViewToolSpec[] {
  return useContext(ExtraTools);
}

/** The active tool of each edit target, the same in every view while the window is open. */
const active: Record<EditTarget, string> = { objects: "wand", paths: "" };
const activeListeners = new Set<() => void>();

function useActiveTool(target: EditTarget): [string, (id: string) => void] {
  const id = useSyncExternalStore(
    (listener) => {
      activeListeners.add(listener);
      return () => activeListeners.delete(listener);
    },
    () => active[target],
  );
  return [
    id,
    (next) => {
      active[target] = next;
      for (const listener of activeListeners) {
        listener();
      }
    },
  ];
}

/** How long a hint stays, in milliseconds. */
const HINT_MS = 1600;

/** How long the line that says how to change a tool stays, in milliseconds: long enough to read. */
const TIP_MS = 5000;

const TIPS_STORE = "mallet.gestureTips";

/** How many times the line that says how to change a tool was shown, kept for the next start. */
function tipsShown(): number {
  try {
    const stored = Number(window.localStorage.getItem(TIPS_STORE));
    return Number.isFinite(stored) ? stored : 0;
  } catch {
    return GESTURE_TIPS;
  }
}

function countTip(shown: number) {
  try {
    window.localStorage.setItem(TIPS_STORE, String(shown + 1));
  } catch {
    // Only a convenience.
  }
}

/** Which dial of a tool: its level, or its strength. */
type DialOf = "level" | "strength";

/** A tool's dial, falling back to the other where it has only one. */
const dialOf = (tool: ViewToolSpec, which: DialOf) =>
  which === "level" ? (tool.level ?? tool.strength) : (tool.strength ?? tool.level);

/** The ring of tools as open: where, which item is pointed at, and whether its key is held. */
interface MenuState {
  x: number;
  y: number;
  hover: number | null;
  /** The key that opened it while held, which chooses on release; null once let go or opened by a click. */
  held: string | null;
}

/** What {@link useToolControl} gives a view. */
export interface ToolControl {
  /** The tools of the edit target, in the ring's order. */
  tools: ViewToolSpec[];
  active: ViewToolSpec | null;
  /** Takes a press of the pointer for a drag of the active tool's level: true where it does. */
  onPointerDown: (event: Held & { button: number; clientY: number }) => boolean;
  /** Follows a drag of the level: true while it is one (moved beyond a click). */
  onPointerMove: (event: { clientX: number; clientY: number }) => boolean;
  /** Ends a drag: true where it changed the level, false where it was only a click. */
  onPointerUp: () => boolean;
  /** Takes the wheel with the modifier held: true where it turned the active tool's level. */
  onWheel: (event: Held & { deltaX: number; deltaY: number }) => boolean;
  /** Takes the keys of the view it handles: the ring. */
  onAction: (action: string, press?: KeyPress) => boolean;
  /** The ring and the hint, to draw over the view. */
  overlay: ReactNode;
  /** The button of the ring for the bar: the active tool's sign. */
  button: ReactNode;
  /** Says something about a tool over the view, as a change of its dials does. */
  say: (tool: ViewToolSpec, text: string) => void;
}

/**
 * The ring of tools, the active tool and its dials, and the hints of a 3D
 * view (ADR 0095), for the tools of `target`.
 */
export function useToolControl({
  frame,
  tools,
  target,
}: {
  frame: RefObject<HTMLElement | null>;
  tools: ViewToolSpec[];
  target: EditTarget;
}): ToolControl {
  const c = useViewControlTexts();
  const keyTexts = useKeyTexts();
  const shown = tools
    .filter((tool) => (tool.target ?? "both") === "both" || tool.target === target)
    .sort((a, b) => (a.order ?? 50) - (b.order ?? 50));
  const [activeId, setActiveId] = useActiveTool(target);
  const current =
    shown.find((tool) => tool.id === activeId && hasDials(tool)) ??
    shown.find((tool) => hasDials(tool) && tool.target === target) ??
    shown.find(hasDials) ??
    null;
  const [menu, setMenu] = useState<MenuState | null>(null);
  const [hint, setHint] = useState<{
    key: number;
    icon: ReactNode;
    text: string;
    ms: number;
  } | null>(null);
  const pointer = useRef<{ x: number; y: number } | null>(null);
  const drag = useRef<{ y: number; start: number; moved: boolean } | null>(null);
  const wheel = useRef(0);
  const now = useRef({ current, shown });
  now.current = { current, shown };
  // Values just set and not drawn yet, by tool and dial, so that notches
  // of the wheel quicker than a frame each count (ADR 0104).
  const pending = useRef(new Map<string, number>());
  useEffect(() => {
    pending.current.clear();
  });
  const dialValue = (tool: ViewToolSpec, dial: ToolDial) =>
    pending.current.get(`${tool.id}|${dial.name}`) ?? dial.value;

  useEffect(() => {
    if (hint === null) {
      return;
    }
    const timer = window.setTimeout(() => setHint(null), hint.ms);
    return () => window.clearTimeout(timer);
  }, [hint]);

  const say = (tool: ViewToolSpec, text: string, ms = HINT_MS) =>
    setHint({
      key: Date.now(),
      icon: tool.icon,
      text: text === "" ? tool.label : `${tool.label} · ${text}`,
      ms,
    });

  /** Sets a dial to its value at `to` and says it in the words the bar and the ring use (ADR 0104). */
  const turnDial = (tool: ViewToolSpec, dial: ToolDial, to: number) => {
    // A tool that is switched off keeps its dials where they are.
    if (tool.disabled === true) {
      return;
    }
    const index = Math.min(dial.values.length - 1, Math.max(0, to));
    const value = dial.values[index] ?? dialValue(tool, dial);
    if (value !== dialValue(tool, dial)) {
      pending.current.set(`${tool.id}|${dial.name}`, value);
      dial.set(value);
    }
    setHint({
      key: Date.now(),
      icon: tool.icon,
      text: hintLine(tool.label, dial.name, dial.say(value)),
      ms: HINT_MS,
    });
  };

  /** Turns a dial of a tool by `steps`, as the wheel over it in the ring does. */
  const turnBy = (tool: ViewToolSpec, which: DialOf, steps: number) => {
    const dial = dialOf(tool, which);
    if (tool.disabled === true || dial === undefined || steps === 0) {
      return;
    }
    turnDial(tool, dial, dialIndex(dial.values, dialValue(tool, dial)) + steps);
  };

  /** The first times a tool with dials is chosen, how to change it, in plain words. */
  const tip = (tool: ViewToolSpec, said: string | undefined) => {
    const dial = dialOf(tool, "level");
    const shown = tipsShown();
    if (dial === undefined || shown >= GESTURE_TIPS) {
      return false;
    }
    countTip(shown);
    const modifier = keyTexts.modifierNames[modifierOf(currentBindings(), "tool.drag")];
    const how = c.gestureTip(modifier, dial.name);
    say(tool, said === undefined || said === "" ? how : `${said} · ${how}`, TIP_MS);
    return true;
  };

  const choose = (tool: ViewToolSpec) => {
    setMenu(null);
    frame.current?.focus({ preventScroll: true });
    if (tool.disabled === true) {
      return;
    }
    const said = tool.choose?.();
    if (hasDials(tool)) {
      setActiveId(tool.id);
      if (tip(tool, said)) {
        return;
      }
    }
    say(tool, said ?? "");
  };

  const openMenu = (held: string | null) => {
    const element = frame.current;
    if (element === null) {
      return;
    }
    const box = element.getBoundingClientRect();
    const at = pointer.current ?? { x: box.width / 2, y: box.height / 2 };
    setMenu({ x: at.x, y: at.y, hover: null, held });
  };

  return {
    tools: shown,
    active: current,
    onPointerDown: (event) => {
      const tool = now.current.current;
      const level = tool?.level ?? tool?.strength;
      if (
        event.button !== 0 ||
        tool === null ||
        tool.disabled === true ||
        level === undefined ||
        !holds(event, modifierOf(currentBindings(), "tool.drag"))
      ) {
        return false;
      }
      drag.current = {
        y: event.clientY,
        start: dialIndex(level.values, level.value),
        moved: false,
      };
      return true;
    },
    onPointerMove: (event) => {
      const element = frame.current;
      if (element !== null) {
        const box = element.getBoundingClientRect();
        pointer.current = { x: event.clientX - box.left, y: event.clientY - box.top };
      }
      const started = drag.current;
      const tool = now.current.current;
      const level = tool?.level ?? tool?.strength;
      if (started === null || tool === null || tool.disabled === true || level === undefined) {
        return false;
      }
      const dy = started.y - event.clientY;
      if (!started.moved && Math.abs(dy) < 4) {
        return false;
      }
      started.moved = true;
      const to = started.start + dragSteps(started.y, event.clientY);
      if (to !== dialIndex(level.values, dialValue(tool, level)) || hint === null) {
        turnDial(tool, level, to);
      }
      return true;
    },
    onPointerUp: () => {
      const started = drag.current;
      drag.current = null;
      return started?.moved === true;
    },
    onWheel: (event) => {
      const tool = now.current.current;
      // The level, as the mouse moved up or down turns it: the value the
      // bar shows, so that its pips follow (ADR 0104).
      const dial = tool === null ? undefined : dialOf(tool, "level");
      if (
        tool === null ||
        tool.disabled === true ||
        dial === undefined ||
        !holds(event, modifierOf(currentBindings(), "tool.drag"))
      ) {
        return false;
      }
      const turned = wheelSteps(wheel.current, event.deltaY, event.deltaX);
      wheel.current = turned.rest;
      if (turned.steps !== 0) {
        turnDial(tool, dial, dialIndex(dial.values, dialValue(tool, dial)) + turned.steps);
      }
      return true;
    },
    onAction: (action, press) => {
      // A tool with a key of its own, chosen as in the ring.
      const keyed = now.current.shown.find((tool) => tool.key !== undefined && tool.key === action);
      if (keyed !== undefined) {
        choose(keyed);
        return true;
      }
      if (action !== "view.toolMenu") {
        return false;
      }
      if (menu !== null) {
        setMenu(null);
        return true;
      }
      openMenu(press === undefined ? null : keyName(press));
      return true;
    },
    overlay: (
      <>
        {menu !== null && (
          <RadialMenu
            menu={menu}
            tools={shown}
            active={current}
            onHover={(hover) => setMenu((open) => (open === null ? null : { ...open, hover }))}
            onLetGo={() => setMenu((open) => (open === null ? null : { ...open, held: null }))}
            onChoose={choose}
            onTurn={turnBy}
            onClose={() => {
              setMenu(null);
              frame.current?.focus({ preventScroll: true });
            }}
            frame={frame}
          />
        )}
        {hint !== null && (
          <p
            key={hint.key}
            className="tool-hint-line"
            role="status"
            data-tip={hint.ms > HINT_MS || undefined}
            style={{ "--hint-ms": `${hint.ms}ms` } as CSSProperties}
          >
            {hint.icon}
            <span>{hint.text}</span>
          </p>
        )}
      </>
    ),
    button: (
      <ToolMenuButton
        active={current}
        label={c.toolMenu}
        onOpen={() => {
          pointer.current = null;
          openMenu(null);
        }}
      />
    ),
    say,
  };
}

/** The button of the ring in the bar: the active tool's sign with a ring in its corner. */
function ToolMenuButton({
  active: tool,
  label,
  onOpen,
}: {
  active: ViewToolSpec | null;
  label: string;
  onOpen: () => void;
}) {
  const k = useKeyTexts();
  const [bindings] = useKeyBindings();
  const key = keysOf(bindings, "view.toolMenu")[0];
  const said = `${label}${key === undefined ? "" : ` (${keyLabel(key, k)})`}${tool === null ? "" : ` · ${tool.label}`}`;
  return (
    <span className="view-tool">
      <button
        type="button"
        className="icon-toggle tool-menu-button"
        title={said}
        aria-label={said}
        aria-haspopup="menu"
        onClick={onOpen}
      >
        {tool?.icon}
        <svg className="tool-menu-mark" viewBox="0 0 12 12" aria-hidden="true">
          <circle cx="6" cy="6" r="4.2" />
          <circle cx="6" cy="1.8" r="1.4" />
        </svg>
      </button>
    </span>
  );
}

/** How far the tools stand from the middle of the ring, in pixels. */
const RING = 104;

/**
 * The ring of tools around the mouse (ADR 0095): pointing towards a tool
 * and letting go of the key chooses it, as does a click or its number;
 * Esc or a click beside the ring closes it. The wheel over a tool changes
 * its level, with the modifier held its strength (ADR 0104); only while
 * the pointer is on it. The middle names the tool pointed at, its values
 * and how to change them.
 */
function RadialMenu({
  menu,
  tools,
  active: current,
  onHover,
  onLetGo,
  onChoose,
  onTurn,
  onClose,
  frame,
}: {
  menu: MenuState;
  tools: ViewToolSpec[];
  active: ViewToolSpec | null;
  onHover: (index: number | null) => void;
  onLetGo: () => void;
  onChoose: (tool: ViewToolSpec) => void;
  /** Turns a dial of the tool under the pointer by the wheel's steps. */
  onTurn: (tool: ViewToolSpec, which: DialOf, steps: number) => void;
  onClose: () => void;
  frame: RefObject<HTMLElement | null>;
}) {
  const c = useViewControlTexts();
  const k = useKeyTexts();
  const [bindings] = useKeyBindings();
  const layer = useRef<HTMLDivElement>(null);
  const count = Math.max(1, tools.length);
  // Kept inside the view, so that no tool stands outside it.
  const box = frame.current?.getBoundingClientRect();
  const margin = RING + 26;
  const x = box === undefined ? menu.x : Math.min(box.width - margin, Math.max(margin, menu.x));
  const y = box === undefined ? menu.y : Math.min(box.height - margin, Math.max(margin, menu.y));
  const pointed = menu.hover === null ? null : (tools[menu.hover] ?? null);
  const shownTool = pointed ?? current;
  const modifier = k.modifierNames[modifierOf(bindings, "tool.drag")];

  useEffect(() => {
    layer.current?.focus({ preventScroll: true });
  }, []);

  // The wheel over a tool turns its dial; anywhere else in the ring it
  // does nothing, and never scrolls the page under it. Attached directly,
  // since a wheel handed by React cannot be stopped.
  const wheel = useRef(0);
  const turnNow = useRef({ tools, onTurn, onHover, bindings });
  turnNow.current = { tools, onTurn, onHover, bindings };
  useLayoutEffect(() => {
    const element = layer.current;
    if (element === null) {
      return;
    }
    const onWheel = (event: WheelEvent) => {
      event.preventDefault();
      const { tools: all, onTurn: turn, onHover: hover, bindings: keys } = turnNow.current;
      const item =
        event.target instanceof Element ? event.target.closest<HTMLElement>(".radial-item") : null;
      const index = Number(item?.dataset.index);
      const tool = item === null ? undefined : all[index];
      if (tool === undefined) {
        wheel.current = 0;
        return;
      }
      hover(index);
      const turned = wheelSteps(wheel.current, event.deltaY, event.deltaX);
      wheel.current = turned.rest;
      const which = holds(event, modifierOf(keys, "tool.drag")) ? "strength" : "level";
      turn(tool, which, turned.steps);
    };
    element.addEventListener("wheel", onWheel, { passive: false });
    return () => element.removeEventListener("wheel", onWheel);
  }, []);

  // Letting go of the key that opened the ring chooses what is pointed at.
  useEffect(() => {
    if (menu.held === null) {
      return;
    }
    const onUp = (event: KeyboardEvent) => {
      if (keyName(event) !== menu.held) {
        return;
      }
      if (pointed !== null) {
        onChoose(pointed);
      } else {
        onLetGo();
      }
    };
    window.addEventListener("keyup", onUp);
    return () => window.removeEventListener("keyup", onUp);
  }, [menu.held, pointed, onChoose, onLetGo]);

  const point = (event: ReactPointerEvent<HTMLDivElement>) => {
    const element = layer.current;
    if (element === null) {
      return;
    }
    const rect = element.getBoundingClientRect();
    const dx = event.clientX - rect.left - x;
    const dy = event.clientY - rect.top - y;
    onHover(ringIndex(dx, dy, count));
  };

  const onKey = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    // The ring has the keys while it is open; the view does not see them.
    event.stopPropagation();
    if (event.key === " ") {
      event.preventDefault();
    }
    if (event.key === "Escape") {
      event.preventDefault();
      onClose();
      return;
    }
    const number = Number.parseInt(event.key, 10);
    if (number >= 1 && number <= tools.length) {
      event.preventDefault();
      const tool = tools[number - 1];
      if (tool !== undefined) {
        onChoose(tool);
      }
      return;
    }
    if (event.key === "ArrowRight" || event.key === "ArrowDown") {
      event.preventDefault();
      onHover(((menu.hover ?? -1) + 1) % count);
    } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
      event.preventDefault();
      onHover(((menu.hover ?? 0) - 1 + count) % count);
    } else if (event.key === "Enter" && pointed !== null) {
      event.preventDefault();
      onChoose(pointed);
    }
  };

  // The same words as the bar and the hint (ADR 0104).
  const dials = (tool: ViewToolSpec) =>
    [tool.level, tool.strength]
      .filter((dial) => dial !== undefined)
      .map((dial) => dialLine(dial.name, dial.say(dial.value)));
  const how = (tool: ViewToolSpec) =>
    [
      tool.level === undefined ? null : c.ringWheel(tool.level.name),
      tool.strength === undefined ? null : c.ringWheelHeld(modifier, tool.strength.name),
    ].filter((line) => line !== null);

  return (
    <div
      ref={layer}
      className="radial-layer"
      role="menu"
      aria-label={c.toolMenu}
      tabIndex={-1}
      onKeyDown={onKey}
      onPointerMove={point}
      onPointerDown={(event) => {
        if (event.target === layer.current) {
          onClose();
        }
      }}
      onContextMenu={(event) => event.preventDefault()}
    >
      <div className="radial-ring" style={{ left: x, top: y }}>
        {tools.map((tool, index) => {
          const angle = (index / count) * Math.PI * 2;
          const style = {
            left: Math.sin(angle) * RING,
            top: -Math.cos(angle) * RING,
          };
          const label = `${index + 1}: ${tool.label}${tool.disabled === true && tool.why !== undefined ? ` · ${tool.why}` : ""}`;
          return (
            <button
              key={tool.id}
              type="button"
              className="radial-item"
              {...(tool.on === undefined
                ? { role: "menuitem" }
                : { role: "menuitemcheckbox", "aria-checked": tool.on })}
              aria-label={label}
              title={label}
              data-index={index}
              data-hover={menu.hover === index || undefined}
              data-active={tool === current || undefined}
              data-on={tool.on === true || undefined}
              disabled={tool.disabled}
              style={style}
              onPointerEnter={() => onHover(index)}
              onClick={() => onChoose(tool)}
            >
              {tool.icon}
            </button>
          );
        })}
        <div className="radial-middle" aria-live="polite">
          {shownTool !== null && (
            <>
              <strong>{shownTool.label}</strong>
              {dials(shownTool).map((line) => (
                <span key={line}>{line}</span>
              ))}
              {shownTool.disabled !== true &&
                how(shownTool).map((line) => (
                  <span key={line} className="radial-how">
                    {line}
                  </span>
                ))}
            </>
          )}
        </div>
      </div>
    </div>
  );
}
