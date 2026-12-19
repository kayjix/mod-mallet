// The keys of the window (ADR 0095, 0104): which key does what, as the
// user set it in the settings or as it comes. Pure: a key press becomes a
// chord such as "Ctrl+ArrowUp", a chord finds its action, and two actions
// that work at the same time on one chord are a conflict to show. While a
// move mode is open, its keys are the only ones that work. Where the
// bindings are kept and how the settings change them is in
// `key-settings.tsx`.

import { FLY_ACTIONS, type FlyAction } from "./fly-camera.ts";

/** Something a key does: in a 3D view, on the page of map collisions, or anywhere in the window. */
export type KeyAction =
  | FlyAction
  | "move.forward"
  | "move.back"
  | "move.left"
  | "move.right"
  | "move.up"
  | "move.down"
  | "move.turnLeft"
  | "move.turnRight"
  | "move.stepSmaller"
  | "move.stepBigger"
  | "move.directions"
  | "move.undo"
  | "move.done"
  | "move.cancel"
  | "view.pickNothing"
  | "view.toolMenu"
  | "view.moveMode"
  | "view.editTarget"
  | "view.paths"
  | "view.floorUp"
  | "view.floorDown"
  | "view.names"
  | "view.fly"
  | "spots.previous"
  | "spots.next"
  | "spots.nextOpen"
  | "spots.keepBoth"
  | "spots.hideFirst"
  | "spots.hideSecond"
  | "spots.markings"
  | "spots.fastForward"
  | "window.back"
  | "window.forward";

/**
 * Where a key works: the move mode and free flight (each alone while it
 * is open), every 3D view, the spots of map collisions, the whole window.
 */
export type KeyGroup = "move" | "fly" | "view" | "spots" | "window";

/** A key held while doing something else, which changes how it is done. */
export type KeyModifier = "move.coarse" | "move.fine" | "tool.drag" | "fly.fast";

/** The modifiers a held binding can be. */
export type Modifier = "Ctrl" | "Alt" | "Shift";

export const MODIFIERS: readonly Modifier[] = ["Ctrl", "Alt", "Shift"];

/** The actions, in the order the settings list them, by group. */
export const KEY_GROUPS: readonly { group: KeyGroup; actions: readonly KeyAction[] }[] = [
  {
    group: "move",
    actions: [
      "move.forward",
      "move.back",
      "move.left",
      "move.right",
      "move.up",
      "move.down",
      "move.turnLeft",
      "move.turnRight",
      "move.stepSmaller",
      "move.stepBigger",
      "move.directions",
      "move.undo",
      "move.done",
      "move.cancel",
    ],
  },
  {
    group: "fly",
    actions: ["fly.forward", "fly.back", "fly.left", "fly.right", "fly.up", "fly.down"],
  },
  {
    group: "view",
    actions: [
      "view.pickNothing",
      "view.toolMenu",
      "view.moveMode",
      "view.editTarget",
      "view.paths",
      "view.floorUp",
      "view.floorDown",
      "view.names",
      "view.fly",
    ],
  },
  {
    group: "spots",
    actions: [
      "spots.previous",
      "spots.next",
      "spots.nextOpen",
      "spots.keepBoth",
      "spots.hideFirst",
      "spots.hideSecond",
      "spots.markings",
      "spots.fastForward",
    ],
  },
  {
    group: "window",
    actions: ["window.back", "window.forward"],
  },
];

/** The group an action belongs to. */
export function groupOf(action: KeyAction): KeyGroup {
  return KEY_GROUPS.find((group) => group.actions.includes(action))?.group ?? "view";
}

/** The groups whose keys work alone while their mode is open. */
function alone(group: KeyGroup): boolean {
  return group === "move" || group === "fly";
}

/**
 * Which groups work at the same time, so that one key in two of them is
 * a conflict. The move mode and free flight work alone: while one is
 * open, the keys of the others do nothing (ADR 0104), so it conflicts with
 * none of them.
 */
