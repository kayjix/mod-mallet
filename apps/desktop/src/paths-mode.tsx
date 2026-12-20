// The paths mode of the 3D views (ADR 0071): where characters walk around
// the point looked at, who made each piece of it, where the current choices
// leave paths over nothing, and where characters sit, lean, sleep or work.
// It draws through the views' layer of paths (`paths-layer.ts`), under the
// repair a spot shows (ADR 0058), and leaves the ways of ADR 0059 to
// `reach.tsx`.

import { Footprints } from "lucide-react";
import { type ReactNode, useEffect, useMemo, useState } from "react";
import { useSession } from "./Actions";
import { useActionIconsShown } from "./action-places";
import { movesForWays } from "./carried-moves";
import { useEditTarget } from "./edit-target";
import { useGameLack } from "./game-lacks";
import type { ActionPlace, AreaObjects } from "./generated/area-objects";
import type { AreaPaths } from "./generated/area-paths";
import type { AreaRoutes } from "./generated/area-routes";
import type { PathBuild } from "./generated/path-build-check";
import type { MapSpot, ObjectMove, ObjectRef } from "./generated/rendered-report";
import { IncompleteChip } from "./incomplete-chip";
import { incompleteTexts } from "./incomplete-texts";
import { useKeyHint } from "./key-settings";
import { CELL } from "./map-places";
import type { PatchChoices } from "./patch";
import { pathBuildsOf } from "./path-builds";
import type { MarkShape, PathGroup, PathMarks, PathPattern, PathsOverlay } from "./paths-layer";
import { LegendBox } from "./paths-legend-box";
import { pathsModeTexts } from "./paths-mode-texts";
import { PATH_OPACITIES, pathsOpacity } from "./paths-opacity";
import { pieceStyle } from "./paths-repair-view";
import { REPAIR, repairKey } from "./repair-paths";
import { type RoutesTexts, routesTexts } from "./routes-texts";
import {
  changedRoutes,
  countRoutes,
  ROUTE_COLOURS,
  ROUTE_STYLES,
  type RouteStyle,
  STATE_COLOURS,
} from "./routes-view";
import { Icon } from "./ui/icon";
import { useShared } from "./use-shared";
import { viewControlTexts } from "./view-control-texts";
import type { ViewToolSpec } from "./view-tool-control";
import "./paths-mode.css";
import { IconToggle } from "./ui/icon-badge";

type Colour = [number, number, number, number];

/** One kind of piece of path: its colour and pattern, here and in the legend. */
interface Style {
  colour: Colour;
  pattern: PathPattern;
}

/**
 * The kinds of pieces of path, in colours of the Okabe–Ito palette that
 * stay apart for most eyes, and patterns that tell them apart without
 * colour.
 */
const PATH_STYLES = {
  game: { colour: [0.34, 0.71, 0.91, 0.3], pattern: "solid" },
  mod: { colour: [0.9, 0.62, 0.0, 0.55], pattern: "stripes" },
  repaired: { colour: [0.0, 0.62, 0.45, 0.65], pattern: "dots" },
  takenOut: { colour: [0.84, 0.37, 0.0, 0.85], pattern: "outline" },
  overNothing: { colour: [0.8, 0.47, 0.65, 0.85], pattern: "hatch" },
  highlight: { colour: [0.94, 0.89, 0.26, 0.8], pattern: "solid" },
} satisfies Record<string, Style>;

type StyleName = keyof typeof PATH_STYLES;

/** One kind of mark: its shape, colour and size. */
interface MarkStyle {
  shape: MarkShape;
  colour: Colour;
  size: number;
}

/** The marks, told apart by shape first and colour second. */
const MARK_STYLES = {
  door: { shape: "square", colour: [1, 1, 1, 0.95], size: 11 },
  link: { shape: "dot", colour: [0.75, 0.82, 0.9, 0.8], size: 7 },
  sit: { shape: "circle", colour: [0.94, 0.89, 0.26, 1], size: 12 },
  lean: { shape: "triangle", colour: [0.6, 0.8, 1.0, 1], size: 13 },
  sleep: { shape: "diamond", colour: [0.0, 0.45, 0.7, 1], size: 13 },
  work: { shape: "square", colour: [0.84, 0.37, 0.0, 1], size: 10 },
  other: { shape: "dot", colour: [0.8, 0.8, 0.8, 0.9], size: 9 },
  problem: { shape: "ring", colour: [0.8, 0.47, 0.65, 1], size: 34 },
  problemChosen: { shape: "ring", colour: [0.0, 0.62, 0.45, 1], size: 34 },
  mapPlace: { shape: "circle", colour: [1, 1, 1, 0.95], size: 10 },
  marker: { shape: "diamond", colour: [0.8, 0.47, 0.65, 1], size: 10 },
} satisfies Record<string, MarkStyle>;

type MarkName = keyof typeof MARK_STYLES;

