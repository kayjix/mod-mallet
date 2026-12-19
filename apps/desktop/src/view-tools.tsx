// The tools every 3D view shares (Map collisions, the map's relief, an
// interior, the guided review's three views): markings, trees, places
// where characters do something, and the camera's buttons. Their state is
// the same in every view, so that switching one off in one place shows
// in the others, with the same way back.

import { Eye as EyeIcon, EyeOff, MapPin, Minus, Plane, Tags, Type } from "lucide-react";
import { createContext, type ReactNode, useContext, useEffect, useSyncExternalStore } from "react";
import { useSession } from "./Actions";
import { ActionIconsToggle } from "./action-places";
import type { Lang } from "./i18n";
import { moveModeOpen, viewKeyOf } from "./key-bindings";
import { currentBindings, firstKey, useKeyBindings } from "./key-settings";
import { useKeyTexts } from "./key-texts";
import { DEFAULT_NAMES, type NamesMode, nextNamesMode, parseNamesMode } from "./names-mode";
import { Icon } from "./ui/icon";
import { IconToggle } from "./ui/icon-badge";
import { FitIcon, FromAboveIcon, TreeIcon } from "./ui/view-icons";
import { viewToolTexts } from "./view-tool-texts";

/** A switch remembered across the window's views and its next start. */
interface SharedSwitch {
  key: string;
  now: boolean;
  listeners: Set<() => void>;
}

function sharedSwitch(key: string, fallback: boolean): SharedSwitch {
  let now = fallback;
  try {
    const stored = window.localStorage.getItem(key);
    now = stored === null ? fallback : stored === "on";
  } catch {
    // Only a convenience.
  }
  return { key, now, listeners: new Set() };
}

function setSwitch(shared: SharedSwitch, value: boolean) {
  shared.now = value;
  try {
    window.localStorage.setItem(shared.key, value ? "on" : "off");
  } catch {
    // Kept for this run only.
  }
  for (const listener of shared.listeners) {
    listener();
  }
}

function useShared(shared: SharedSwitch): [boolean, (value: boolean) => void] {
  const value = useSyncExternalStore(
    (listener) => {
      shared.listeners.add(listener);
      return () => shared.listeners.delete(listener);
    },
    () => shared.now,
  );
  return [value, (next) => setSwitch(shared, next)];
}

const markings = sharedSwitch("mallet.markings", true);
// Trees around a building hide it: left out unless wanted.
const trees = sharedSwitch("mallet.trees", false);
// The names: of places only to start with, so that the view stays calm;
// what is pointed at is named in a tooltip.
const names = sharedNames();

interface SharedNames {
  now: NamesMode;
  listeners: Set<() => void>;
}

function sharedNames(): SharedNames {
  let now = DEFAULT_NAMES;
  try {
    now = parseNamesMode(window.localStorage.getItem("mallet.names"));
  } catch {
    // Only a convenience.
  }
  return { now, listeners: new Set() };
}

function setNames(value: NamesMode) {
  names.now = value;
  try {
    window.localStorage.setItem("mallet.names", value);
  } catch {
    // Kept for this run only.
  }
  for (const listener of names.listeners) {
    listener();
  }
}

/** Whether the views tint the parts of collisions and show what is hidden as ghosts. */
export function useMarkings(): [boolean, (on: boolean) => void] {
  return useShared(markings);
}

/** Whether the views draw the trees, plants and grass placed near. */
export function useTreesShown(): [boolean, (on: boolean) => void] {
  return useShared(trees);
}

/** What the views write as names: nothing, places only, or everything. */
export function useNamesMode(): [NamesMode, (mode: NamesMode) => void] {
  const value = useSyncExternalStore(
    (listener) => {
      names.listeners.add(listener);
      return () => names.listeners.delete(listener);
    },
    () => names.now,
  );
  return [value, setNames];
}

/**
 * What a page puts in place of the markings switch: the eye at the right of
 * the bar then switches what the page says (the repair of the page of paths)
 * and the markings, which a page without collisions has no use for, are left
 * out. Its ring tool follows.
 */
export interface MarkingsReplacement {
  on: boolean;
  onChange: (on: boolean) => void;
  /** What it switches, in words: the tooltip. */
  label: string;
}

const MarkingsReplaced = createContext<MarkingsReplacement | null>(null);

/** Gives the views inside it another meaning for the eye of the markings. */
export const ReplaceMarkings = MarkingsReplaced.Provider;

/** The replacement of the markings switch the page gave, if any. */
export function useMarkingsReplacement(): MarkingsReplacement | null {
  return useContext(MarkingsReplaced);
}

/** An eye, open or struck through. */
export function Eye({ open }: { open: boolean }) {
  return <Icon of={open ? EyeIcon : EyeOff} className="eye" />;
}

/**
 * The switch of the markings, one sign (ADR 0095), with what they mean
 * shown below it while it is pointed at or focused: `legend` where the
 * page says it better, else the general one.
 */
