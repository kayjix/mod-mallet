// The tools of paths in the 3D views (ADR 0095, 0098): connect, block, fill
// and attach a door, registered in the views' registry of tools. A tool
// turns the pieces picked into an edit (`path-tool-picks.ts`), the engine
// checks it (`path-edits.ts`), and a panel in the view shows what it does:
// the triangles it lays and takes out drawn over the paths, the doors it
// concerns before and after, and the places characters lose or reach
// again, as badges. "Keep" makes it a decision of the patch being edited;
// the edits kept in the place shown are listed with Undo.
//
// The doors no path leads to are listed too, nearest first: a click rings
// one in the view, flies the camera to it, makes it glow, and offers the
// next step, attaching it or leaving it as it is.

import { Check, X } from "lucide-react";
import { Icon } from "./ui/icon";
import "./path-edit-tools.css";
import { type ReactNode, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { useDecisions, useSession } from "./Actions";
import type { PathEditCheck } from "./generated/path-edit-check";
import type { ObjectRef } from "./generated/rendered-report";
import type { Lang } from "./i18n";
import { locate } from "./locate";
import type { PatchChoices } from "./patch";
import { type PathEditTexts, pathEditTexts } from "./path-edit-texts";
import {
  checkPathEdit,
  newPathEdit,
  type PathEdit,
  type PathEditApi,
  type PathEditLocation,
  type PathTool,
} from "./path-edits";
import type { PathPiece } from "./path-picking";
import {
  doorKey,
  doorsEdited,
  doorsToOffer,
  doorWords,
  inPlace,
  locationOf,
  metresBetween,
  middleOf,
  type OfferedDoor,
  type PathToolKind,
  type Point,
  sameDoor,
  toolOf,
} from "./path-tool-picks";
import { pathToolTexts } from "./path-tool-texts";
import { PATH_TOOL_ICONS, PATH_TOOL_IDS, type PathToolId } from "./path-tools";
import type { PathGroup, PathMarks } from "./paths-layer";
import { type PathToolContext, registerViewTool } from "./tool-registry";
import { BadgeRow, IconBadge } from "./ui/icon-badge";
import { DoorIcon, RoadIcon, TriangleIcon } from "./ui/view-icons";

/** The texts of the edits of the paths in the window's language. */
function usePathEditTexts(): PathEditTexts {
  return pathEditTexts[useSession().lang];
}

/** An edit the engine checks or has checked, before the user keeps it. */
export interface PendingEdit {
  edit: PathEdit;
  status: "checking" | "done" | "failed";
  check: PathEditCheck | null;
  /** Picks no piece, once the edit is kept. */
  clear: () => void;
}

/** What the tools of paths share between the views while the window is open. */
export interface PathEditState {
  pending: PendingEdit | null;
  /** The door chosen to attach or lead a strip to. */
  door: OfferedDoor | null;
  /** Doors offered from elsewhere, as the page of paths does for a broken place (ADR 0097). */
  focus: { location: PathEditLocation; doors: OfferedDoor[] } | null;
  /** The checks of the edits made in this window, by id, to draw those kept. */
  seen: Record<string, PathEditCheck>;
  /** The doors without a path read for each place, by the scan and {@link locationKey}. */
  doors: Record<string, OfferedDoor[] | "reading">;
  /** Where the view is to fly, and a number that changes with every request. */
  flight: { position: Point; seq: number } | null;
  /** The doors the user left as they are while the window is open, by {@link doorKey}. */
  left: string[];
}

let state: PathEditState = {
  pending: null,
  door: null,
  focus: null,
  seen: {},
  doors: {},
  flight: null,
  left: [],
};
const listeners = new Set<() => void>();

/** Changes the shared state of the tools of paths. */
export function setPathEditState(change: (before: PathEditState) => PathEditState) {
  state = change(state);
  for (const listener of listeners) {
    listener();
  }
}

/** The shared state of the tools of paths, followed as it changes. */
export function usePathEditState(): PathEditState {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => state,
  );
}

/**
 * Offers `doors` at `location` to the tools of paths and chooses the first:
 * the page of paths does so for a broken place it has no safe repair for.
 */
export function offerDoors(location: PathEditLocation, doors: OfferedDoor[]) {
  setPathEditState((before) => ({
    ...before,
    focus: { location, doors },
    door: doors[0] ?? null,
    pending: null,
  }));
}