/** The mark of each kind of action place (ADR 0069): sit, lean and sleep apart, all work alike. */
const MARK_OF_KIND: Record<ActionPlace["kind"], MarkName> = {
  sit: "sit",
  lean: "lean",
  sleep: "sleep",
  "chop-wood": "work",
  mine: "work",
  smith: "work",
  craft: "work",
  cook: "work",
  work: "work",
  pray: "other",
  stand: "other",
  other: "other",
};

/** The farthest around the point that is read, in game units, as the engine reads it. */
const MAX_RADIUS = 2.5 * CELL;

/** Reads a remembered switch, `fallback` where none is remembered; only a convenience. */
function rememberedSwitch(name: string, fallback = false): boolean {
  try {
    const kept = localStorage.getItem(name);
    return kept === null ? fallback : kept === "on";
  } catch {
    return fallback;
  }
}

/** A switch remembered in this browser; only a convenience. */
function useSwitch(name: string, fallback = false): [boolean, (on: boolean) => void] {
  const [on, setOn] = useState(() => rememberedSwitch(name, fallback));
  return [
    on,
    (next) => {
      setOn(next);
      try {
        localStorage.setItem(name, next ? "on" : "off");
      } catch {
        // Only a convenience.
      }
    },
  ];
}

/** An object by plugin and number, as the keys of the analyses spell it. */
function refKey(object: ObjectRef): string {
  return `${object.plugin.toLowerCase()}:${object.localId}`;
}

/** What is asked of the engine for the area shown, or why nothing is. */
type Asked = { key: string; paths: AreaPaths | null } | null;

/**
 * The paths of the area shown: `undefined` while reading, `null` if they
 * cannot be read, `"far"` where no area is shown.
 */
function useAreaPaths(
  on: boolean,
  area: AreaObjects | null,
  interior: boolean,
  hidden: ObjectRef[],
): AreaPaths | null | undefined | "far" {
  const { api } = useSession();
  const hiddenKey = useMemo(() => hidden.map(refKey).sort().join(";"), [hidden]);
  let key: string | null = null;
  if (on && area !== null) {
    if (interior) {
      key = `${area.world}|inside|${hiddenKey}`;
    } else {
      const radius = Math.min(area.radius, MAX_RADIUS);
      const [x, y] = area.centre;
      const cell = (value: number) => Math.floor(value / CELL);
      key = `${area.world}|${cell(x - radius)},${cell(x + radius)},${cell(y - radius)},${cell(
        y + radius,
      )}|${hiddenKey}`;
    }
  }
  const [asked, setAsked] = useState<Asked>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the area and the objects are compared by `key`.
  useEffect(() => {
    if (key === null || area === null) {
      return;
    }
    let outdated = false;
    const centre = interior ? null : area.centre;
    api
      .areaPaths(
        area.world,
        centre?.[0] ?? null,
        centre?.[1] ?? null,
        Math.min(area.radius, MAX_RADIUS),
        hidden,
      )
      .then((paths) => {
        if (!outdated) {
          setAsked({ key, paths });
        }
      })
      .catch(() => {
        if (!outdated) {
          setAsked({ key, paths: null });
        }
      });
    return () => {
      outdated = true;
    };
  }, [api, key]);
  if (!on) {
    return undefined;
  }
  if (area === null) {
    return "far";
  }
  return asked !== null && asked.key === key ? asked.paths : undefined;
}

/**
 * The ways characters walk in the area shown (ADR 0106), with what the
 * choices that hide `hidden` and repair the meshes `repaired` do to them:
 * `undefined` while finding them, `null` if they cannot be found,
 * `"far"` where no area is shown.
 */
function useAreaRoutes(
  on: boolean,
  area: AreaObjects | null,
  interior: boolean,
  hidden: ObjectRef[],
  repaired: string[],
  /** What the choices move there, and the regions they lay anew: the ways follow both. */
  moved: { moves: ObjectMove[]; builds: PathBuild[] },
): AreaRoutes | null | undefined | "far" {
  const { api } = useSession();
  const choicesKey = useMemo(
    () =>
      `${hidden.map(refKey).sort().join(";")}|${[...repaired].sort().join(";")}|${
        moved.moves.length === 0 ? "" : JSON.stringify(moved)
      }`,
    [hidden, repaired, moved],
  );
  let key: string | null = null;
  if (on && area !== null) {
    const centre = interior ? "inside" : `${area.centre.join(",")}|${area.radius}`;
    key = `${area.world}|${centre}|${choicesKey}`;
  }
  const [found, setFound] = useState<{ key: string; routes: AreaRoutes | null } | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the area and the choices are compared by `key`.
  useEffect(() => {
    if (key === null || area === null) {
      return;
    }
    let outdated = false;
    const centre = interior ? null : area.centre;
    api
      .areaRoutes(
        area.world,
        centre?.[0] ?? null,
        centre?.[1] ?? null,
        Math.min(area.radius, MAX_RADIUS),
        hidden,
        repaired,
        moved.moves,
        // Without a move the ways are those over the paths as they are, as before.
        moved.moves.length === 0 ? [] : moved.builds,
      )
      .then((routes) => {
        if (!outdated) {
          setFound({ key, routes });
        }
      })
      .catch(() => {
        if (!outdated) {
          setFound({ key, routes: null });
        }
      });
    return () => {
      outdated = true;
    };
  }, [api, key]);
  if (!on) {
    return undefined;
  }
  if (area === null) {
    return "far";
  }
  if (found === null) {
    return undefined;
  }
  // While the next ones are found, the last ones of the same place stay drawn.
  return found.key === key || found.key.startsWith(`${area.world}|`) ? found.routes : undefined;
}

