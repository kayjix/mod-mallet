// The keys of the window as the user set them (ADR 0095, 0104): kept in
// the window's storage for every view and the next start, and the settings
// tab that changes them: a list of what each key does, a click to press a
// new one, conflicts shown, the way back to how they came, and the keys
// and gestures that stay as they are. The rules are in `key-bindings.ts`.

import { X } from "lucide-react";
import { IconButton, Select } from "./ui/controls";
import "./key-settings.css";
import { useEffect, useState, useSyncExternalStore } from "react";
import {
  chordOf,
  conflictsOf,
  DEFAULT_KEYS,
  DEFAULT_MODIFIERS,
  type Directions,
  KEY_GROUPS,
  KEYS_PER_ACTION,
  type KeyAction,
  type KeyBindings,
  type KeyModifier,
  keysOf,
  MODIFIERS,
  type Modifier,
  modifierOf,
  modifiersClash,
  NO_CHANGES,
  parseBindings,
  splitChord,
  withKeys,
  withModifier,
} from "./key-bindings";
import { type KeyTexts, useKeyTexts } from "./key-texts";
import { Segmented } from "./ui/kit";

const KEYS_STORE = "mallet.keys";
const DIRECTIONS_STORE = "mallet.arrows";

/** A value kept in the window's storage, the same for every view that reads it. */
class Stored<T> {
  now: T;
  private listeners = new Set<() => void>();
  constructor(
    private key: string,
    read: (stored: string | null) => T,
    private write: (value: T) => string,
  ) {
    let stored: string | null = null;
    try {
      stored = window.localStorage.getItem(key);
    } catch {
      // Only a convenience.
    }
    this.now = read(stored);
  }
  set(value: T) {
    this.now = value;
    try {
      window.localStorage.setItem(this.key, this.write(value));
    } catch {
      // Kept for this run only.
    }
    for (const listener of this.listeners) {
      listener();
    }
  }
  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };
}

const bindingsStore = new Stored<KeyBindings>(
  KEYS_STORE,
  (stored) => {
    try {
      return stored === null ? NO_CHANGES : parseBindings(JSON.parse(stored));
    } catch {
      return NO_CHANGES;
    }
  },
  (value) => JSON.stringify(value),
);

const directionsStore = new Stored<Directions>(
  DIRECTIONS_STORE,
  (stored) => (stored === "compass" ? "compass" : "view"),
  (value) => value,
);

/** The keys of the 3D views as set now, and their change. */
export function useKeyBindings(): [KeyBindings, (next: KeyBindings) => void] {
  const value = useSyncExternalStore(bindingsStore.subscribe, () => bindingsStore.now);
  return [value, (next) => bindingsStore.set(next)];
}

/** The keys as set now, for handlers that read them when a key is pressed. */
export function currentBindings(): KeyBindings {
  return bindingsStore.now;
}

/** Which way the arrow keys move, and its change. */
export function useDirections(): [Directions, (next: Directions) => void] {
  const value = useSyncExternalStore(directionsStore.subscribe, () => directionsStore.now);
  return [value, (next) => directionsStore.set(next)];
}

/** Which way the arrow keys move now, for handlers. */
export function currentDirections(): Directions {
  return directionsStore.now;
}

/** Switches the arrow keys between along the view and by the compass. */
export function toggleDirections() {
  directionsStore.set(directionsStore.now === "view" ? "compass" : "view");
}

/** A chord for people: "Strg+Z", "↑", "Num 8". */
export function keyLabel(chord: string, k: KeyTexts): string {
  const { modifiers, key } = splitChord(chord);
  const named =
    k.keyNames[key] ?? (/^Numpad[0-9]$/.test(key) ? `${k.numpad} ${key.slice(6)}` : key);
  return [...modifiers.map((modifier) => k.modifierNames[modifier]), named].join("+");
}

/**
 * The first key of an action as a hint for a label, " (Esc)", following
 * what the user bound; nothing where the action has no key.
 */
export function useKeyHint(action: KeyAction): string {
  const k = useKeyTexts();
  const [bindings] = useKeyBindings();
  const key = firstKey(bindings, action, k);
  return key === "" ? "" : ` (${key})`;
}

/** The first key of an action for people, or nothing where it has none. */
export function firstKey(bindings: KeyBindings, action: KeyAction, k: KeyTexts): string {
  const first = keysOf(bindings, action)[0];
  return first === undefined ? "" : keyLabel(first, k);
}