/**
 * Chooses `door` and shows it in the open view: ringed, the camera flown
 * to it and the door glowing for a moment. Chosen again, it is chosen no more.
 */
export function showDoor(door: OfferedDoor) {
  const again = sameDoor(state.door, door);
  setPathEditState((before) => ({
    ...before,
    door: again ? null : door,
    flight: again ? before.flight : { position: door.position, seq: (before.flight?.seq ?? 0) + 1 },
  }));
  if (!again) {
    locate([door.door], door.position);
  }
}

/** Leaves `door` as it is: no longer listed while the window is open. */
export function leaveDoor(door: OfferedDoor) {
  setPathEditState((before) => ({
    ...before,
    door: sameDoor(before.door, door) ? null : before.door,
    left: [...before.left, doorKey(door.door)],
  }));
}

/** Lists the doors left as they are again. */
export function showLeftDoors() {
  setPathEditState((before) => ({ ...before, left: [] }));
}

/** A place as a key. */
export function locationKey(location: PathEditLocation): string {
  return location.type === "interior"
    ? `i|${location.cell.toLowerCase()}`
    : `e|${location.world.toLowerCase()}|${location.x}|${location.y}`;
}

/** What the registered tools need of the window, from the views mounted. */
const bridge: { current: { api: PathEditApi; choices: PatchChoices } | null } = { current: null };

const KINDS: Record<PathToolId, PathToolKind> = {
  "paths.connect": "connect",
  "paths.block": "block",
  "paths.fill": "fill",
  "paths.door": "door",
};

/** Where an edit of `context` is made: the place shown, outside the cell of what is picked. */
function editLocation(context: PathToolContext): PathEditLocation | null {
  if (context.place === null) {
    return null;
  }
  const at: Point | null =
    middleOf(context.paths, context.pieces) ?? (state.door === null ? null : state.door.position);
  return locationOf(context.place, context.interior, at);
}

/** Registers the four tools of paths in the views' registry, in place of anything there. */
export function registerPathEditTools() {
  PATH_TOOL_IDS.forEach((id, index) => {
    const kind = KINDS[id];
    registerViewTool({
      id,
      target: "paths",
      order: 10 + index * 10,
      free: kind === "door",
      label: (lang) => `${pathToolTexts[lang].names[id]}. ${hintOf(kind, lang)}`,
      icon: () => {
        const Icon = PATH_TOOL_ICONS[id];
        return <Icon />;
      },
      ready: (context, lang) => {
        const tool = toolOf(kind, context.paths, context.pieces, state.door?.door ?? null);
        return typeof tool === "string" ? pathEditTexts[lang].notReady[tool] : true;
      },
      run: (context) => {
        const tool = toolOf(kind, context.paths, context.pieces, state.door?.door ?? null);
        const location = editLocation(context);
        if (typeof tool !== "string" && location !== null) {
          startEdit(tool, location, context.clear);
        }
        return undefined;
      },
    });
  });
}

/** Makes an edit of `tool` at `location` and has the engine check it; `clear` picks no piece once it is kept. */
function startEdit(tool: PathTool, location: PathEditLocation, clear: () => void) {
  const window = bridge.current;
  if (window === null) {
    return;
  }
  const edit = newPathEdit(tool, location, window.choices);
  const pending: PendingEdit = { edit, status: "checking", check: null, clear };
  setPathEditState((before) => ({ ...before, pending }));
  const settle = (check: PathEditCheck | null) =>
    setPathEditState((before) =>
      before.pending?.edit.id !== edit.id
        ? before
        : {
            ...before,
            pending: { ...pending, status: check === null ? "failed" : "done", check },
          },
    );
  checkPathEdit(window.api, edit, window.choices).then(settle, () => settle(null));
}

function hintOf(kind: PathToolKind, lang: Lang): string {
  const hints = pathEditTexts[lang].hints;
  return kind === "door" ? hints["attach-door"] : hints[kind];
}

/** Colours (Okabe–Ito): laid bluish green, taken out vermilion, doors blue, kept a paler green. */
const LAID: PathGroup["colour"] = [0, 0.62, 0.45, 0.75];
const TAKEN_OUT: PathGroup["colour"] = [0.84, 0.37, 0, 0.9];
const DOOR: PathGroup["colour"] = [0, 0.45, 0.7, 0.85];
const KEPT: PathGroup["colour"] = [0, 0.62, 0.45, 0.45];