export function together(a: KeyGroup, b: KeyGroup): boolean {
  return a === b || (!alone(a) && !alone(b));
}

/** How many keys one action can have. */
export const KEYS_PER_ACTION = 3;

/** The keys as they come: arrows and the number block alike. */
export const DEFAULT_KEYS: Readonly<Record<KeyAction, readonly string[]>> = {
  "move.forward": ["ArrowUp", "Numpad8"],
  "move.back": ["ArrowDown", "Numpad2"],
  "move.left": ["ArrowLeft", "Numpad4"],
  "move.right": ["ArrowRight", "Numpad6"],
  "move.up": ["PageUp", "Numpad9"],
  "move.down": ["PageDown", "Numpad3"],
  "move.turnLeft": ["Q", "Numpad7"],
  "move.turnRight": ["E", "Numpad1"],
  "move.stepSmaller": ["-", "NumpadSubtract"],
  "move.stepBigger": ["+", "NumpadAdd"],
  "move.directions": ["C"],
  "move.undo": ["Ctrl+Z"],
  "move.done": ["Enter", "NumpadEnter"],
  "move.cancel": ["Escape"],
  "view.pickNothing": ["Escape"],
  "view.toolMenu": ["Space"],
  "view.moveMode": ["G"],
  "view.editTarget": ["P"],
  "view.paths": ["W"],
  // Up and down as in the move mode, which never works together with them.
  "view.floorUp": ["PageUp", "Numpad9"],
  "view.floorDown": ["PageDown", "Numpad3"],
  "view.names": ["T"],
  "view.fly": ["L"],
  // Free flight, as in a game; Ctrl is a key of its own here, not a modifier.
  "fly.forward": ["W"],
  "fly.back": ["S"],
  "fly.left": ["A"],
  "fly.right": ["D"],
  "fly.up": ["E", "Space"],
  "fly.down": ["Q", "Control"],
  "spots.previous": ["ArrowLeft", "ArrowUp", "K"],
  "spots.next": ["ArrowRight", "ArrowDown", "J"],
  "spots.nextOpen": ["N"],
  "spots.keepBoth": ["0", "Numpad0"],
  "spots.hideFirst": ["1", "Numpad1"],
  "spots.hideSecond": ["2", "Numpad2"],
  "spots.markings": ["V"],
  "spots.fastForward": ["F"],
  "window.back": ["Alt+ArrowLeft"],
  "window.forward": ["Alt+ArrowRight"],
};

/** The modifiers as they come. */
export const DEFAULT_MODIFIERS: Readonly<Record<KeyModifier, Modifier>> = {
  "move.coarse": "Shift",
  "move.fine": "Alt",
  "tool.drag": "Shift",
  "fly.fast": "Shift",
};

/** What the user changed: the keys of the actions and the modifiers set apart from how they come. */
export interface KeyBindings {
  keys: Partial<Record<KeyAction, string[]>>;
  modifiers: Partial<Record<KeyModifier, Modifier>>;
}

export const NO_CHANGES: KeyBindings = { keys: {}, modifiers: {} };

/** The keys of an action as bound now. */
export function keysOf(bindings: KeyBindings, action: KeyAction): readonly string[] {
  return bindings.keys[action] ?? DEFAULT_KEYS[action];
}

/** A modifier as bound now. */
export function modifierOf(bindings: KeyBindings, modifier: KeyModifier): Modifier {
  return bindings.modifiers[modifier] ?? DEFAULT_MODIFIERS[modifier];
}

