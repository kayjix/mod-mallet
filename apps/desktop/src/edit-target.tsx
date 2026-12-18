// The edit target of the 3D views (ADR 0095): "Objects | Paths" in the
// bar says what clicks pick. On paths, a click picks a triangle of the
// navigation mesh or one of its edges, never an object, the pieces picked
// light up, and the bar and the ring of tools show the tools of paths in
// place of those of objects. The picking is in `path-picking.ts`, the
// tools of paths come from `tool-registry.ts`.

import { X } from "lucide-react";
import { Icon } from "./ui/icon";
import "./edit-target.css";
import {
  type ReactNode,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { useSession } from "./Actions";
import type { Lang } from "./i18n";
import { keysOf } from "./key-bindings";
import { keyLabel, useKeyBindings, useKeyHint } from "./key-settings";
import { useKeyTexts } from "./key-texts";
import {
  countPieces,
  edgeEnds,
  type PathPiece,
  pickPiece,
  pickPieces,
  pieceKey,
  type Ray,
  triangleCorners,
} from "./path-picking";

/** How near an edge a click picks it: a share of the triangle, or one worked out per triangle. */
type EdgeShare = Parameters<typeof pickPiece>[4];

import { registerPathEditTools, usePathEditTools } from "./path-edit-tools";
import type { PathGroup, PathMarks, PathsOverlay } from "./paths-layer";
import type { PickHow } from "./selection";
import { type PathToolContext, type RegisteredTool, useRegisteredTools } from "./tool-registry";
import { IconBadge, IconToggle, SignButton } from "./ui/icon-badge";
import { EdgeIcon, HouseIcon, RoadIcon, TriangleIcon } from "./ui/view-icons";
import { useViewControlTexts } from "./view-control-texts";
import type { EditTarget, ToolControl, ViewPathsSource, ViewToolSpec } from "./view-tool-control";

// The tools of paths (ADR 0098).
registerPathEditTools();

/** The edit target, the same in every view while the window is open; objects at first. */
let targetNow: EditTarget = "objects";
const targetListeners = new Set<() => void>();

/** What clicks in the 3D views pick, and its change. */
export function useEditTarget(): [EditTarget, (target: EditTarget) => void] {
  const target = useSyncExternalStore(
    (listener) => {
      targetListeners.add(listener);
      return () => targetListeners.delete(listener);
    },
    () => targetNow,
  );
  return [
    target,
    (next) => {
      targetNow = next;
      for (const listener of targetListeners) {
        listener();
      }
    },
  ];
}

/** The colours of picked pieces: yellow (Okabe–Ito) like a highlight, the one pointed at white. */
const PICKED: [number, number, number, number] = [0.94, 0.89, 0.26, 0.7];
const POINTED: [number, number, number, number] = [1, 1, 1, 0.28];

/** What to draw over the paths for the pieces picked and the one pointed at. */
export function piecesOverlay(
  paths: ViewPathsSource["paths"],
  picked: readonly PathPiece[],
  pointed: PathPiece | null,
): { groups: PathGroup[]; marks: PathMarks[] } {
  if (paths === null) {
    return { groups: [], marks: [] };
  }
  const triangles: number[] = [];
  const edges: number[] = [];
  for (const piece of picked) {
    if (piece.edge === null) {
      triangles.push(...(triangleCorners(paths, piece.navmesh, piece.triangle) ?? []));
    } else {
      const ends = edgeEnds(paths, piece.navmesh, piece.edge);
      if (ends !== null) {
        // A triangle with no width: drawn as an outline, it is the edge alone.
        edges.push(...ends, ...ends.slice(3));
      }
    }
  }
  const groups: PathGroup[] = [];
  if (pointed !== null) {
    // The whole triangle lights up, also where its edge is pointed at.
    const corners = triangleCorners(paths, pointed.navmesh, pointed.triangle);
    if (corners !== null) {
      groups.push({
        corners: new Float32Array(corners),
        colour: POINTED,
        pattern: "solid",
        edges: true,
      });
    }
  }
  if (triangles.length > 0) {
    groups.push({
      corners: new Float32Array(triangles),
      colour: PICKED,
      pattern: "solid",
      edges: true,
    });
  }
  if (edges.length > 0) {
    groups.push({
      corners: new Float32Array(edges),
      colour: [...PICKED.slice(0, 3), 1] as PathGroup["colour"],
      pattern: "outline",
    });
  }
  const ends: number[] = [];
  for (let at = 0; at + 8 < edges.length; at += 9) {
    ends.push(...edges.slice(at, at + 6));
  }
  const marks: PathMarks[] =
    ends.length === 0
      ? []
      : [
          {
            points: new Float32Array(ends),
            colour: [...PICKED.slice(0, 3), 1] as PathMarks["colour"],
            shape: "circle",
            size: 9,
          },
        ];
  return { groups, marks };
}

/** The paths overlay of a view with the picked pieces on top. */
export function withPieces(
  overlay: PathsOverlay | null,
  pieces: { groups: PathGroup[]; marks: PathMarks[] },
): PathsOverlay | null {
  if (pieces.groups.length === 0 && pieces.marks.length === 0) {
    return overlay;
  }
  return {
    removed: overlay?.removed ?? [],
    added: overlay?.added ?? [],
    groups: [...(overlay?.groups ?? []), ...pieces.groups],
    marks: [...(overlay?.marks ?? []), ...pieces.marks],
    routes: overlay?.routes,
  };
}

/** What {@link usePathEditing} gives a view. */
export interface PathEditing {
  /** What clicks pick in the view now: paths only where the page shows paths. */
  target: EditTarget;
  setTarget: (target: EditTarget) => void;
  /** Whether the view can pick pieces of path at all. */
  available: boolean;
  pieces: PathPiece[];
  /** A click along `ray` (null: none could be made) with `how`; `share` says how near an edge picks it. */
  pick: (ray: Ray | null, how: PickHow, share?: EdgeShare, top?: number | null) => void;
  /** The pointer along `ray`, to light the piece under it. */
  point: (ray: Ray | null, share?: EdgeShare, top?: number | null) => void;
  clear: () => void;
  /** The pieces to draw over the paths. */
  drawn: { groups: PathGroup[]; marks: PathMarks[] };
  /** The tools of paths, for the ring. */
  tools: ViewToolSpec[];
  /** The tools of paths, for the bar. */
  bar: (control: ToolControl) => ReactNode;
  /** The panel of the tools of paths: what an edit does, doors to choose, edits kept (ADR 0098). */
  panel: ReactNode;
  /** Where the camera is to fly, in game units, with a number that changes with every request. */
  flight: { position: [number, number, number]; seq: number } | null;
  /** Tells where the camera looks, in game units, whenever the view is drawn. */
  look: (point: [number, number, number]) => void;
}

/** How long the camera rests before the doors' distances follow it, in milliseconds. */
const LOOK_SETTLES_MS = 300;

/**
 * The edit target of a view and the pieces of path picked in it (ADR
 * 0095): `source` the paths the page shows, `unit` and `raise` how the
 * view draws game units, `place` and `interior` where it looks.
 */
export function usePathEditing({
  source,
  unit,
  raise,
  place,
  interior,
}: {
  source: ViewPathsSource | null;
  unit: number;
  raise: () => number;
  place: string | null;
  interior: boolean;
}): PathEditing {
  const { lang } = useSession();
  const c = useViewControlTexts();
  const [chosen, setTarget] = useEditTarget();
  const available = source !== null;
  const target: EditTarget = available ? chosen : "objects";
  const paths = source?.paths ?? null;
  const [pieces, setPieces] = useState<PathPiece[]>([]);
  const [pointed, setPointed] = useState<PathPiece | null>(null);
  const registered = useRegisteredTools("paths");

  // On paths, the paths are shown, so that there is something to pick.
  useEffect(() => {
    if (target === "paths" && paths === null) {
      source?.show();
    }
  }, [target, paths, source]);
  // Pieces of meshes no longer read are no longer picked.
  useEffect(() => {
    const meshes = new Set((paths?.navmeshes ?? []).map((mesh) => mesh.navmesh));
    setPieces((before) => {
      const kept = before.filter((piece) => meshes.has(piece.navmesh));
      return kept.length === before.length ? before : kept;
    });
  }, [paths]);

  // Where the view looks, once the camera has come to rest: what the doors'
  // distances are measured from when nothing is picked.
  const [looking, setLooking] = useState<[number, number, number] | null>(null);
  const lookTimer = useRef<number | null>(null);
  const targetNow = useRef(target);
  targetNow.current = target;
  const look = useCallback((point: [number, number, number]) => {
    if (targetNow.current !== "paths") {
      return;
    }
    if (lookTimer.current !== null) {
      window.clearTimeout(lookTimer.current);
    }
    lookTimer.current = window.setTimeout(() => {
      lookTimer.current = null;
      // To the metre, so that a camera at rest does not draw the view anew.
      const at = point.map((value) => Math.round(value / 70) * 70) as [number, number, number];
      setLooking((before) => (before?.every((value, index) => value === at[index]) ? before : at));
    }, LOOK_SETTLES_MS);
  }, []);
  useEffect(
    () => () => {
      if (lookTimer.current !== null) {
        window.clearTimeout(lookTimer.current);
      }
    },
    [],
  );

  const edits = usePathEditTools({
    on: target === "paths",
    paths,
    pieces,
    place,
    interior,
    looking,
    clear: () => setPieces([]),
  });
  const editGroups = edits.groups;
  const editMarks = edits.marks;
  const drawn = useMemo(() => {
    if (target !== "paths") {
      return { groups: [], marks: [] };
    }
    const picked = piecesOverlay(paths, pieces, pointed);
    return {
      groups: [...editGroups, ...picked.groups],
      marks: [...editMarks, ...picked.marks],
    };
  }, [target, paths, pieces, pointed, editGroups, editMarks]);

  const context: PathToolContext | null =
    paths === null ? null : { pieces, paths, place, interior, clear: () => setPieces([]) };
  const readiness = (tool: RegisteredTool): true | string => {
    if (context === null) {
      return c.noPaths;
    }
    const ready = tool.ready?.(context, lang) ?? true;
    if (ready !== true) {
      return ready;
    }
    return pieces.length === 0 && tool.free !== true ? c.pickPiecesHint : true;
  };
  const tools: ViewToolSpec[] = registered.map((tool) => {
    const ready = readiness(tool);
    const dials = tool.dials?.(lang) ?? {};
    return {
      id: tool.id,
      label: tool.label(lang),
      icon: tool.icon(),
      target: "paths",
      order: tool.order,
      disabled: ready !== true,
      why: ready === true ? undefined : ready,
      ...dials,
      choose: () => runTool(tool, context, ready, lang),
    };
  });

  return {
    target,
    setTarget,
    available,
    pieces,
    pick: (ray, how, share, top) => {
      const hit =
        ray === null || paths === null
          ? null
          : pickPiece(paths, ray, unit, raise(), share, top ?? null);
      setPieces((before) => pickPieces(before, hit, how));
    },
    point: (ray, share, top) => {
      const hit =
        ray === null || paths === null
          ? null
          : pickPiece(paths, ray, unit, raise(), share, top ?? null);
      setPointed((before) =>
        before === null || hit === null
          ? hit
          : pieceKey(before) === pieceKey(hit) && before.triangle === hit.triangle
            ? before
            : hit,
      );
    },
    clear: () => setPieces([]),
    drawn,
    tools,
    panel: edits.panel,
    flight: edits.flight,
    look,
    bar: (control) => (
      <PathPickTools
        pieces={pieces}
        onClear={() => setPieces([])}
        tools={registered.map((tool) => ({ tool, ready: readiness(tool) }))}
        onRun={(tool, ready) => {
          const said = runTool(tool, context, ready, lang);
          const spec = tools.find((one) => one.id === tool.id);
          if (spec !== undefined && said !== undefined) {
            control.say(spec, said);
          }
        }}
      />
    ),
  };
}

/** Runs a tool of paths where it is ready; the words of what happened or why not. */
function runTool(
  tool: RegisteredTool,
  context: PathToolContext | null,
  ready: true | string,
  _lang: Lang,
): string | undefined {
  if (ready !== true || context === null) {
    return ready === true ? undefined : ready;
  }
  const result = tool.run(context);
  return typeof result === "string" ? result : undefined;
}

/**
 * The switch of the edit target in the bar (ADR 0095): objects or paths,
 * as two signs; paths greyed out where the view shows none.
 */
export function EditTargetSwitch({ editing }: { editing: PathEditing }) {
  const c = useViewControlTexts();
  const k = useKeyTexts();
  const [bindings] = useKeyBindings();
  const first = keysOf(bindings, "view.editTarget")[0];
  const key = first === undefined ? "" : ` (${keyLabel(first, k)})`;
  return (
    <fieldset className="view-tool edit-target" aria-label={c.editTarget}>
      <IconToggle
        icon={<HouseIcon />}
        on={editing.target === "objects"}
        onChange={() => editing.setTarget("objects")}
        label={`${c.editObjects}${key}`}
      />
      <IconToggle
        icon={<RoadIcon />}
        on={editing.target === "paths"}
        onChange={() => editing.setTarget("paths")}
        label={editing.available ? `${c.editPaths}${key}. ${c.editPathsHint}` : c.noPaths}
        disabled={!editing.available}
      />
    </fieldset>
  );
}

/**
 * The bar's tools while picking pieces of path: how many triangles and
 * edges are picked, a way to pick none, and the tools of paths.
 */
function PathPickTools({
  pieces,
  onClear,
  tools,
  onRun,
}: {
  pieces: PathPiece[];
  onClear: () => void;
  tools: { tool: RegisteredTool; ready: true | string }[];
  onRun: (tool: RegisteredTool, ready: true | string) => void;
}) {
  const { lang } = useSession();
  const c = useViewControlTexts();
  const pickNothingKey = useKeyHint("view.pickNothing");
  const { triangles, edges } = countPieces(pieces);
  return (
    <>
      <span
        className="view-tool picked-tool path-picked"
        data-empty={pieces.length === 0 || undefined}
      >
        <IconBadge
          icon={<TriangleIcon />}
          count={triangles}
          label={`${c.triangles(triangles)}. ${c.editPathsHint}`}
        />
        <IconBadge icon={<EdgeIcon />} count={edges} label={c.edges(edges)} />
        <button
          type="button"
          className="small quiet picked-clear"
          title={`${c.clearPieces}${pickNothingKey}`}
          aria-label={`${c.clearPieces}${pickNothingKey}`}
          disabled={pieces.length === 0}
          onClick={onClear}
        >
          <Icon of={X} />
        </button>
      </span>
      {tools.length > 0 && (
        <span className="view-tool path-tools">
          {tools.map(({ tool, ready }) => (
            <SignButton
              key={tool.id}
              icon={tool.icon()}
              label={ready === true ? tool.label(lang) : `${tool.label(lang)}: ${ready}`}
              disabled={ready !== true}
              onClick={() => onRun(tool, ready)}
            />
          ))}
        </span>
      )}
    </>
  );
}