function group(
  triangles: readonly (readonly (readonly number[])[])[],
  colour: PathGroup["colour"],
  pattern: PathGroup["pattern"],
): PathGroup[] {
  if (triangles.length === 0) {
    return [];
  }
  return [{ corners: new Float32Array(triangles.flat(2)), colour, pattern, edges: true }];
}

/** What to draw over the paths: the edit checked, and those kept in the place shown. */
export function editsOverlay(
  pending: PendingEdit | null,
  kept: readonly PathEditCheck[],
): PathGroup[] {
  const check = pending?.status === "done" ? pending.check : null;
  const shown = check !== null && check.refused == null ? check : null;
  return [
    ...group(
      kept.flatMap((one) => one.added),
      KEPT,
      "solid",
    ),
    ...group(
      kept.flatMap((one) => one.removed),
      TAKEN_OUT,
      "hatch",
    ),
    ...group(shown?.added ?? [], LAID, "solid"),
    ...group(shown?.removed ?? [], TAKEN_OUT, "outline"),
    ...group(shown?.doorTriangles ?? [], DOOR, "solid"),
  ];
}

/** The rings of the doors without a path: each door, and the one chosen larger. */
const DOOR_RING: PathMarks["colour"] = [0, 0.45, 0.7, 1];

/** What to mark over the paths: a ring on each door listed, a larger one on the door chosen. */
export function doorMarks(
  offered: readonly OfferedDoor[],
  chosen: OfferedDoor | null,
): PathMarks[] {
  const others = offered.filter((door) => !sameDoor(door, chosen));
  const marks: PathMarks[] = [];
  if (others.length > 0) {
    marks.push({
      points: new Float32Array(others.flatMap((door) => door.position)),
      colour: [DOOR_RING[0], DOOR_RING[1], DOOR_RING[2], 0.6],
      shape: "ring",
      size: 16,
    });
  }
  if (chosen !== null) {
    marks.push({
      points: new Float32Array(chosen.position),
      colour: DOOR_RING,
      shape: "ring",
      size: 32,
    });
  }
  return marks;
}

/** What {@link usePathEditTools} gives a view. */
export interface PathEditView {
  /** Drawn over the paths. */
  groups: PathGroup[];
  /** Marked over the paths: the doors listed. */
  marks: PathMarks[];
  /** Where the view is to fly, with a number that changes with every request. */
  flight: { position: Point; seq: number } | null;
  /** The panel, while there is anything to show. */
  panel: ReactNode;
}

/**
 * The tools of paths in one view: keeps the registered tools in touch with
 * the window, reads the doors of the place, and gives what to draw and the
 * panel. `on` while the view picks pieces of path; `looking` where the
 * view looks, in game units; `clear` picks no piece.
 */
