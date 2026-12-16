// The tools other code adds to the 3D views (ADR 0095): each names its
// edit target, its sign and words, when it can work on what is picked,
// and what it does. The views put them in the bar and the ring of tools
// of that target; the tools of paths (connect, block, fill, attach a door)
// plug in here. Registering an id again replaces the tool, so that a
// later registration (the window's own, over a default) wins.

import { type ReactNode, useSyncExternalStore } from "react";
import type { AreaPaths } from "./generated/area-paths";
import type { Lang } from "./i18n";
import type { PathPiece } from "./path-picking";
import type { EditTarget, ToolDial } from "./view-tool-control";

/** What a tool of paths gets to work on. */
export interface PathToolContext {
  /** The pieces picked, triangles and edges. */
  pieces: PathPiece[];
  /** The paths of the area shown, which the pieces are of. */
  paths: AreaPaths;
  /** The worldspace or interior cell shown. */
  place: string | null;
  interior: boolean;
  /** Picks no piece. */
  clear: () => void;
}

/** A tool added to the views. */
export interface RegisteredTool {
  id: string;
  target: EditTarget;
  label: (lang: Lang) => string;
  icon: () => ReactNode;
  /** Where it stands in the bar and the ring: lower first. */
  order?: number;
  /** Whether it can work with nothing picked, as attaching a chosen door to the nearest path. */
  free?: boolean;
  /**
   * Whether it can work on what is picked now: true, or why not in a few
   * words (shown in its tooltip while it is greyed out).
   */
  ready?: (context: PathToolContext, lang: Lang) => true | string;
  /** Does it; the words of what happened for the hint over the view, if any. */
  run: (context: PathToolContext) => string | undefined | Promise<string | undefined>;
  /** Its dials for the ring, if it has a level or a strength. */
  dials?: (lang: Lang) => { level?: ToolDial; strength?: ToolDial };
}

const tools = new Map<string, RegisteredTool>();
let version = 0;
const listeners = new Set<() => void>();

function changed() {
  version += 1;
  for (const listener of listeners) {
    listener();
  }
}

/** Adds a tool to the views, or replaces the one of the same id; gives back how to take it out again. */
export function registerViewTool(tool: RegisteredTool): () => void {
  tools.set(tool.id, tool);
  changed();
  return () => {
    if (tools.get(tool.id) === tool) {
      tools.delete(tool.id);
      changed();
    }
  };
}

/** The tools added for `target`, in their order. */
export function registeredTools(target: EditTarget): RegisteredTool[] {
  return [...tools.values()]
    .filter((tool) => tool.target === target)
    .sort((a, b) => (a.order ?? 50) - (b.order ?? 50));
}

/** The tools added for `target`, followed as they change. */
export function useRegisteredTools(target: EditTarget): RegisteredTool[] {
  useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => version,
  );
  return registeredTools(target);
}
