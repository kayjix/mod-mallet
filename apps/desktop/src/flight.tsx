// Free flight in the 3D views: a switch for the camera's buttons and the
// hook that flies. While it is on the camera is not turned round a point
// but goes where the keys send it (W, A, S, D, up and down), looks where
// the mouse is moved with a button held, and changes its speed with the
// wheel; leaving it turns round the point in front of the camera. The rules
// are in `fly-camera.ts`, the keys in `key-bindings.ts`.

import { type RefObject, useCallback, useEffect, useRef, useState } from "react";
import { useSession } from "./Actions";
import { flightTexts } from "./flight-texts";
import {
  FLY_ACTIONS,
  type FlyAction,
  type FlyPose,
  flyStep,
  inputOf,
  lookBy,
  moving,
  type OrbitCamera,
  orbitOfPose,
  poseOfOrbit,
  reachAhead,
  SPEED_PER_DISTANCE,
  speedAfterWheel,
  startSpeed,
} from "./fly-camera";
import { flyFast, flyKeyOf, markFlightOpen, moveModeOpen, viewKeyOf } from "./key-bindings";
import { currentBindings, firstKey, keysHint, useKeyBindings } from "./key-settings";
import { useKeyTexts } from "./key-texts";

/** What a view gives the flight to work with. */
export interface FlightHost {
  /** The view's camera: the flight keeps it up to date, so that everything else reads it as before. */
  camera: { current: OrbitCamera };
  /** The view's frame, which keys are heard for while it is hovered or has the focus. */
  frame: RefObject<HTMLElement | null>;
  /** The height of the ground as drawn at a point, or null where it is not known. */
  groundAt: (x: number, y: number) => number | null;
  /** Draws the view anew. */
  redraw: () => void;
  /** Stops the view's own camera movement, which a flight must not fight. */
  halt?: () => void;
  /** Whether something else (the move mode) has the keys now. */
  blocked?: boolean;
}

/** What the view does with the flight. */
export interface Flight {
  on: boolean;
  toggle: () => void;
  stop: () => void;
  /** A button went down at this point: looking around starts from here. */
  lookStart: (x: number, y: number) => void;
  /** The pointer moved to this point with the button held: looks around. */
  lookMove: (x: number, y: number) => void;
  /** A turn of the wheel: sets the speed. True where the flight took it. */
  wheel: (deltaY: number) => boolean;
  /**
   * How big things near the camera are: the clip planes follow it, so that
   * what is near is not cut off while flying slowly, nor the far lost
   * while flying fast. Null while not flying.
   */
  scale: () => number | null;
}

/** The farthest ahead the point to turn round is looked for, in times the speed's distance. */
const MOST_AHEAD = 8;

/** The nearest that point comes, in times the speed's distance. */
const LEAST_AHEAD = 0.02;

/** Whether keys are for a field and not for the view. */
function inField(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    target.closest("input, select, textarea, .radial-layer, .height-cut-track") !== null
  );
}