/** A spot where the current choices leave paths over nothing. */
interface PathsProblem {
  key: string;
  /** The collision it belongs to, if one is listed. */
  spot: MapSpot | null;
  /** The names of the objects that carry the paths. */
  names: string;
  /** How many pieces of path lie over them. */
  pieces: number;
  /** Whether the repair of every mesh concerned is chosen (ADR 0058). */
  repairChosen: boolean;
  /** Where to mark it: the middle of the pieces, in game units. */
  at: [number, number, number];
}

/** The middle of triangle `triangle` of a mesh, in game units. */
function middleOf(
  vertices: number[],
  triangles: number[],
  triangle: number,
): [number, number, number] {
  const at: [number, number, number] = [0, 0, 0];
  for (let corner = 0; corner < 3; corner++) {
    const vertex = triangles[triangle * 3 + corner] ?? 0;
    at[0] += (vertices[vertex * 3] ?? 0) / 3;
    at[1] += (vertices[vertex * 3 + 1] ?? 0) / 3;
    at[2] += (vertices[vertex * 3 + 2] ?? 0) / 3;
  }
  return at;
}

/**
 * The spots of `spots` whose parts carry paths over nothing in `paths`,
 * and how many other objects asked about do.
 */
function pathsProblems(
  paths: AreaPaths,
  spots: MapSpot[],
  choices: PatchChoices,
): { problems: PathsProblem[]; others: number } {
  const spotOf = new Map<string, MapSpot>();
  for (const spot of spots) {
    for (const part of spot.parts ?? []) {
      spotOf.set(refKey(part.object), spot);
    }
  }
  const meshes = new Map(paths.navmeshes.map((mesh) => [mesh.navmesh, mesh]));
  const found = new Map<
    string,
    {
      spot: MapSpot | null;
      names: Set<string>;
      pieces: number;
      navmeshes: Set<string>;
      sum: [number, number, number];
    }
  >();
  const others = new Set<string>();
  for (const over of paths.overHidden) {
    const mesh = meshes.get(over.navmesh);
    if (mesh === undefined) {
      continue;
    }
    const spot = spotOf.get(refKey(over.object)) ?? null;
    if (spot === null) {
      others.add(refKey(over.object));
      continue;
    }
    const key = `${spot.finding}|${spot.position?.join(",") ?? ""}`;
    const entry = found.get(key) ?? {
      spot,
      names: new Set<string>(),
      pieces: 0,
      navmeshes: new Set<string>(),
      sum: [0, 0, 0] as [number, number, number],
    };
    const part = (spot.parts ?? []).find(
      (candidate) => refKey(candidate.object) === refKey(over.object),
    );
    entry.names.add(part?.name ?? `${over.object.plugin} ${over.object.localId.toString(16)}`);
    entry.navmeshes.add(over.navmesh);
    for (const triangle of over.triangles) {
      const middle = middleOf(mesh.vertices, mesh.triangles, triangle);
      entry.sum[0] += middle[0];
      entry.sum[1] += middle[1];
      entry.sum[2] += middle[2];
    }
    entry.pieces += over.triangles.length;
    found.set(key, entry);
  }
  const problems = [...found.entries()].map(([key, entry]) => ({
    key,
    spot: entry.spot,
    names: [...entry.names].join(", "),
    pieces: entry.pieces,
    repairChosen: [...entry.navmeshes].every(
      (navmesh) => (choices[repairKey(navmesh)] ?? null) !== null,
    ),
    at: entry.sum.map((value) => value / Math.max(1, entry.pieces)) as [number, number, number],
  }));
  problems.sort((a, b) => b.pieces - a.pieces);
  return { problems, others: others.size };
}

/** How many pieces of each kind are in view, and of each mod. */
interface Counts {
  styles: Record<StyleName, number>;
  /** By the maker's place in {@link AreaPaths.makers}. */
  makers: Map<number, number>;
}