export function usePathEditTools({
  on,
  paths,
  pieces,
  place,
  interior,
  looking = null,
  clear = noop,
}: {
  on: boolean;
  paths: PathToolContext["paths"] | null;
  pieces: PathPiece[];
  place: string | null;
  interior: boolean;
  looking?: Point | null;
  clear?: () => void;
}): PathEditView {
  const { api, scannedAt } = useSession();
  const { decisions } = useDecisions();
  bridge.current = { api, choices: decisions.choices };
  const shared = usePathEditState();

  // The doors without a path near what is picked, or where the page of paths points.
  const middle = paths === null ? null : middleOf(paths, pieces);
  const focus =
    shared.focus !== null && inPlace(shared.focus.location, place, interior) ? shared.focus : null;
  const location =
    place === null
      ? null
      : (locationOf(place, interior, middle) ??
        focus?.location ??
        locationOf(place, interior, shared.door?.position ?? null));
  // Read again after every scan: an installed patch or another mod changes
  // which doors have a path.
  const key = location === null ? null : `${scannedAt ?? 0}|${locationKey(location)}`;
  useEffect(() => {
    if (!on || location === null || key === null || state.doors[key] !== undefined) {
      return;
    }
    setPathEditState((before) => ({ ...before, doors: { ...before.doors, [key]: "reading" } }));
    const read = (doors: OfferedDoor[]) =>
      setPathEditState((before) => ({ ...before, doors: { ...before.doors, [key]: doors } }));
    api.pathDoors(location).then(
      (found) =>
        read(
          (found?.doors ?? [])
            .filter((door) => !door.connected)
            .map((door) => ({
              door: door.door,
              name: door.name ?? null,
              spoken: door.spoken,
              position: door.position,
            })),
        ),
      // Not kept: the next time the place is looked at, it is read again.
      () =>
        setPathEditState((before) => {
          const doors = { ...before.doors };
          delete doors[key];
          return { ...before, doors };
        }),
    );
  }, [api, on, key, location]);

  const kept = useMemo(
    () => decisions.pathEdits().filter((edit) => inPlace(edit.location, place, interior)),
    [decisions, place, interior],
  );
  // While a door is chosen, the list keeps the order and the distances it
  // had, though the camera flies to the door.
  const lookedFrom = useRef<Point | null>(looking);
  if (shared.door === null) {
    lookedFrom.current = looking;
  }
  const near = middle ?? focus?.doors[0]?.position ?? null;
  const reference: DoorReference | null =
    middle !== null
      ? { point: middle, from: "pick" }
      : focus === null && lookedFrom.current !== null
        ? { point: lookedFrom.current, from: "view" }
        : null;
  const loaded = key === null ? undefined : shared.doors[key];
  const hidden = useMemo(
    () => new Set([...shared.left, ...doorsEdited(kept.map((edit) => edit.tool))]),
    [shared.left, kept],
  );
  const offer = doorsToOffer(
    [...(focus?.doors ?? []), ...(Array.isArray(loaded) ? loaded : [])],
    near,
    reference?.point ?? null,
    hidden,
  );
  const offered = offer.shown;
  const chosen = offered.some((door) => sameDoor(door, shared.door)) ? shared.door : null;

  const pending =
    shared.pending !== null && inPlace(shared.pending.edit.location, place, interior)
      ? shared.pending
      : null;
  const seen = shared.seen;
  const groups = useMemo(() => {
    if (!on) {
      return [];
    }
    const keptChecks = kept.flatMap((edit) => {
      const check = seen[edit.id];
      return check === undefined ? [] : [check];
    });
    return editsOverlay(pending, keptChecks);
  }, [on, pending, kept, seen]);
  // The doors by their keys, so that a list made anew with the same doors marks nothing new.
  const offeredKeys = offered.map((door) => doorKey(door.door)).join(",");
  const offeredNow = useRef(offered);
  offeredNow.current = offered;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `offeredKeys` stands for the doors.
  const marks = useMemo(
    () => (on ? doorMarks(offeredNow.current, chosen) : []),
    [on, offeredKeys, chosen],
  );
  const attach = (door: OfferedDoor) => {
    if (place === null) {
      return;
    }
    const tool = toolOf("door", paths ?? { navmeshes: [] }, pieces, door.door);
    const at = locationOf(place, interior, middle ?? door.position);
    if (typeof tool !== "string" && at !== null) {
      startEdit(tool, at, clear);
    }
  };
  const visible =
    on && (pending !== null || offered.length > 0 || kept.length > 0 || shared.left.length > 0);
  return {
    groups,
    marks,
    flight: shared.flight,
    panel: visible ? (
      <PathEditPanel
        pending={pending}
        offered={offered}
        total={offer.total}
        chosen={chosen}
        reference={reference}
        left={shared.left.length}
        kept={kept}
        onAttach={attach}
      />
    ) : null,
  };
}

function noop() {}

/** What the distances of the doors are measured from. */
export interface DoorReference {
  point: Point;
  from: "pick" | "view";
}

