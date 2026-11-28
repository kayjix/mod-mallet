// Tools of the 3D views controlled more like Blender (ADR 0095): a key
// opens a ring of tools around the mouse; one of them is the active tool,
// whose level a held modifier and a drag up or down change and whose
// strength the wheel with the modifier changes; each change says what it
// does in a few words over the view. Every tool stays in the bar above the
// view as well, so that the mouse alone reaches all of it.
//
// A view hands its tools in as specs: those of objects (`object-tools.tsx`),
// what its page adds through {@link ExtraViewTools}, and what other code
// registers for an edit target (`tool-registry.ts`).

import "./view-tool-control.css";
import {
  createContext,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
  type PointerEvent as ReactPointerEvent,
  type RefObject,
  useContext,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import type { AreaPaths } from "./generated/area-paths";
import { type Held, holds, type KeyPress, keyName, keysOf, modifierOf } from "./key-bindings";
import { currentBindings, keyLabel, useKeyBindings } from "./key-settings";
import { useKeyTexts } from "./key-texts";
import { dialIndex, dragSteps, ringIndex } from "./tool-dials";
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
  /** Changed by dragging up or down with the modifier held. */
  level?: ToolDial;
  /** Changed by the wheel with the modifier held; the level where it has none. */
  strength?: ToolDial;
  disabled?: boolean;
  /** Why it is greyed out, for its tooltip. */
  why?: string;
  /** Where it stands in the ring: lower first. */
  order?: number;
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

/** How much wheel makes one step of a strength. */
const WHEEL_STEP = 100;

/** How long a hint stays, in milliseconds. */
const HINT_MS = 1600;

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
  /** Takes the wheel with the modifier held: true where it changed a strength. */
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
  const [hint, setHint] = useState<{ key: number; icon: ReactNode; text: string } | null>(null);
  const pointer = useRef<{ x: number; y: number } | null>(null);
  const drag = useRef<{ y: number; start: number; moved: boolean } | null>(null);
  const wheel = useRef(0);
  const now = useRef({ current, shown });
  now.current = { current, shown };

  useEffect(() => {
    if (hint === null) {
      return;
    }
    const timer = window.setTimeout(() => setHint(null), HINT_MS);
    return () => window.clearTimeout(timer);
  }, [hint]);

  const say = (tool: ViewToolSpec, text: string) =>
    setHint({
      key: Date.now(),
      icon: tool.icon,
      text: text === "" ? tool.label : `${tool.label} · ${text}`,
    });

  const turnDial = (tool: ViewToolSpec, dial: ToolDial, to: number) => {
    const index = Math.min(dial.values.length - 1, Math.max(0, to));
    const value = dial.values[index];
    if (value !== undefined && value !== dial.value) {
      dial.set(value);
    }
    const said = dial.say(value ?? dial.value);
    say(tool, dial.name === tool.label ? said : `${dial.name}: ${said}`);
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
      if (started === null || tool === null || level === undefined) {
        return false;
      }
      const dy = started.y - event.clientY;
      if (!started.moved && Math.abs(dy) < 4) {
        return false;
      }
      started.moved = true;
      const to = started.start + dragSteps(started.y, event.clientY);
      if (to !== dialIndex(level.values, level.value) || hint === null) {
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
      const dial = tool?.strength ?? tool?.level;
      if (
        tool === null ||
        dial === undefined ||
        !holds(event, modifierOf(currentBindings(), "tool.drag"))
      ) {
        return false;
      }
      // With Shift held, some systems turn the wheel sideways.
      wheel.current += event.deltaY !== 0 ? event.deltaY : event.deltaX;
      const steps = Math.trunc(wheel.current / WHEEL_STEP);
      if (steps !== 0) {
        wheel.current -= steps * WHEEL_STEP;
        // Rolling away from you makes it stronger.
        turnDial(tool, dial, dialIndex(dial.values, dial.value) - steps);
      }
      return true;
    },
    onAction: (action, press) => {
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
            onClose={() => {
              setMenu(null);
              frame.current?.focus({ preventScroll: true });
            }}
            frame={frame}
          />
        )}
        {hint !== null && (
          <p key={hint.key} className="tool-hint-line" role="status">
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
 * Esc or a click beside the ring closes it. The middle names the tool
 * pointed at and how its dials are turned.
 */
function RadialMenu({
  menu,
  tools,
  active: current,
  onHover,
  onLetGo,
  onChoose,
  onClose,
  frame,
}: {
  menu: MenuState;
  tools: ViewToolSpec[];
  active: ViewToolSpec | null;
  onHover: (index: number | null) => void;
  onLetGo: () => void;
  onChoose: (tool: ViewToolSpec) => void;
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

  const dials = (tool: ViewToolSpec) =>
    [
      tool.level === undefined ? null : `${tool.level.name}: ${tool.level.say(tool.level.value)}`,
      tool.strength === undefined
        ? null
        : `${tool.strength.name}: ${tool.strength.say(tool.strength.value)}`,
    ].filter((part) => part !== null);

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
              {hasDials(shownTool) && <span className="radial-how">{c.dialHow(modifier)}</span>}
            </>
          )}
        </div>
      </div>
    </div>
  );
}