/** What the paths mode draws: groups of triangles and marks. */
function pathsOverlay(
  paths: AreaPaths,
  options: {
    highlight: number | null;
    actions: ActionPlace[] | null;
    problems: PathsProblem[];
    /** The place as the game has it today: no repair of Mod Mallet is drawn. */
    asInGame?: boolean;
  },
): { groups: PathGroup[]; marks: PathMarks[]; counts: Counts } {
  const corners: Record<StyleName, number[]> = {
    game: [],
    mod: [],
    repaired: [],
    takenOut: [],
    overNothing: [],
    highlight: [],
  };
  const counts: Counts = {
    styles: { game: 0, mod: 0, repaired: 0, takenOut: 0, overNothing: 0, highlight: 0 },
    makers: new Map(),
  };
  const push = (into: number[], vertices: number[], triangles: number[], triangle: number) => {
    for (let corner = 0; corner < 3; corner++) {
      const vertex = triangles[triangle * 3 + corner] ?? 0;
      into.push(
        vertices[vertex * 3] ?? 0,
        vertices[vertex * 3 + 1] ?? 0,
        vertices[vertex * 3 + 2] ?? 0,
      );
    }
  };
  const marks: Record<MarkName, number[]> = {
    door: [],
    link: [],
    sit: [],
    lean: [],
    sleep: [],
    work: [],
    other: [],
    problem: [],
    problemChosen: [],
    mapPlace: [],
    marker: [],
  };
  for (const mesh of paths.navmeshes) {
    const out = new Set(mesh.takenOut);
    mesh.madeBy.forEach((maker, triangle) => {
      const style: StyleName | null = pieceStyle(
        paths.makers[maker]?.kind ?? "mod",
        out.has(triangle),
        options.asInGame === true,
      );
      if (style === null) {
        return;
      }
      if (style !== "takenOut") {
        counts.makers.set(maker, (counts.makers.get(maker) ?? 0) + 1);
      }
      counts.styles[style] += 1;
      push(
        corners[options.highlight === maker ? "highlight" : style],
        mesh.vertices,
        mesh.triangles,
        triangle,
      );
    });
    for (const door of mesh.doors) {
      marks.door.push(...door);
    }
    for (const link of mesh.links) {
      marks.link.push(...link);
    }
  }
  const meshes = new Map(paths.navmeshes.map((mesh) => [mesh.navmesh, mesh]));
  for (const over of paths.overHidden) {
    const mesh = meshes.get(over.navmesh);
    if (mesh === undefined) {
      continue;
    }
    for (const triangle of over.triangles) {
      push(corners.overNothing, mesh.vertices, mesh.triangles, triangle);
      counts.styles.overNothing += 1;
    }
  }
  for (const place of options.actions ?? []) {
    marks[MARK_OF_KIND[place.kind]].push(
      place.position[0] ?? 0,
      place.position[1] ?? 0,
      place.position[2] ?? 0,
    );
  }
  for (const problem of options.problems) {
    marks[problem.repairChosen ? "problemChosen" : "problem"].push(...problem.at);
  }
  // Lit up, one mod's paths stand out: the others step back.
  const dim = options.highlight !== null;
  const groups: PathGroup[] = (
    ["game", "mod", "repaired", "takenOut", "highlight", "overNothing"] as StyleName[]
  )
    .filter((name) => corners[name].length > 0)
    .map((name) => {
      const { colour, pattern } = PATH_STYLES[name];
      const [r, g, b, a] = colour;
      const faded = dim && name !== "highlight" && name !== "overNothing";
      return {
        kind: name,
        corners: new Float32Array(corners[name]),
        colour: [r, g, b, faded ? a * 0.35 : a] as Colour,
        pattern,
        edges: !faded,
      };
    });
  const drawn: PathMarks[] = (Object.keys(marks) as MarkName[])
    .filter((name) => marks[name].length > 0)
    .map((name) => ({ ...MARK_STYLES[name], points: new Float32Array(marks[name]) }));
  return { groups, marks: drawn, counts };
}

/** The repair a spot shows (ADR 0058) on top of the paths mode, or either alone. */
export function withPaths(
  mode: Pick<PathsOverlay, "groups" | "marks"> | null,
  repair: PathsOverlay | null,
): PathsOverlay | null {
  if (mode === null) {
    return repair;
  }
  return { removed: repair?.removed ?? [], added: repair?.added ?? [], ...mode };
}

/** What a view needs from the paths mode. */
export interface PathsMode {
  /** Whether the mode is on. */
  on: boolean;
  /** The switches for the bar over the view. */
  tool: ReactNode;
  /** The legend and the problems in view, to show over the view. */
  legend: ReactNode;
  /**
   * What to draw, without a repair; null while off: the ways characters
   * walk, or the triangles where clicks pick paths (ADR 0106).
   */
  overlay: Pick<PathsOverlay, "groups" | "marks" | "routes"> | null;
  /** The mode as a tool of the views' ring, its opacity on the wheel (ADR 0095). */
  spec: ViewToolSpec;
  /** The paths read for the area, for picking their pieces (ADR 0095); null while off or unread. */
  paths: AreaPaths | null;
  /** Turns the mode on, for picking pieces of path. */
  show: () => void;
}