/** The panel of the tools of paths in a view. */
function PathEditPanel({
  pending,
  offered,
  total,
  chosen,
  reference,
  left,
  kept,
  onAttach,
}: {
  pending: PendingEdit | null;
  offered: OfferedDoor[];
  total: number;
  chosen: OfferedDoor | null;
  reference: DoorReference | null;
  left: number;
  kept: PathEdit[];
  onAttach: (door: OfferedDoor) => void;
}) {
  const p = usePathEditTexts();
  const { decisions, setChoices } = useDecisions();
  const keep = (check: PathEditCheck) => {
    setChoices(decisions.editPaths(check.edit));
    const attached = doorsEdited([check.edit.tool]);
    setPathEditState((before) => ({
      ...before,
      pending: null,
      seen: { ...before.seen, [check.edit.id]: check },
      // A door now attached is no longer one to choose.
      door: before.door !== null && attached.has(doorKey(before.door.door)) ? null : before.door,
    }));
    pending?.clear();
  };
  const discard = () => setPathEditState((before) => ({ ...before, pending: null }));
  return (
    <section className="relief-object path-edit-panel" aria-label={p.panel}>
      <div className="relief-object-head">
        <strong className="move-panel-title" title={p.panelHint}>
          <RoadIcon />
          {p.panel}
        </strong>
      </div>
      {pending !== null && <PendingResult pending={pending} onKeep={keep} onDiscard={discard} />}
      {(offered.length > 0 || left > 0) && (
        <DoorList
          offered={offered}
          total={total}
          chosen={chosen}
          reference={reference}
          left={left}
          busy={pending?.status === "checking"}
          onAttach={onAttach}
        />
      )}
      {kept.length > 0 && (
        <div className="path-edit-kept">
          <span className="aside">{p.kept}</span>
          <ul>
            {kept.map((edit) => {
              const id = `paths.${edit.tool.type === "attach-door" ? "door" : edit.tool.type}`;
              const Icon = PATH_TOOL_ICONS[id as PathToolId];
              return (
                <li key={edit.id}>
                  <Icon />
                  <span>{p.tools[edit.tool.type]}</span>
                  <button
                    type="button"
                    className="small quiet"
                    aria-label={`${p.undo}: ${p.tools[edit.tool.type]}`}
                    onClick={() => setChoices(decisions.undoPathEdit(edit.id))}
                  >
                    {p.undo}
                  </button>
                </li>
              );
            })}
          </ul>
        </div>
      )}
    </section>
  );
}

/**
 * The doors no path leads to: what they are, each with its name and how
 * far it is, and under the door chosen what to do about it.
 */
export function DoorList({
  offered,
  total,
  chosen,
  reference,
  left,
  busy,
  onAttach,
}: {
  offered: OfferedDoor[];
  total: number;
  chosen: OfferedDoor | null;
  reference: DoorReference | null;
  left: number;
  busy: boolean;
  onAttach: (door: OfferedDoor) => void;
}) {
  const p = usePathEditTexts();
  const measured =
    reference === null ? undefined : reference.from === "pick" ? p.awayFromPick : p.awayFromView;
  return (
    <section className="path-edit-doors" aria-label={p.doors}>
      <strong className="path-edit-doors-head">{p.doors}</strong>
      {offered.length > 0 && <p className="aside path-edit-doors-intro">{p.doorsIntro}</p>}
      <ul className="path-edit-door-list">
        {offered.map((door) => {
          const on = sameDoor(door, chosen);
          const words = doorWords(door);
          const aside = [
            words.internal,
            reference === null ? null : p.away(metresBetween(door.position, reference.point)),
          ].filter((part): part is string => part !== null);
          return (
            <li key={doorKey(door.door)} data-chosen={on || undefined}>
              <button
                type="button"
                className="path-edit-door"
                aria-pressed={on}
                title={measured}
                onClick={() => showDoor(door)}
              >
                <DoorIcon />
                <span className="path-edit-door-words">
                  <span className="path-edit-door-name">{words.spoken ?? p.door}</span>
                  {aside.length > 0 && (
                    <span className="path-edit-door-aside">{aside.join(" · ")}</span>
                  )}
                </span>
              </button>
              {on && (
                <div className="path-edit-door-next" role="status">
                  <p>{p.doorShown}</p>
                  <p className="aside">{p.doorWhat}</p>
                  <div className="path-edit-actions">
                    <button
                      type="button"
                      className="small primary"
                      title={p.attachThisHint}
                      disabled={busy}
                      onClick={() => onAttach(door)}
                    >
                      {p.attachThis}
                    </button>
                    <button
                      type="button"
                      className="small"
                      title={p.leaveItHint}
                      onClick={() => leaveDoor(door)}
                    >
                      {p.leaveIt}
                    </button>
                  </div>
                </div>
              )}
            </li>
          );
        })}
      </ul>
      {total > offered.length && <p className="aside">{p.doorsNearest(offered.length, total)}</p>}
      {left > 0 && (
        <p className="aside path-edit-doors-left">
          {p.doorsLeft(left)}{" "}
          <button type="button" className="link-button" onClick={showLeftDoors}>
            {p.showAgain}
          </button>
        </p>
      )}
    </section>
  );
}