/** All the keys of an action for people, such as "←, ↑, K", for a tooltip. */
export function keysHint(bindings: KeyBindings, action: KeyAction, k: KeyTexts): string {
  return keysOf(bindings, action)
    .map((chord) => keyLabel(chord, k))
    .join(", ");
}

/** The keys of the buttons below the worklist, each as its tooltip names them. */
export function pageKeyHints(
  bindings: KeyBindings,
  k: KeyTexts,
): { previous: string; next: string; nextOpen: string } {
  return {
    previous: keysHint(bindings, "spots.previous", k),
    next: keysHint(bindings, "spots.next", k),
    nextOpen: keysHint(bindings, "spots.nextOpen", k),
  };
}

/** The keys of the move mode in one line, for its hints. */
export function moveKeysHint(bindings: KeyBindings, k: KeyTexts): string {
  const keys = (...actions: KeyAction[]) =>
    actions
      .map((action) => firstKey(bindings, action, k))
      .filter((key) => key !== "")
      .join(" ");
  return k.hintKeys([
    `${keys("move.forward", "move.back", "move.left", "move.right")} ${k.hintMove}`,
    `${keys("move.up", "move.down")} ${k.hintUpDown}`,
    `${keys("move.turnLeft", "move.turnRight")} ${k.hintTurn}`,
    `${keys("move.stepSmaller", "move.stepBigger")} ${k.hintStep}`,
    k.hintBigger(k.modifierNames[modifierOf(bindings, "move.coarse")]),
    k.hintSmaller(k.modifierNames[modifierOf(bindings, "move.fine")]),
  ]);
}

/** The keys of the spots of map collisions in one line, for the tooltip beside "Spot 3 of 40". */
export function spotKeysHint(bindings: KeyBindings, k: KeyTexts): string {
  const keys = (separator: string, ...actions: KeyAction[]) =>
    actions
      .map((action) => firstKey(bindings, action, k))
      .filter((key) => key !== "")
      .join(separator);
  return k.hintSpots({
    spots: keys(" ", "spots.previous", "spots.next"),
    open: keys(" ", "spots.nextOpen"),
    hide: keys(", ", "spots.hideFirst", "spots.hideSecond"),
    keep: keys(" ", "spots.keepBoth"),
    markings: keys(" ", "spots.markings"),
    fast: keys(" ", "spots.fastForward"),
  });
}

/**
 * The settings tab of the keys (ADR 0095, 0104): each action with its
 * keys, a click on one waits for the new key, conflicts are marked on the
 * rows they touch, and each row and the whole list go back to how they
 * came. Below them, the keys and gestures that stay as they are, so that
 * every one is found here.
 */