/**
 * The paths mode for a view: `area` as the view tells it (`onArea`),
 * `interior` whether it is an interior cell, `hidden` the objects the
 * choices hide, `spots` the collisions listed, and `onOpen` opens one.
 */
export function usePathsMode(input: {
  area: AreaObjects | null;
  interior: boolean;
  hidden: ObjectRef[];
  spots: MapSpot[];
  onOpen?: (spot: MapSpot) => void;
  /**
   * Where this view remembers whether the mode is on, and whether it
   * starts on; one switch for every view where left out.
   */
  remember?: { name: string; on: boolean };
  /**
   * Whether the triangles are shown whatever clicks pick, as on the page
   * of paths where repairs are judged; elsewhere the ways characters walk
   * are shown, and the triangles only while clicks pick paths (ADR 0106).
   */
  mesh?: boolean;
  /**
   * What the view adds to the one legend of the mode, as on the page of
   * paths where the repair is part of it; shown with the triangles only.
   */
  extra?: ReactNode;
  /** The switch of what the view shows, which stays in sight when the legend is closed. */
  switcher?: ReactNode;
  /**
   * Shows the paths as the game has them now: no repair of the patch
   * counts, nor its choices in the problems.
   */
  asInGame?: boolean;
}): PathsMode {
  const { lang, patchChoices: decided } = useSession();
  const patchChoices = useMemo<PatchChoices>(
    () => (input.asInGame === true ? {} : decided),
    [decided, input.asInGame],
  );
  const p = pathsModeTexts[lang];
  const w = routesTexts[lang];
  const notRead = useGameLack("walkways");
  const [on, setOn] = useSwitch(
    input.remember?.name ?? "mod-mallet.paths-mode",
    input.remember?.on ?? false,
  );
  // One switch for the places where characters sit, lean, sleep or work: the bar's (rule T3), for the icons and the marks alike.
  const actions = useActionIconsShown();
  const [pointed, setPointed] = useState<number | null>(null);
  const [pinned, setPinned] = useState<number | null>(null);
  const [litStyle, setLitStyle] = useState<RouteStyle | null>(null);
  const highlight = pointed ?? pinned;
  const [target] = useEditTarget();
  const meshShown = input.mesh === true || target === "paths";
  const repaired = useMemo(
    () =>
      Object.entries(patchChoices)
        .filter(([key, value]) => key.startsWith(REPAIR) && value !== null)
        .map(([key]) => key.slice(REPAIR.length)),
    [patchChoices],
  );
  // The triangles are read for the mesh, and for the problems of the
  // choices in the legend of the ways.
  const paths = useAreaPaths(
    on && (meshShown || input.hidden.length > 0),
    input.area,
    input.interior,
    input.hidden,
  );
  // The ways follow what the choices move: the places stand where their
  // move puts them, over the paths the patch leaves there.
  const moved = useMemo(() => {
    const area = input.area;
    if (area === null) {
      return { moves: [], builds: [] };
    }
    const world = area.world.toLowerCase();
    return {
      moves: movesForWays(patchChoices, area, input.interior),
      builds: pathBuildsOf(patchChoices).filter(
        (build) =>
          build.relay != null &&
          (build.location.type === "exterior"
            ? !input.interior &&
              build.location.world.toLowerCase() === world &&
              // Only the regions in what is shown: each is laid again for the ways.
              Math.abs((build.location.x + 0.5) * CELL - area.centre[0]) <= area.radius + CELL &&
              Math.abs((build.location.y + 0.5) * CELL - area.centre[1]) <= area.radius + CELL
            : input.interior && build.location.cell.toLowerCase() === world),
      ),
    };
  }, [patchChoices, input.area, input.interior]);
  const routes = useAreaRoutes(
    on && !meshShown,
    input.area,
    input.interior,
    input.hidden,
    repaired,
    moved,
  );
  const shownRoutes = routes !== undefined && routes !== null && routes !== "far" ? routes : null;
  const shown = paths !== undefined && paths !== null && paths !== "far" ? paths : null;
  const found = useMemo(
    () =>
      shown === null
        ? { problems: [], others: 0 }
        : pathsProblems(shown, input.spots, patchChoices),
    [shown, input.spots, patchChoices],
  );
  const drawn = useMemo(
    () =>
      shown === null
        ? null
        : pathsOverlay(shown, {
            highlight,
            actions: actions ? (input.area?.actions ?? []) : null,
            problems: found.problems,
            asInGame: input.asInGame === true,
          }),
    [shown, highlight, actions, found, input.area, input.asInGame],
  );
  // One value for every view (ADR 0104).
  const [opacity, setOpacity] = useShared(pathsOpacity);
  const overlay = useMemo((): PathsMode["overlay"] => {
    if (!meshShown) {
      if (shownRoutes === null) {
        return null;
      }
      return {
        groups: [],
        marks: routeMarks(shownRoutes, {
          actions: actions ? (input.area?.actions ?? []) : null,
          problems: found.problems,
        }),
        routes: {
          routes: shownRoutes,
          lit: litStyle,
          opacity,
          longerBy: w.longerBy,
        },
      };
    }
    return drawn === null
      ? null
      : {
          groups: drawn.groups.map((group) => ({
            ...group,
            colour: [
              group.colour[0],
              group.colour[1],
              group.colour[2],
              group.colour[3] * opacity,
            ] as [number, number, number, number],
          })),
          marks: drawn.marks,
        };
  }, [meshShown, shownRoutes, actions, input.area, found, litStyle, opacity, w, drawn]);
  const c = viewControlTexts[lang];
  const spec: ViewToolSpec = {
    id: "paths-overlay",
    label: p.toggle,
    icon: <PathsIcon />,
    on,
    order: 60,
    key: "view.paths",
    choose: () => {
      setOn(!on);
      return on ? c.off : c.on;
    },
    strength: {
      name: c.opacity,
      values: PATH_OPACITIES,
      value: opacity,
      set: (next) => {
        setOpacity(next);
        if (!on) {
          setOn(true);
        }
      },
      say: (value) => `${Math.round(value * 100)} %`,
    },
  };

  const tool = (
    <span className="view-tool">
      <IconToggle
        on={on}
        onChange={setOn}
        icon={<PathsIcon />}
        label={`${p.toggle}: ${meshShown ? p.toggleHint : w.toggleHint}`}
      />
    </span>
  );

  const problemsList = (
    <>
      {found.problems.length > 0 && (
        <div className="paths-problems">
          <strong>{p.problemsTitle(found.problems.length)}</strong>
          <ul>
            {found.problems.map((problem) => (
              <li key={problem.key}>
                <span
                  className="paths-problem-mark"
                  data-chosen={problem.repairChosen || undefined}
                />
                <span>
                  {p.problem(problem.names, problem.pieces)}
                  {problem.repairChosen && (
                    <span className="paths-problem-chosen"> · {p.problemRepairChosen}</span>
                  )}
                </span>
                {problem.spot !== null && input.onOpen !== undefined && (
                  <button
                    type="button"
                    className="small"
                    onClick={() => problem.spot !== null && input.onOpen?.(problem.spot)}
                  >
                    {p.open}
                  </button>
                )}
              </li>
            ))}
          </ul>
        </div>
      )}
      {found.others > 0 && <p className="aside">{p.otherObjects(found.others)}</p>}
    </>
  );

  let legend: ReactNode = null;
  if (on && !meshShown) {
    let body: ReactNode;
    if (notRead !== null) {
      body = <p className="aside">{notRead}</p>;
    } else if (routes === "far") {
      body = <p className="aside">{p.tooFar}</p>;
    } else if (routes === undefined) {
      body = <p className="aside">{w.reading}</p>;
    } else if (routes === null) {
      body = <p className="aside">{w.failed}</p>;
    } else if (routes.routes.length === 0) {
      body = <p className="aside">{w.nothing}</p>;
    } else {
      body = (
        <RoutesLegend
          routes={routes}
          w={w}
          lit={litStyle}
          onLight={setLitStyle}
          marks={
            <ul className="paths-legend-marks">
              <MarkRow mark="door" label={p.doors} />
              {actions &&
                (["sit", "lean", "sleep", "work", "other"] as const).map((kind) => (
                  <MarkRow key={kind} mark={kind} label={p.kinds[kind]} />
                ))}
            </ul>
          }
          problems={problemsList}
        />
      );
    }
    legend = (
      <LegendBox
        className="paths-mode-legend paths-legend"
        title={w.title}
        show={p.legendShow}
        hide={p.legendHide}
        glimpse={
          routes !== undefined && routes !== null && routes !== "far"
            ? ROUTE_STYLES.filter((style) => countRoutes(routes).styles[style] > 0).map((style) => (
                <span
                  key={style}
                  className="routes-swatch"
                  data-patrol={style === "patrol" || undefined}
                  style={{ color: ROUTE_COLOURS[style] }}
                  title={w.styles[style]}
                />
              ))
            : undefined
        }
      >
        {body}
      </LegendBox>
    );
  } else if (on) {
    let body: ReactNode;
    if (notRead !== null) {
      body = <p className="aside">{notRead}</p>;
    } else if (paths === "far") {
      body = <p className="aside">{p.tooFar}</p>;
    } else if (paths === undefined) {
      body = <p className="aside">{p.reading}</p>;
    } else if (paths === null) {
      body = <p className="aside">{p.failed}</p>;
    } else if (drawn === null || paths.navmeshes.length === 0) {
      body = <p className="aside">{p.nothing}</p>;
    } else {
      const { counts } = drawn;
      const mods = paths.makers
        .map((maker, index) => ({ maker, index, count: counts.makers.get(index) ?? 0 }))
        .filter(({ maker }) => maker.kind === "mod")
        .sort((a, b) => b.count - a.count);
      body = (
        <>
          <ul className="paths-legend-list">
            <Row style="game" label={p.game} count={counts.styles.game} p={p} />
            <Row style="mod" label={p.mods} count={counts.styles.mod} p={p} />
            {mods.length > 0 && (
              <li className="paths-legend-mods">
                <ul title={p.modsHint} onMouseLeave={() => setPointed(null)}>
                  {mods.map(({ maker, index, count }) => (
                    <li key={maker.plugin}>
                      <button
                        type="button"
                        className="paths-legend-mod"
                        aria-pressed={pinned === index}
                        disabled={count === 0}
                        onMouseEnter={() => setPointed(count === 0 ? null : index)}
                        onFocus={() => setPointed(count === 0 ? null : index)}
                        onBlur={() => setPointed(null)}
                        onClick={() => setPinned(pinned === index ? null : index)}
                      >
                        <span className="paths-legend-mod-name" title={maker.plugin}>
                          {maker.plugin}
                        </span>
                        <span className="paths-legend-count">
                          {count === 0 ? p.replaced : p.pieces(count)}
                        </span>
                      </button>
                    </li>
                  ))}
                </ul>
              </li>
            )}
            <Row style="repaired" label={p.repaired} count={counts.styles.repaired} p={p} />
            <Row style="takenOut" label={p.takenOut} count={counts.styles.takenOut} p={p} />
            <Row
              style="overNothing"
              label={p.overNothing}
              count={counts.styles.overNothing}
              p={p}
            />
          </ul>
          <ul className="paths-legend-marks">
            <MarkRow mark="door" label={p.doors} />
            <MarkRow mark="link" label={p.links} />
            {actions &&
              (["sit", "lean", "sleep", "work", "other"] as const).map((kind) => (
                <MarkRow key={kind} mark={kind} label={p.kinds[kind]} />
              ))}
          </ul>
          {problemsList}
        </>
      );
    }
    const glimpseOf = (style: string, label: string) => (
      <span key={style} className="paths-swatch" data-style={style} title={label} />
    );
    legend = (
      <LegendBox
        className="paths-mode-legend"
        title={p.title}
        show={p.legendShow}
        hide={p.legendHide}
        switcher={input.switcher}
        glimpse={
          drawn === null ? undefined : (
            <>
              {drawn.counts.styles.game > 0 && glimpseOf("game", p.game)}
              {drawn.counts.styles.mod > 0 && glimpseOf("mod", p.mods)}
              {drawn.counts.styles.repaired > 0 && glimpseOf("repaired", p.repaired)}
              {drawn.counts.styles.takenOut > 0 && glimpseOf("takenOut", p.takenOut)}
              {drawn.counts.styles.overNothing > 0 && glimpseOf("overNothing", p.overNothing)}
              {found.problems.length > 0 && (
                <span
                  className="paths-problem-mark"
                  title={p.problemsTitle(found.problems.length)}
                />
              )}
            </>
          )
        }
      >
        {input.extra}
        {body}
      </LegendBox>
    );
  }
  return { on, tool, legend, overlay, spec, paths: shown, show: () => setOn(true) };
}