/** What the engine says about the edit checked, and Keep or Discard. */
function PendingResult({
  pending,
  onKeep,
  onDiscard,
}: {
  pending: PendingEdit;
  onKeep: (check: PathEditCheck) => void;
  onDiscard: () => void;
}) {
  const p = usePathEditTexts();
  const [opened, setOpened] = useState<"lost" | "gained" | null>(null);
  const check = pending.check;
  if (pending.status === "checking") {
    return (
      <p className="aside" role="status">
        {p.checking}
      </p>
    );
  }
  if (check === null) {
    return (
      <div className="path-edit-result">
        <p role="status">{p.failed}</p>
        <div className="path-edit-actions">
          <button type="button" className="small" onClick={onDiscard}>
            {p.discard}
          </button>
        </div>
      </div>
    );
  }
  const name = (door: { name?: string | null }) => door.name ?? p.aDoor;
  const destination = (change: PathEditCheck["lost"][number]) =>
    change.destination.name ?? change.destination.kind;
  const refused = check.refused ?? null;
  return (
    <div className="path-edit-result">
      <strong>{p.tools[check.edit.tool.type]}</strong>
      {refused !== null ? (
        <p role="status" className="path-edit-refused">
          {p.refused(refused)}
        </p>
      ) : (
        <>
          <BadgeRow>
            {check.added.length > 0 && (
              <IconBadge
                icon={<TriangleIcon />}
                count={check.added.length}
                label={p.laid(check.added.length)}
                tone="ok"
              />
            )}
            {check.removed.length > 0 && (
              <IconBadge
                icon={<BlockedIcon />}
                count={check.removed.length}
                label={p.removed(check.removed.length)}
              />
            )}
            {check.doors.map((door) => (
              <IconBadge
                key={`${door.door.plugin}|${door.door.localId}`}
                icon={<DoorIcon />}
                count={door.after ? <Icon of={Check} /> : <Icon of={X} />}
                tone={door.after ? "ok" : "warning"}
                label={
                  door.after
                    ? p.doorNowUsed(name(door))
                    : door.before
                      ? p.doorNoLongerUsed(name(door))
                      : p.doorStill(name(door))
                }
              />
            ))}
            {check.lost.length > 0 && (
              <IconBadge
                icon={<RoadIcon />}
                count={`−${check.lost.length}`}
                tone="warning"
                label={p.lost(check.lost.length)}
                open={opened === "lost"}
                onClick={() => setOpened(opened === "lost" ? null : "lost")}
              />
            )}
            {check.gained.length > 0 && (
              <IconBadge
                icon={<RoadIcon />}
                count={`+${check.gained.length}`}
                tone="ok"
                label={p.gained(check.gained.length)}
                open={opened === "gained"}
                onClick={() => setOpened(opened === "gained" ? null : "gained")}
              />
            )}
          </BadgeRow>
          {opened === "lost" && (
            <ul className="path-edit-reach">
              {check.lost.map((change, index) => (
                <li key={`lost-${index.toString()}`}>
                  {p.lostLine(destination(change), change.outcome)}
                </li>
              ))}
            </ul>
          )}
          {opened === "gained" && (
            <ul className="path-edit-reach">
              {check.gained.map((change, index) => (
                <li key={`gained-${index.toString()}`}>
                  {p.gainedLine(destination(change), change.outcome)}
                </li>
              ))}
            </ul>
          )}
        </>
      )}
      {check.earlierRefused.length > 0 && (
        <p className="aside">{p.earlierRefused(check.earlierRefused.length)}</p>
      )}
      <div className="path-edit-actions">
        {refused === null && (
          <button type="button" className="small primary" onClick={() => onKeep(check)}>
            {p.keep}
          </button>
        )}
        <button type="button" className="small" onClick={onDiscard}>
          {p.discard}
        </button>
      </div>
    </div>
  );
}

/** A triangle crossed out: taken out of the paths. */
function BlockedIcon() {
  const Icon = PATH_TOOL_ICONS["paths.block"];
  return <Icon />;
}

/** The door of a place as the page of paths names it, for {@link offerDoors}. */
export function offeredDoor(door: {
  object: ObjectRef;
  name?: string | null;
  position: [number, number, number];
}): OfferedDoor {
  return { door: door.object, name: door.name ?? null, position: door.position };
}