export function MarkingsTool({ legend }: { legend?: ReactNode }) {
  const { lang } = useSession();
  const v = viewToolTexts[lang];
  const [on, setOn] = useMarkings();
  const [bindings] = useKeyBindings();
  const k = useKeyTexts();
  const replaced = useMarkingsReplacement();
  if (replaced !== null) {
    return (
      <span className="view-tool markings-tool">
        <IconToggle
          on={replaced.on}
          onChange={replaced.onChange}
          icon={<Eye open={replaced.on} />}
          label={replaced.label}
        />
      </span>
    );
  }
  return (
    <span className="view-tool markings-tool">
      <IconToggle
        on={on}
        onChange={setOn}
        icon={<Eye open={on} />}
        label={`${v.markings}: ${v.markingsHint(firstKey(bindings, "spots.markings", k))}`}
      />
      {on && legend !== null && (
        <span className="view-legend view-legend-tip" aria-hidden="true">
          {legend === undefined ? <DefaultLegend lang={lang} /> : legend}
        </span>
      )}
    </span>
  );
}

function DefaultLegend({ lang }: { lang: Lang }) {
  const v = viewToolTexts[lang];
  return (
    <>
      <span className="work-legend-focus" /> {v.legendCollisions}
      <span className="work-legend-ghost" /> {v.legendHidden}
    </>
  );
}

/**
 * The switch of the names, the T of every 3D view's toolbar: off, no text
 * is drawn and what is pointed at is named in a tooltip; places, the names
 * of cities and other places; everything, the names of all marked objects
 * as well. Remembered for the window, the same in every view. The key can
 * be set in the settings like the other keys of the views; it works while
 * no text is being typed and no move mode is open. A view without places
 * goes from off straight to everything.
 */
export function NamesTool({ places = true }: { places?: boolean }) {
  const { lang } = useSession();
  const v = viewToolTexts[lang];
  const [stored, setMode] = useNamesMode();
  const mode: NamesMode = !places && stored === "places" ? "off" : stored;
  const [bindings] = useKeyBindings();
  const k = useKeyTexts();
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target instanceof HTMLElement ? event.target : null;
      if (event.defaultPrevented || target?.closest("input, select, textarea") != null) {
        return;
      }
      if (viewKeyOf(currentBindings(), event) === "view.names" && !moveModeOpen()) {
        event.preventDefault();
        const now = !places && names.now === "places" ? "off" : names.now;
        setMode(nextNamesMode(now, places));
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [setMode, places]);
  const label = `${v.names}: ${v.namesState[mode]}. ${v.namesHint(firstKey(bindings, "view.names", k), places)}`;
  return (
    <span className="view-tool names-tool">
      <button
        type="button"
        className="icon-toggle"
        aria-pressed={mode !== "off"}
        title={label}
        aria-label={label}
        onClick={() => setMode(nextNamesMode(mode, places))}
      >
        <Icon
          of={mode === "places" ? MapPin : mode === "all" ? Tags : Type}
          className="view-sign"
        />
      </button>
    </span>
  );
}

/** The switch of the trees, plants and grass. */
export function TreesTool() {
  const { lang } = useSession();
  const v = viewToolTexts[lang];
  const [on, setOn] = useTreesShown();
  return (
    <span className="view-tool">
      <IconToggle
        on={on}
        onChange={setOn}
        icon={<TreeIcon />}
        label={`${v.trees}: ${v.treesHint}`}
      />
    </span>
  );
}

/** The switch of the icons of places where characters do something, in the bar. */
export function ActionsTool() {
  return <ActionIconsToggle className="view-tool" compact />;
}

/** The camera's buttons: closer, farther, from above, and everything in view. */
export function CameraTools({
  onZoom,
  onTop,
  onFit,
  fitLabel,
  fly,
}: {
  /** Closer (below 1) or farther (above 1), by this factor; none where the view cannot. */
  onZoom?: (factor: number) => void;
  onTop: () => void;
  onFit: () => void;
  /** What "everything in view" is called here, if not "Show all". */
  fitLabel?: string;
  /** Free flight (its button says in its tooltip how it is flown); none where the view cannot. */
  fly?: { on: boolean; onToggle: () => void; label: string };
}) {
  const { lang } = useSession();
  const v = viewToolTexts[lang];
  return (
    <>
      {fly !== undefined && (
        <button
          type="button"
          className="map-zoom-button"
          aria-pressed={fly.on}
          onClick={fly.onToggle}
          aria-label={fly.label}
          title={fly.label}
        >
          <Icon of={Plane} />
        </button>
      )}
      {onZoom !== undefined && (
        <>
          <button
            type="button"
            className="map-zoom-button"
            onClick={() => onZoom(1 / 1.5)}
            aria-label={v.zoomIn}
            title={v.zoomIn}
          >
            +
          </button>
          <button
            type="button"
            className="map-zoom-button"
            onClick={() => onZoom(1.5)}
            aria-label={v.zoomOut}
            title={v.zoomOut}
          >
            <Icon of={Minus} />
          </button>
        </>
      )}
      <button
        type="button"
        className="map-zoom-button"
        onClick={onTop}
        aria-label={v.fromAbove}
        title={v.fromAbove}
      >
        <FromAboveIcon />
      </button>
      <button
        type="button"
        className="map-zoom-button"
        onClick={onFit}
        aria-label={fitLabel ?? v.showAll}
        title={fitLabel ?? v.showAll}
      >
        <FitIcon />
      </button>
    </>
  );
}