/** One kind of piece of path in the legend. */
function Row(props: {
  style: StyleName;
  label: string;
  count: number;
  p: (typeof pathsModeTexts)["en"];
}) {
  if (props.count === 0 && props.style !== "game") {
    return null;
  }
  return (
    <li>
      <span className="paths-swatch" data-style={props.style} aria-hidden="true" />
      <span>{props.label}</span>
      <span className="paths-legend-count">{props.p.pieces(props.count)}</span>
    </li>
  );
}

/** One kind of mark in the legend. */
function MarkRow(props: { mark: MarkName; label: string }) {
  return (
    <li>
      <span className="paths-mark" data-mark={props.mark} aria-hidden="true" />
      <span>{props.label}</span>
    </li>
  );
}

/** A footpath: two rows of steps. */
function PathsIcon() {
  return <Icon of={Footprints} className="paths-mode-icon" />;
}

/**
 * The marks of the ways (ADR 0106): doors, places of the map and the
 * markers of patrols, the places where characters do something where
 * `actions` is given, and the problems of the choices.
 */
function routeMarks(
  routes: AreaRoutes,
  options: { actions: ActionPlace[] | null; problems: PathsProblem[] },
): PathMarks[] {
  const marks = new Map<MarkName, number[]>();
  const add = (name: MarkName, at: number[]) => {
    const list = marks.get(name) ?? [];
    list.push(at[0] ?? 0, at[1] ?? 0, at[2] ?? 0);
    marks.set(name, list);
  };
  for (const place of options.actions ?? []) {
    add(MARK_OF_KIND[place.kind], place.position);
  }
  for (const stop of routes.stops) {
    if (stop.kind === "door") {
      add("door", stop.position);
    } else if (stop.kind === "map-marker") {
      add("mapPlace", stop.position);
    } else if (stop.kind === "marker") {
      add("marker", stop.position);
    }
  }
  for (const problem of options.problems) {
    add(problem.repairChosen ? "problemChosen" : "problem", problem.at);
  }
  return [...marks.entries()].map(([name, points]) => ({
    ...MARK_STYLES[name],
    points: new Float32Array(points),
  }));
}