export function KeySettings() {
  const k = useKeyTexts();
  const [bindings, setBindings] = useKeyBindings();
  const [directions, setDirections] = useDirections();
  // The key being changed: its action and which of its keys (one past the last adds).
  const [waiting, setWaiting] = useState<{ action: KeyAction; slot: number } | null>(null);
  const conflicts = conflictsOf(bindings);
  const changed = Object.keys(bindings.keys).length + Object.keys(bindings.modifiers).length > 0;

  useEffect(() => {
    if (waiting === null) {
      return;
    }
    const onKey = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") {
        setWaiting(null);
        return;
      }
      const chord = chordOf(event);
      if (chord === null) {
        return;
      }
      const keys = [...keysOf(bindings, waiting.action)];
      keys[waiting.slot] = chord;
      setBindings(withKeys(bindings, waiting.action, [...new Set(keys)]));
      setWaiting(null);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [waiting, bindings, setBindings]);

  const othersOn = (action: KeyAction, chord: string) =>
    (conflicts.get(chord) ?? []).filter((other) => other !== action).map((o) => k.actions[o]);

  return (
    <div className="stack">
      <section className="panel key-settings">
        <div className="panel-body">
          <p className="aside">{k.intro}</p>
          <div className="row">
            <div className="row-label">
              <span title={k.directionsHint}>{k.directions}</span>
            </div>
            <div className="row-control">
              <Segmented
                label={k.directions}
                items={[
                  { id: "view", label: k.directionsView },
                  { id: "compass", label: k.directionsCompass },
                ]}
                value={directions}
                onChange={setDirections}
              />
            </div>
          </div>
          {(Object.keys(DEFAULT_MODIFIERS) as KeyModifier[]).map((modifier) => (
            <div className="row" key={modifier}>
              <div className="row-label">
                <span>{k.modifiers[modifier]}</span>
              </div>
              <div className="row-control">
                <Select
                  aria-label={k.modifiers[modifier]}
                  value={modifierOf(bindings, modifier)}
                  onChange={(event) =>
                    setBindings(withModifier(bindings, modifier, event.target.value as Modifier))
                  }
                >
                  {MODIFIERS.map((name) => (
                    <option key={name} value={name}>
                      {k.modifierNames[name]}
                    </option>
                  ))}
                </Select>
              </div>
            </div>
          ))}
          {modifiersClash(bindings) && (
            <p className="aside key-conflict" role="alert">
              {k.modifiersClash}
            </p>
          )}
        </div>
      </section>
      {KEY_GROUPS.map(({ group, actions }) => (
        <section className="panel key-settings" key={group}>
          <div className="panel-head">
            <h2>{k.groups[group]}</h2>
          </div>
          <div className="panel-body">
            <p className="aside">{k.groupHints[group]}</p>
            <ul className="key-list">
              {actions.map((action) => {
                const keys = keysOf(bindings, action);
                const clashing = keys.flatMap((chord) => othersOn(action, chord));
                const own = bindings.keys[action] !== undefined;
                return (
                  <li
                    key={action}
                    className="key-row"
                    data-conflict={clashing.length > 0 || undefined}
                  >
                    <span className="key-action">{k.actions[action]}</span>
                    <span className="key-chords">
                      {Array.from({ length: KEYS_PER_ACTION }, (_, slot) => {
                        const chord = keys[slot];
                        const isWaiting = waiting?.action === action && waiting.slot === slot;
                        if (chord === undefined && slot > keys.length) {
                          return null;
                        }
                        if (chord === undefined) {
                          return (
                            <button
                              key="add"
                              type="button"
                              className="key-cap key-add"
                              aria-label={k.add}
                              title={k.add}
                              onClick={() => setWaiting({ action, slot })}
                            >
                              {isWaiting ? k.press : "+"}
                            </button>
                          );
                        }
                        const label = keyLabel(chord, k);
                        const others = othersOn(action, chord);
                        return (
                          <span key={chord} className="key-chord">
                            <button
                              type="button"
                              className="key-cap"
                              data-waiting={isWaiting || undefined}
                              data-conflict={others.length > 0 || undefined}
                              aria-label={k.change(label)}
                              title={
                                isWaiting
                                  ? k.pressHint
                                  : others.length > 0
                                    ? k.conflict(others)
                                    : k.change(label)
                              }
                              onClick={() => setWaiting({ action, slot })}
                            >
                              {isWaiting ? k.press : label}
                            </button>
                            {keys.length > 1 && !isWaiting && (
                              <IconButton
                                icon={X}
                                label={k.remove(label)}
                                className="key-remove"
                                onClick={() =>
                                  setBindings(
                                    withKeys(
                                      bindings,
                                      action,
                                      keys.filter((other) => other !== chord),
                                    ),
                                  )
                                }
                              />
                            )}
                          </span>
                        );
                      })}
                    </span>
                    <span className="key-tools">
                      {own && (
                        <button
                          type="button"
                          className="small quiet"
                          onClick={() =>
                            setBindings(withKeys(bindings, action, [...DEFAULT_KEYS[action]]))
                          }
                        >
                          {k.reset}
                        </button>
                      )}
                    </span>
                    {clashing.length > 0 && (
                      <p className="aside key-conflict">{k.conflict([...new Set(clashing)])}</p>
                    )}
                  </li>
                );
              })}
            </ul>
          </div>
        </section>
      ))}
      <div>
        <button type="button" disabled={!changed} onClick={() => setBindings(NO_CHANGES)}>
          {k.resetAll}
        </button>
      </div>
      {k
        .fixed(
          k.modifierNames[modifierOf(bindings, "tool.drag")],
          firstKey(bindings, "view.toolMenu", k),
        )
        .map((fixed, index) => (
          <section className="panel key-settings" key={fixed.title}>
            <div className="panel-head">
              <h2>{fixed.title}</h2>
            </div>
            <div className="panel-body">
              {index === 0 && <p className="aside">{k.fixedIntro}</p>}
              <ul className="key-list">
                {fixed.rows.map(([how, does]) => (
                  <li key={how} className="key-row key-fixed">
                    <span className="key-action">{does}</span>
                    <span className="key-how">{how}</span>
                  </li>
                ))}
              </ul>
            </div>
          </section>
        ))}
    </div>
  );
}
