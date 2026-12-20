// The tools each 3D view keeps in its bar, as pure functions of the view's
// state (rules T1 to T6 of "Tools each view keeps" in
// docs/src/features/3d-interaction.md). The views draw their bars from
// these lists, so that a tool cannot be dropped or shown twice without a
// test saying so (test/bar-tools.test.ts).

/** One tool of a bar. */
export type BarToolId =
  /** The ring of tools: the active tool's sign. */
  | "ring"
  /** The switch between objects and paths. */
  | "edit-target"
  | "wand"
  | "selection"
  /** The tools of the paths edit target. */
  | "path-tools"
  /** The floor up/down/all switch of a room. */
  | "floors"
  /** What the page adds (its paths mode, its own buttons). */
  | "page"
  /** The height cut. */
  | "cut"
  | "trees"
  | "names"
  /** Sit, lean, sleep, work: the one switch of the icons and marks of places. */
  | "actions"
  | "markings";

/** What decides a relief view's bar (the 3D map and the room view). */
export interface ReliefBar {
  /** Whether the view stands in a room (else the open world). */
  room: boolean;
  /** Whether a page lets the user choose between objects and paths. */
  editTargetAvailable: boolean;
  /** What clicks pick. */
  target: "objects" | "paths";
  /** Whether the view draws objects of its own (the open world may show only land). */
  withObjects: boolean;
  /** How many floors the room has, by its paths and else its objects. */
  floors: number;
  /** Whether there is anything to cut now. */
  cutAvailable: boolean;
  /** Whether the page gives tools of its own. */
  pageTools: boolean;
}

/** The tools of the bar of a map or room view, in the order they stand. */
export function reliefBarTools(state: ReliefBar): BarToolId[] {
  const tools: BarToolId[] = ["ring"];
  if (state.editTargetAvailable) {
    tools.push("edit-target");
  }
  if (state.target === "objects") {
    tools.push("wand");
    if (state.withObjects) {
      tools.push("selection");
    }
  } else {
    tools.push("path-tools");
  }
  if (state.room && state.floors > 1) {
    tools.push("floors");
  }
  if (state.pageTools) {
    tools.push("page");
  }
  if (state.cutAvailable) {
    tools.push("cut");
  }
  if (state.withObjects) {
    tools.push("trees");
  }
  tools.push("names");
  if (state.withObjects) {
    tools.push("actions");
  }
  tools.push("markings");
  return tools;
}

/** What decides the bar of the compare stage. */
export interface CompareBar {
  /** Whether the page gives tools of its own. */
  pageTools: boolean;
}

/** The tools of the bar of the compare stage, in the order they stand. */
export function compareBarTools(state: CompareBar): BarToolId[] {
  const tools: BarToolId[] = ["wand", "selection", "trees", "names", "actions", "markings"];
  if (state.pageTools) {
    tools.push("page");
  }
  return tools;
}

/** One tool of what the paths page adds to a bar. */
export type PathsPageToolId = "paths-mode" | "paths-display";

/** The tools the paths page adds: its mode, and with the mode on the menu of nets. Never the cut or the sit switch. */
export function pathsPageTools(modeOn: boolean): PathsPageToolId[] {
  return modeOn ? ["paths-mode", "paths-display"] : ["paths-mode"];
}