/** The name of a place a way joins, for the legend. */
function stopName(routes: AreaRoutes, index: number, unnamed: string): string {
  return routes.stops[index]?.name ?? unnamed;
}

/** How many ways the legend names that the choices change. */
const NAMED_CHANGES = 5;

/**
 * The legend of the ways: what a way is, how many of each kind, and what
 * the choices do to them. Pointing at a kind lights its ways.
 */
function RoutesLegend(props: {
  routes: AreaRoutes;
  w: RoutesTexts;
  lit: RouteStyle | null;
  onLight: (style: RouteStyle | null) => void;
  marks: ReactNode;
  problems: ReactNode;
}) {
  const { routes, w } = props;
  const { lang } = useSession();
  const editKey = useKeyHint("view.editTarget");
  const counts = countRoutes(routes);
  const changed = changedRoutes(routes);
  const named = changed.slice(0, NAMED_CHANGES);
  return (
    <>
      <p className="aside">{w.explain}</p>
      <ul className="paths-legend-list" onMouseLeave={() => props.onLight(null)}>
        {ROUTE_STYLES.filter((style) => counts.styles[style] > 0).map((style) => (
          <li key={style}>
            <button
              type="button"
              className="paths-legend-mod"
              aria-pressed={props.lit === style}
              onMouseEnter={() => props.onLight(style)}
              onFocus={() => props.onLight(style)}
              onBlur={() => props.onLight(null)}
              onClick={() => props.onLight(props.lit === style ? null : style)}
            >
              <span
                className="routes-swatch"
                data-patrol={style === "patrol" || undefined}
                style={{ color: ROUTE_COLOURS[style] }}
                aria-hidden="true"
              />
              <span className="paths-legend-mod-name">{w.styles[style]}</span>
              <span className="paths-legend-count">{w.count(counts.styles[style])}</span>
            </button>
          </li>
        ))}
      </ul>
      {routes.changed && (
        <ul className="paths-legend-list">
          {counts.broken > 0 && (
            <li>
              <span
                className="routes-swatch"
                data-state="broken"
                style={{ color: STATE_COLOURS.broken }}
                aria-hidden="true"
              />
              <span>{w.broken}</span>
              <span className="paths-legend-count">{w.count(counts.broken)}</span>
            </li>
          )}
          {counts.longer > 0 && (
            <li>
              <span className="routes-swatch" data-state="longer" aria-hidden="true" />
              <span>{w.longer}</span>
              <span className="paths-legend-count">{w.count(counts.longer)}</span>
            </li>
          )}
          {counts.new > 0 && (
            <li>
              <span
                className="routes-swatch"
                data-state="new"
                style={{ color: ROUTE_COLOURS.between }}
                aria-hidden="true"
              />
              <span>{w.added}</span>
              <span className="paths-legend-count">{w.count(counts.new)}</span>
            </li>
          )}
        </ul>
      )}
      {named.length > 0 && (
        <ul className="routes-changes">
          {named.map((route) => (
            <li key={`${route.kind}-${route.from}-${route.to}`} data-state={route.state}>
              {w.changed(
                stopName(routes, route.from, w.unnamed),
                stopName(routes, route.to, w.unnamed),
                route.state === "broken" ? "broken" : route.state === "longer" ? "longer" : "new",
                Math.max(0, (route.afterMetres ?? route.metres) - route.metres),
              )}
            </li>
          ))}
          {changed.length > named.length && (
            <li className="aside">{w.moreChanged(changed.length - named.length)}</li>
          )}
        </ul>
      )}
      {props.marks}
      {props.problems}
      {routes.leftOut > 0 && <p className="aside">{w.leftOut(routes.leftOut)}</p>}
      {(routes.buildsFailed ?? 0) > 0 && (
        <p>
          <IncompleteChip
            text={incompleteTexts[lang].buildsFailed(routes.buildsFailed ?? 0)}
            info={incompleteTexts[lang].buildsFailedInfo}
          />
        </p>
      )}
      <p className="aside">{w.meshHint(editKey)}</p>
    </>
  );
}