/** What of a key press makes a chord. */
export interface KeyPress {
  key: string;
  code?: string;
  /** 3 for the number block. */
  location?: number;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

/** Keys that are only modifiers: pressed alone they make no chord. */
const ONLY_MODIFIERS = new Set(["Control", "Alt", "Shift", "Meta", "AltGraph", "OS"]);

/**
 * The key of a press, without modifiers: a letter in capitals, "Space",
 * "Numpad…" on the number block (by its code, so that it stays itself
 * with Num Lock off), else the key's name; null for a modifier alone.
 */
export function keyName(press: KeyPress): string | null {
  if (ONLY_MODIFIERS.has(press.key)) {
    return null;
  }
  if (press.location === 3 && press.code !== undefined && press.code.startsWith("Numpad")) {
    return press.code;
  }
  if (press.key === " " || press.key === "Spacebar") {
    return "Space";
  }
  if (press.key.length === 1) {
    return press.key.toUpperCase();
  }
  return press.key;
}

/**
 * A key press as a chord: "Ctrl+Alt+Shift+Key", the modifiers held in
 * that order. Shift is left out of a sign that is not a letter, since the
 * sign already says it ("+" is Shift+= on some keyboards, a key of its
 * own on others); ⌘ counts as Ctrl. Null for a modifier alone.
 */
export function chordOf(press: KeyPress, without: readonly Modifier[] = []): string | null {
  const key = keyName(press);
  if (key === null) {
    return null;
  }
  const sign = key.length === 1 && !/[A-Z0-9]/.test(key);
  const held: Modifier[] = [];
  if ((press.ctrlKey || press.metaKey) && !without.includes("Ctrl")) {
    held.push("Ctrl");
  }
  if (press.altKey && !without.includes("Alt")) {
    held.push("Alt");
  }
  if (press.shiftKey && !sign && !without.includes("Shift")) {
    held.push("Shift");
  }
  return [...held, key].join("+");
}

/** The modifiers held during a press, a click or a turn of the wheel. */
export type Held = Pick<KeyPress, "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

/** Whether a modifier is held in a press, a click or a turn of the wheel. */
export function holds(press: Held, modifier: Modifier): boolean {
  switch (modifier) {
    case "Ctrl":
      return press.ctrlKey || press.metaKey;
    case "Alt":
      return press.altKey;
    default:
      return press.shiftKey;
  }
}

/** All actions bound to `chord`. */
export function actionsOn(bindings: KeyBindings, chord: string): KeyAction[] {
  return KEY_GROUPS.flatMap((group) => group.actions).filter((action) =>
    keysOf(bindings, action).includes(chord),
  );
}

/** What a key press asks of the move mode, with how big a step: 1, or more or less with the step modifiers held. */
export interface MoveKey {
  action: KeyAction;
  scale: number;
}

/** How much bigger the coarse modifier makes a step, and how much smaller the fine one. */
export const COARSE = 5;
export const FINE = 1 / 5;

/**
 * The action of the move mode a press asks for, if any: bound to its
 * chord as it is, or to it without the step modifiers held, which make
 * the step bigger or smaller.
 */
export function moveKeyOf(bindings: KeyBindings, press: KeyPress): MoveKey | null {
  const isMove = (action: KeyAction) => action.startsWith("move.");
  const exact = chordOf(press);
  const found = exact === null ? undefined : actionsOn(bindings, exact).find(isMove);
  if (found !== undefined) {
    return { action: found, scale: 1 };
  }
  const coarse = modifierOf(bindings, "move.coarse");
  const fine = modifierOf(bindings, "move.fine");
  const bigger = holds(press, coarse);
  const smaller = holds(press, fine);
  if (!bigger && !smaller) {
    return null;
  }
  const bare = chordOf(press, [...(bigger ? [coarse] : []), ...(smaller ? [fine] : [])]);
  const stepped = bare === null ? undefined : actionsOn(bindings, bare).find(isMove);
  if (stepped === undefined) {
    return null;
  }
  return { action: stepped, scale: (bigger ? COARSE : 1) * (smaller ? FINE : 1) };
}

/** The action outside the move mode a press asks for, if any. */
export function viewKeyOf(bindings: KeyBindings, press: KeyPress): KeyAction | null {
  return groupKeyOf(bindings, press, "view");
}

/** The action of `group` a press asks for, if any. */
export function groupKeyOf(
  bindings: KeyBindings,
  press: KeyPress,
  group: KeyGroup,
): KeyAction | null {
  const chord = chordOf(press);
  if (chord === null) {
    return null;
  }
  return actionsOn(bindings, chord).find((action) => groupOf(action) === group) ?? null;
}

/** The move modes open now: while there is one, only its keys work (ADR 0104). */
const openMoveModes = new Set<object>();

/** Notes that a move mode is open, until the function given back is called. */
export function markMoveModeOpen(): () => void {
  const token = {};
  openMoveModes.add(token);
  return () => {
    openMoveModes.delete(token);
  };
}

/** Whether a move mode is open, so that the keys of pages and the window keep still. */
export function moveModeOpen(): boolean {
  return openMoveModes.size > 0;
}

/** The flights open now: while there is one, its keys are the view's alone. */
const openFlights = new Set<object>();

/** Notes that a free flight is on, until the function given back is called. */
export function markFlightOpen(): () => void {
  const token = {};
  openFlights.add(token);
  return () => {
    openFlights.delete(token);
  };
}

/** Whether a free flight is on, so that W, S, A, D and the others fly instead of doing what they do in a view. */
export function flightOpen(): boolean {
  return openFlights.size > 0;
}

/**
 * The key of the flight a press is, by its key alone: Shift held for speed
 * or Ctrl held as the key for down do not change which way a key flies.
 * Ctrl is a key of the flight here, as it comes "down", although it is a
 * modifier elsewhere.
 */
export function flyKeyOf(bindings: KeyBindings, press: KeyPress): FlyAction | null {
  const key = press.key === "Control" ? "Control" : keyName(press);
  if (key === null) {
    return null;
  }
  return (
    FLY_ACTIONS.find((action) =>
      keysOf(bindings, action).some((chord) => splitChord(chord).key === key),
    ) ?? null
  );
}

/** Whether a press holds the key that makes the flight faster. */
export function flyFast(bindings: KeyBindings, press: Held): boolean {
  return holds(press, modifierOf(bindings, "fly.fast"));
}

/**
 * The action of a page or of the window (`spots`, `window`) a press
 * asks for: none while a move mode is open, whose arrows move objects
 * and must not also go to the next spot or back a page (ADR 0104).
 */
export function pageKeyOf(
  bindings: KeyBindings,
  press: KeyPress,
  group: "spots" | "window",
): KeyAction | null {
  return moveModeOpen() ? null : groupKeyOf(bindings, press, group);
}

/**
 * Actions that are pressed with the same chord and would get in each
 * other's way, by chord: two of one group, or of groups that work at the
 * same time ({@link together}). Leaving the move mode and picking nothing
 * share Esc as they come, and the arrows move objects as well as go
 * through the spots: the move mode takes its keys alone while it is open,
 * which is meant, so the move mode conflicts only within itself.
 */
export function conflictsOf(bindings: KeyBindings): Map<string, KeyAction[]> {
  const byChord = new Map<string, KeyAction[]>();
  for (const action of KEY_GROUPS.flatMap((group) => group.actions)) {
    for (const chord of keysOf(bindings, action)) {
      byChord.set(chord, [...(byChord.get(chord) ?? []), action]);
    }
  }
  const found = new Map<string, KeyAction[]>();
  for (const [chord, actions] of byChord) {
    const clashing = actions.filter((action) =>
      actions.some((other) => other !== action && together(groupOf(action), groupOf(other))),
    );
    if (clashing.length > 0) {
      found.set(chord, clashing);
    }
  }
  return found;
}

/** Whether the two step modifiers are the same key, so that neither works. */
export function modifiersClash(bindings: KeyBindings): boolean {
  return modifierOf(bindings, "move.coarse") === modifierOf(bindings, "move.fine");
}

/** The bindings with `action` on `keys`, kept as a change only where it differs from how it comes. */
export function withKeys(bindings: KeyBindings, action: KeyAction, keys: string[]): KeyBindings {
  const next = { ...bindings.keys };
  const same =
    keys.length === DEFAULT_KEYS[action].length &&
    keys.every((key, index) => key === DEFAULT_KEYS[action][index]);
  if (same) {
    delete next[action];
  } else {
    next[action] = keys.slice(0, KEYS_PER_ACTION);
  }
  return { ...bindings, keys: next };
}

/** The bindings with `modifier` on `to`. */
export function withModifier(
  bindings: KeyBindings,
  modifier: KeyModifier,
  to: Modifier,
): KeyBindings {
  const next = { ...bindings.modifiers };
  if (to === DEFAULT_MODIFIERS[modifier]) {
    delete next[modifier];
  } else {
    next[modifier] = to;
  }
  return { ...bindings, modifiers: next };
}

/** Bindings read back from storage, keeping only what is known and well formed. */
export function parseBindings(stored: unknown): KeyBindings {
  if (typeof stored !== "object" || stored === null) {
    return NO_CHANGES;
  }
  const record = stored as { keys?: unknown; modifiers?: unknown };
  const keys: Partial<Record<KeyAction, string[]>> = {};
  const actions = new Set<string>(KEY_GROUPS.flatMap((group) => group.actions));
  if (typeof record.keys === "object" && record.keys !== null) {
    for (const [action, value] of Object.entries(record.keys)) {
      if (
        actions.has(action) &&
        Array.isArray(value) &&
        value.every((key) => typeof key === "string")
      ) {
        keys[action as KeyAction] = (value as string[]).slice(0, KEYS_PER_ACTION);
      }
    }
  }
  const modifiers: Partial<Record<KeyModifier, Modifier>> = {};
  if (typeof record.modifiers === "object" && record.modifiers !== null) {
    for (const [modifier, value] of Object.entries(record.modifiers)) {
      if (modifier in DEFAULT_MODIFIERS && MODIFIERS.includes(value as Modifier)) {
        modifiers[modifier as KeyModifier] = value as Modifier;
      }
    }
  }
  return { keys, modifiers };
}

/** Which way the arrow keys move: as the view looks, or by the compass (up is north). */
export type Directions = "view" | "compass";

/**
 * Where a step `forward` and `right` goes on the ground, as east and
 * north: along the view turned by `yaw` (east is `sin`, north `cos` of
 * it), or by the compass, where forward is north.
 */
export function stepOnGround(
  directions: Directions,
  yaw: number,
  forward: number,
  right: number,
): [number, number] {
  if (directions === "compass") {
    return [right, forward];
  }
  const [fx, fy] = [Math.sin(yaw), Math.cos(yaw)];
  const [rx, ry] = [Math.cos(yaw), -Math.sin(yaw)];
  return [fx * forward + rx * right, fy * forward + ry * right];
}

/** The next step of `steps` up (1) or down (-1) from `now`, staying at the ends. */
export function nextStep(steps: readonly number[], now: number, by: 1 | -1): number {
  const at = steps.indexOf(now);
  const index = at < 0 ? 0 : Math.min(steps.length - 1, Math.max(0, at + by));
  return steps[index] ?? now;
}

/** A chord taken apart: the modifiers held, and the key. */
export function splitChord(chord: string): { modifiers: Modifier[]; key: string } {
  const modifiers: Modifier[] = [];
  let rest = chord;
  for (;;) {
    const found = MODIFIERS.find(
      (modifier) => rest.startsWith(`${modifier}+`) && rest.length > modifier.length + 1,
    );
    if (found === undefined) {
      return { modifiers, key: rest };
    }
    modifiers.push(found);
    rest = rest.slice(found.length + 1);
  }
}