/** Flies the view's camera; see {@link Flight}. */
export function useFlight(host: FlightHost): Flight {
  const [on, setOn] = useState(false);
  const state = useRef({
    on: false,
    pose: null as FlyPose | null,
    speed: 1,
    start: 1,
    held: new Set<FlyAction>(),
    fast: false,
    last: 0,
    frame: 0,
    look: null as { x: number; y: number } | null,
    dirty: false,
    release: null as null | (() => void),
  });
  const hostNow = useRef(host);
  hostNow.current = host;

  /** Puts the camera where the pose says: an orbit round the point in front. */
  const place = useCallback(() => {
    const s = state.current;
    const { camera, groundAt } = hostNow.current;
    if (s.pose === null) {
      return;
    }
    const base = s.speed / SPEED_PER_DISTANCE;
    const reach = Math.max(
      base * LEAST_AHEAD,
      reachAhead(s.pose, groundAt, base, base * MOST_AHEAD),
    );
    camera.current = orbitOfPose(s.pose, reach);
  }, []);

  const stop = useCallback(() => {
    const s = state.current;
    if (!s.on) {
      return;
    }
    place();
    s.on = false;
    s.pose = null;
    s.held.clear();
    s.fast = false;
    s.look = null;
    cancelAnimationFrame(s.frame);
    s.release?.();
    s.release = null;
    setOn(false);
    hostNow.current.redraw();
  }, [place]);

  const tick = useCallback(
    (now: number) => {
      const s = state.current;
      if (!s.on || s.pose === null) {
        return;
      }
      const seconds = s.last === 0 ? 0 : (now - s.last) / 1000;
      s.last = now;
      const input = inputOf(s.held);
      if (moving(input)) {
        s.pose = flyStep(s.pose, input, s.speed, seconds, s.fast);
        s.dirty = true;
      }
      if (s.dirty) {
        s.dirty = false;
        place();
        hostNow.current.redraw();
      }
      s.frame = requestAnimationFrame(tick);
    },
    [place],
  );

  const start = useCallback(() => {
    const s = state.current;
    const { camera, halt } = hostNow.current;
    if (s.on) {
      return;
    }
    halt?.();
    s.pose = poseOfOrbit(camera.current);
    s.start = startSpeed(camera.current.distance);
    s.speed = s.start;
    s.held.clear();
    s.last = 0;
    s.on = true;
    s.dirty = true;
    s.release = markFlightOpen();
    setOn(true);
    s.frame = requestAnimationFrame(tick);
  }, [tick]);

  const toggle = useCallback(() => {
    if (state.current.on) {
      stop();
    } else if (!moveModeOpen()) {
      start();
    }
  }, [start, stop]);

  // The move mode and the flight do not share the keys: moving ends the flight.
  const blocked = host.blocked === true;
  useEffect(() => {
    if (blocked) {
      stop();
    }
  }, [blocked, stop]);

  // The keys; heard before the view's own, for the view that is hovered or has the focus.
  useEffect(() => {
    // The view looked at: hovered, or holding the focus (the keys of a page that has the focus elsewhere stay its own).
    const aimed = () => {
      const element = hostNow.current.frame.current;
      return (
        element !== null && (element.contains(document.activeElement) || element.matches(":hover"))
      );
    };
    const onKeyDown = (event: KeyboardEvent) => {
      const s = state.current;
      // A field or a button that a key presses keeps its keys.
      const pressesButton =
        (event.key === "Enter" || event.key === " ") &&
        event.target instanceof HTMLElement &&
        event.target.closest("button, a") !== null;
      if (inField(event.target) || pressesButton) {
        return;
      }
      const bindings = currentBindings();
      if (s.on) {
        s.fast = flyFast(bindings, event);
        if (event.key === "Escape") {
          stop();
          return;
        }
      }
      if (!aimed()) {
        return;
      }
      if (!moveModeOpen() && !event.repeat && viewKeyOf(bindings, event) === "view.fly") {
        if (!s.on || flyKeyOf(bindings, event) === null) {
          event.preventDefault();
          event.stopImmediatePropagation();
          toggle();
          return;
        }
      }
      if (!s.on) {
        return;
      }
      const action = flyKeyOf(bindings, event);
      if (action !== null) {
        event.preventDefault();
        event.stopImmediatePropagation();
        s.held.add(action);
      }
    };
    const onKeyUp = (event: KeyboardEvent) => {
      const s = state.current;
      if (!s.on) {
        return;
      }
      const bindings = currentBindings();
      s.fast = flyFast(bindings, event);
      const action = flyKeyOf(bindings, event);
      if (action !== null) {
        s.held.delete(action);
      }
    };
    const onBlur = () => {
      state.current.held.clear();
      state.current.fast = false;
    };
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("keyup", onKeyUp, true);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("keyup", onKeyUp, true);
      window.removeEventListener("blur", onBlur);
    };
  }, [toggle, stop]);

  // Leaving the view ends the flight, and with it the claim on the keys.
  useEffect(() => stop, [stop]);

  return {
    on,
    toggle,
    stop,
    lookStart: (x, y) => {
      state.current.look = { x, y };
    },
    lookMove: (x, y) => {
      const s = state.current;
      if (!s.on || s.pose === null || s.look === null) {
        return;
      }
      s.pose = lookBy(s.pose, x - s.look.x, y - s.look.y);
      s.look = { x, y };
      s.dirty = true;
    },
    wheel: (deltaY) => {
      const s = state.current;
      if (!s.on) {
        return false;
      }
      s.speed = speedAfterWheel(s.speed, deltaY, s.start);
      s.dirty = true;
      return true;
    },
    scale: () => (state.current.on ? state.current.speed / SPEED_PER_DISTANCE : null),
  };
}

/** The flight's button for the camera's group: what it says in its tooltip, with the keys as bound now. */
export function useFlightButton(flight: Flight): {
  on: boolean;
  onToggle: () => void;
  label: string;
} {
  const { lang } = useSession();
  const k = useKeyTexts();
  const [bindings] = useKeyBindings();
  const t = flightTexts[lang];
  const key = firstKey(bindings, "view.fly", k);
  const hint = key === "" ? "" : ` (${key})`;
  const keys = (...actions: FlyAction[]) =>
    actions.map((action) => keysHint(bindings, action, k).replaceAll(", ", "/")).join(" ");
  const label = flight.on
    ? t.toolOn(hint)
    : t.tool(
        hint,
        t.keysLine(
          keys(...FLY_ACTIONS.slice(0, 4)),
          keys("fly.up", "fly.down"),
          k.modifierNames[bindings.modifiers["fly.fast"] ?? "Shift"],
        ),
      );
  return { on: flight.on, onToggle: flight.toggle, label };
}
