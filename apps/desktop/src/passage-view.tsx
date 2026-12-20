// A passage (ADR 0072) in Map collisions: picked by its name in the
// worklist, it is framed in the page's one 3D view. The panel above decides
// it the way a spot is decided: the same bar keeps one version for the whole
// passage, or both, and pointing at a choice shows the place as that choice
// would leave it. Each side's column lists its parts, to look at the place
// without one. The side-by-side comparison of three views stays in the
// guided review.

import { Check } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { useSession } from "./Actions";
import { ANCHORS_FAILED, readAnchorsAnswer } from "./anchor-lookup";
import type { Api } from "./api";
import { type AreaLayer, isGamePlugin } from "./area-layer";
import { collisionsBarTexts } from "./collisions-bar-texts";
import { DecisionBar } from "./decision-bar";
import type { NotFineMark } from "./game-check-tests";
import { dayOf, gameCheckTexts } from "./game-check-texts";
import type { AreaObjects } from "./generated/area-objects";
import type { ObjectAnchors } from "./generated/object-anchors";
import type { MapPassage, ObjectRef, RenderedReport } from "./generated/rendered-report";
import { LocateButton, locate } from "./locate";
import { NotFineSign } from "./not-fine-mark";
import { readableName } from "./part-groups";
import type { PassageSide, RestoredObject, StayingPart } from "./passage-choices";
import { type StayWhy, usePassageTexts } from "./passage-texts";
import { usePassageTitle } from "./passages";
import { matchKey } from "./patch";
import { objectHex, pluginName } from "./plugin-names";
import { groupsOf } from "./Review";
import type { Cluster, Decided } from "./review-clusters";
import { useReviewTexts } from "./review-texts";
import { findSegments, type StageSegment } from "./segments";
import { Icon } from "./ui/icon";
import { Notice } from "./ui/notice";
import { OverflowMenu } from "./ui/overflow-menu";
import "./passage-view.css";
import { GameIcon } from "./game-icon";
import type { PassageKeep } from "./restores";
import { UndoButton } from "./ui/kit";
import { Eye } from "./view-tools";

/**
 * What the view shows of a passage: the place now, or, while a choice of the
 * bar is pointed at, as that choice would leave it (ADR 0117): one side's
 * version, both, or the game's.
 */
export type PassageVersion = "now" | PassageSide;

/** How long the models of the place may take to arrive before measuring anyway, in steps of 400 ms. */
const PATIENCE = 75;

/**
 * The sections of `cluster` in what the view's `layer` shows of `area`
 * (see `segments.ts`), once its models are in; null until then.
 */
export function usePassageSegments(
  cluster: Cluster | null,
  layer: AreaLayer | null,
  area: AreaObjects | null,
): StageSegment[] | null {
  const [found, setFound] = useState<{ key: string; segments: StageSegment[] } | null>(null);
  const now = useRef(cluster);
  now.current = cluster;
  const key = cluster?.key ?? null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: the passage is compared by its key.
  useEffect(() => {
    const measured = now.current;
    if (measured === null || layer === null || area === null) {
      return;
    }
    let tries = 0;
    let timer: number | null = null;
    const tick = () => {
      const progress = layer.progress;
      if ((progress.total > 0 && progress.done >= progress.total) || tries >= PATIENCE) {
        setFound({
          key: measured.key,
          segments: findSegments(
            layer,
            area,
            groupsOf(measured),
            measured.centre,
            measured.radius + 2048,
            measured.passage?.keys ?? null,
          ),
        });
        return;
      }
      tries += 1;
      timer = window.setTimeout(tick, 400);
    };
    tick();
    return () => {
      if (timer !== null) {
        window.clearTimeout(timer);
      }
    };
  }, [key, layer, area]);
  return found !== null && found.key === key ? found.segments : null;
}

/**
 * What the game ties in among `objects` in the world or cell `place` (ADR
 * 0046), by {@link matchKey}: the parts that are not free stay when a whole
 * passage is decided. Null where the ties cannot be read: that is not "tied
 * to nothing", and a caller must not hide parts on its word.
 */
export async function tiedIn(api: Api, place: string, objects: ObjectRef[]): Promise<TiedIn> {
  const asked = objects.filter((object) => !isGamePlugin(object.plugin));
  if (asked.length === 0) {
    return { tied: new Map(), plugins: [] };
  }
  const read = await api
    .objectAnchorsAnswer(place, asked)
    .then(readAnchorsAnswer)
    .catch(() => ANCHORS_FAILED);
  return {
    tied:
      read.anchors === null
        ? null
        : new Map(read.anchors.map((one) => [matchKey(one.object), one] as const)),
    plugins: read.plugins,
  };
}

/** What {@link tiedIn} came to: the ties by object, or null and the plugins that could not be read. */
export interface TiedIn {
  tied: Map<string, ObjectAnchors> | null;
  plugins: string[];
}

/** What the last decision of a whole passage did, said right under its head. */
export interface PassageOutcome {
  /** The passage, by key. */
  key: string;
  /** The side kept, null for both, or the game's version. */
  side: PassageSide;
  /** How many parts of the other side it hid. */
  hidden: number;
  /** The parts of the other side that stay, as the game ties them in. */
  stays: StayingPart[];
  /** The kept side's parts hidden by hand that it showed again. */
  byHand: ObjectRef[];
  /** The objects of the game it brought back (ADR 0117). */
  restored: RestoredObject[];
}

/** The parts of one side of a passage that share a name, and so share a row. */
interface PartGroup {
  name: string;
  objects: ObjectRef[];
}

/** One side's parts grouped by name, the most numerous first. */
function groupParts(parts: MapPassage["parts"][number]): PartGroup[] {
  const groups = new Map<string, PartGroup>();
  for (const part of parts) {
    const group = groups.get(part.name) ?? { name: part.name, objects: [] };
    group.objects.push(part.object);
    groups.set(part.name, group);
  }
  return [...groups.values()].sort(
    (a, b) => b.objects.length - a.objects.length || a.name.localeCompare(b.name),
  );
}

/** What the eye of a row of parts does: look at the place without them, or show them again. */
export interface PartLooks {
  /** The parts the view leaves out for a look, by {@link matchKey}. */
  looked: ReadonlySet<string>;
  /** Whether the patch hides this part now. */
  isHidden: (object: ObjectRef) => boolean;
  /** Leaves parts out of the view for a look, or puts them back; decides nothing. */
  onLook: (objects: ObjectRef[], away: boolean) => void;
  /** Shows parts the patch hides again: an exception to the decision, made one by one. */
  onShow: (objects: ObjectRef[]) => void;
}

/**
 * The eye and the locate mark of a row of parts: the eye leaves them out of
 * the view for a look (nothing is decided), or, where the patch hides them,
 * shows them again.
 */
function PartRow({
  label,
  title,
  objects,
  looks,
  strong = false,
}: {
  label: string;
  title: string;
  objects: ObjectRef[];
  looks: PartLooks;
  strong?: boolean;
}) {
  const p = usePassageTexts();
  const visible = objects.filter((object) => !looks.isHidden(object));
  const hiddenAll = visible.length === 0;
  const awayAll = !hiddenAll && visible.every((object) => looks.looked.has(matchKey(object)));
  const left = hiddenAll || awayAll;
  const say = hiddenAll
    ? p.partShow(label)
    : awayAll
      ? p.partLookBack(label)
      : p.partLookWithout(label);
  return (
    <div className="spot-side-objects passage-part" data-left={left || undefined}>
      <button
        type="button"
        className="work-eye"
        aria-pressed={left}
        title={say}
        aria-label={say}
        onClick={() => (hiddenAll ? looks.onShow(objects) : looks.onLook(visible, !awayAll))}
      >
        <Eye open={!left} />
      </button>
      <span className="spot-side-names" data-strong={strong || undefined} title={title}>
        {label}
      </span>
      <LocateButton objects={objects} />
    </div>
  );
}

/**
 * One side of a passage as a column, as a spot's: the mod's name, the eye
 * for all its parts here, and its parts by name with an eye each.
 */
function PassageSideColumn({
  side,
  passage,
  looks,
}: {
  side: 0 | 1;
  passage: MapPassage;
  looks: PartLooks;
}) {
  const p = usePassageTexts();
  const parts = passage.parts[side];
  const objects = parts.map((part) => part.object);
  const groups = groupParts(parts);
  return (
    <div className="spot-side passage-side" data-side={side === 0 ? "a" : "b"}>
      <div className="spot-side-head">
        <strong title={passage.plugins[side]}>{pluginName(passage.plugins[side])}</strong>
      </div>
      <PartRow
        label={p.partsOf(parts.length)}
        title={`${p.partsOf(parts.length)}\n${passage.plugins[side]}`}
        objects={objects}
        looks={looks}
        strong
      />
      <div className="passage-parts">
        {groups.map((group) => (
          <PartRow
            key={group.name}
            label={group.objects.length > 1 ? `${group.name} ×${group.objects.length}` : group.name}
            title={group.name}
            objects={group.objects}
            looks={looks}
          />
        ))}
      </div>
    </div>
  );
}

/**
 * The head of a passage in the spot panel: what it is, where, how far it
 * is decided, and the buttons that decide it as a whole; its sections
 * below, folded.
 */
export function PassageHead({
  cluster,
  worlds,
  decided,
  segments,
  outcome,
  pending,
  stays,
  checking = false,
  previewed,
  gameKept,
  onHideAnyway,
  onKeep,
  onLook,
  looks,
  onUndo,
  onHideAgain,
  onUndecide,
  undoExact,
  checkedDay,
  notFine,
  up,
}: {
  cluster: Cluster;
  worlds: RenderedReport["map"]["worlds"];
  decided: Decided;
  segments: StageSegment[] | null;
  /** What the last decision of this passage did, if one was made here. */
  outcome: PassageOutcome | null;
  /** Whether a decision waits for what the game ties in. */
  pending: boolean;
  /** What of the side given up stays, as the passage is decided now. */
  stays: StayingPart[];
  /** Whether what stays is still being worked out: then nothing is said to stay or to go. */
  checking?: boolean;
  /** While a choice of the bar is pointed at: what keeping it would leave of the other side, and bring back. */
  previewed: { side: PassageKeep; stays: StayingPart[]; restored: RestoredObject[] } | null;
  /** Whether the passage is kept as the game has it (ADR 0117). */
  gameKept: boolean;
  /** Hides parts that stayed, as the user asks. */
  onHideAnyway: (objects: ObjectRef[]) => void;
  /** Keeps one side's version (0 or 1), both (null), or the game's. */
  onKeep: (side: PassageSide) => void;
  /** Tells which choice of the bar is pointed at, to show the place as it would leave it; "now" once none is. */
  onLook: (version: PassageVersion) => void;
  /** What the eyes of the parts in the side columns do. */
  looks: PartLooks;
  /** Takes the last decision back. */
  onUndo: () => void;
  /** Hides again the parts hidden by hand that the decision showed. */
  onHideAgain: () => void;
  /** Takes the whole passage's decision back: its spots and parts are open again. */
  onUndecide: () => void;
  /** Whether the undo brings back exactly the earlier choices; else the button reopens the passage. */
  undoExact: boolean;
  /** The day a visit in the game found the passage fine, if one did. */
  checkedDay: number | null;
  /** What a visit in the game found not fine at the passage, if it did. */
  notFine: NotFineMark | null;
  /** The one line that escalates from the passage: its pair, or a troublemaker. */
  up?: ReactNode;
}) {
  const [sectionsOpen, setSectionsOpen] = useState(false);
  const p = usePassageTexts();
  const r = useReviewTexts();
  const { lang } = useSession();
  const g = gameCheckTexts[lang];
  const collisionsBars = collisionsBarTexts[lang];
  const title = usePassageTitle();
  const passage = cluster.passage?.passage;
  if (passage === undefined) {
    return null;
  }
  const names = [pluginName(passage.plugins[0]), pluginName(passage.plugins[1])] as const;
  const kept: PassageSide | undefined = gameKept
    ? "game"
    : decided.type === "kept"
      ? null
      : decided.type === "hidden"
        ? decided.plugin.toLowerCase() === passage.plugins[1].toLowerCase()
          ? 0
          : 1
        : undefined;
  const other = (side: PassageKeep) =>
    side === "game" ? p.both(names[0], names[1]) : names[side === 0 ? 1 : 0];
  const facts = [
    p.sides(names[0], passage.parts[0].length, names[1], passage.parts[1].length),
    p.spots(cluster.spots.length),
    ...(passage.duplicates > 0 ? [p.twins(passage.duplicates)] : []),
  ];
  const state = gameKept
    ? p.stateGame
    : decided.type === "open"
      ? r.stateOpen
      : decided.type === "kept"
        ? r.stateKept
        : decided.type === "hidden"
          ? r.stateHidden(pluginName(decided.plugin))
          : decided.open === 0
            ? p.withExceptions
            : r.stateMixed(decided.open);
  return (
    <div className="passage-head">
      <div className="spot-panel passage-panel" data-kind={cluster.kind}>
        <div className="spot-strip">
          <OverflowMenu
            align="start"
            items={[
              {
                label: segments === null ? p.measuring : p.sections(segments.length),
                icon: sectionsOpen ? <Icon of={Check} /> : undefined,
                onClick: () => setSectionsOpen(!sectionsOpen),
              },
            ]}
          />
        </div>
        <PassageSideColumn side={0} passage={passage} looks={looks} />
        <div className="spot-mid">
          <div className="spot-title">
            <strong
              className="spot-title-text"
              title={`${title(passage, worlds)} · ${facts.join(" · ")}`}
            >
              {title(passage, worlds)}
            </strong>
            {notFine !== null && <NotFineSign mark={notFine} />}
            {checkedDay !== null && (
              <span className="work-checked" title={g.checkedBadge(dayOf(checkedDay, lang))}>
                <Icon of={Check} />
              </span>
            )}
            <span
              className={`work-status ${decided.type === "open" ? "open" : decided.type === "kept" ? "kept" : "hidden"}`}
            >
              {state}
            </span>
          </div>
          <DecisionBar
            className="spot-decision"
            label={p.keepGame}
            choices={[
              {
                id: "keep-0",
                label: collisionsBars.keep(names[0]),
                hint: p.keepVersion(names[0]),
                pressed: kept === 0,
                disabled: pending,
                onPick: () => onKeep(0),
                onHover: (hovering) => onLook(hovering ? 0 : "now"),
              },
              {
                id: "both",
                label: collisionsBars.both,
                hint: collisionsBars.bothTip,
                pressed: kept === null,
                disabled: pending,
                onPick: () => onKeep(null),
                onHover: (hovering) => onLook(hovering ? null : "now"),
              },
              {
                id: "game",
                label: p.keepGame,
                hint: `${p.keepGame}: ${p.keepGameHint}`,
                icon: <GameIcon />,
                pressed: kept === "game",
                disabled: pending,
                onPick: () => onKeep("game"),
                onHover: (hovering) => onLook(hovering ? "game" : "now"),
              },
              {
                id: "keep-1",
                label: collisionsBars.keep(names[1]),
                hint: p.keepVersion(names[1]),
                pressed: kept === 1,
                disabled: pending,
                onPick: () => onKeep(1),
                onHover: (hovering) => onLook(hovering ? 1 : "now"),
              },
            ]}
            undecide={
              decided.type === "open" && !gameKept
                ? null
                : {
                    label: undoExact
                      ? p.undoOf(
                          kept === 0 || kept === 1
                            ? collisionsBars.keep(names[kept])
                            : kept === null
                              ? collisionsBars.both
                              : kept === "game"
                                ? p.keepGame
                                : state,
                        )
                      : p.reopen,
                    onClick: onUndecide,
                  }
            }
          />
          {up !== null && up !== undefined && <div className="spot-up">{up}</div>}
        </div>
        <PassageSideColumn side={1} passage={passage} looks={looks} />
        <div className="passage-notes">
          {(pending || checking) && (
            <Notice tone="neutral" role="status" row>
              <p>{p.deciding}</p>
            </Notice>
          )}
          {!pending && !checking && stays.length > 0 && kept !== undefined && kept !== null && (
            <Notice
              tone="warning"
              row
              actions={
                <>
                  <HighlightAll objects={stays.map((part) => part.object)} />
                  {stays.some((part) => part.fate === "careful" || part.fate === "walked") && (
                    <button
                      type="button"
                      className="small"
                      title={p.hideAnywayHint}
                      onClick={() =>
                        onHideAnyway(
                          stays
                            .filter((part) => part.fate === "careful" || part.fate === "walked")
                            .map((part) => part.object),
                        )
                      }
                    >
                      {p.hideAnyway}
                    </button>
                  )}
                </>
              }
            >
              <p>{p.stays(stays.length, other(kept))}</p>
              <Folded count={stays.length}>
                <StayList stays={stays} passage={passage} segments={segments} />
              </Folded>
            </Notice>
          )}
          {!pending && outcome !== null && (
            <Notice
              tone="ok"
              role="status"
              row
              actions={
                <>
                  {outcome.restored.length > 0 && (
                    <HighlightAll objects={outcome.restored.map(({ object }) => object)} />
                  )}
                  {outcome.side !== null && outcome.byHand.length > 0 && (
                    <button type="button" className="small" onClick={onHideAgain}>
                      {p.hideAgain}
                    </button>
                  )}
                  <UndoButton onClick={onUndo} />
                </>
              }
            >
              <p>
                {outcome.side === null
                  ? p.keptBoth
                  : outcome.side === "game"
                    ? p.keptGame(outcome.hidden)
                    : p.keptDone(
                        names[outcome.side],
                        outcome.hidden,
                        names[outcome.side === 0 ? 1 : 0],
                      )}
                {outcome.restored.length > 0 && ` ${p.broughtBack(outcome.restored.length)}`}
                {outcome.side !== null &&
                  outcome.side !== "game" &&
                  outcome.byHand.length > 0 &&
                  ` ${p.byHand(outcome.byHand.length, names[outcome.side])}`}
              </p>
              {outcome.restored.length > 0 && (
                <Folded count={outcome.restored.length}>
                  <RestoredList restored={outcome.restored} />
                </Folded>
              )}
            </Notice>
          )}
        </div>
        {!pending && !checking && previewed !== null && (
          <div className="passage-preview" role="status">
            {previewed.restored.length > 0 && <p>{bringsBackLine(p, previewed.restored)}</p>}
            {previewed.stays.length > 0 && (
              <>
                <p>{p.wouldStay(previewed.stays.length, other(previewed.side))}</p>
                <StayList
                  stays={previewed.stays}
                  passage={passage}
                  segments={segments}
                  limit={PREVIEW_ENTRIES}
                />
              </>
            )}
          </div>
        )}
        {sectionsOpen && segments !== null && (
          <div className="spot-popover">
            <ul className="passage-sections">
              {segments.map((segment, index) => (
                <li key={segment.groups.join("|") || index}>
                  <span>
                    {p.section(
                      index + 1,
                      names[0],
                      segment.parts[0].length,
                      names[1],
                      segment.parts[1].length,
                    )}
                  </span>
                  <LocateButton
                    objects={[...segment.parts[0], ...segment.parts[1]].map((part) => part.id)}
                  />
                </li>
              ))}
            </ul>
          </div>
        )}
      </div>
    </div>
  );
}

/**
 * Locates every one of `objects` in the view at once: the gist of a list
 * (how many, where) before any of its entries is looked at.
 */
function HighlightAll({ objects }: { objects: readonly ObjectRef[] }) {
  const p = usePassageTexts();
  return (
    <button
      type="button"
      className="small quiet"
      disabled={objects.length === 0}
      onClick={() => locate(objects)}
    >
      {p.highlightAll}
    </button>
  );
}

/** A list of entries folded away: it shows how many, and never opens by itself. */
function Folded({ count, children }: { count: number; children: ReactNode }) {
  const p = usePassageTexts();
  return (
    <details className="passage-folded">
      <summary>{p.details(count)}</summary>
      {children}
    </details>
  );
}

/** The objects of the game a decision brought back, by name, each with a mark that shows it in the view. */
function RestoredList({ restored }: { restored: RestoredObject[] }) {
  return (
    <ul className="passage-stays">
      {restored.map(({ object, restore, game }) => (
        <li key={matchKey(object)}>
          <span>{readableName(restore.name || game.name)}</span>
          <LocateButton objects={[object]} />
        </li>
      ))}
    </ul>
  );
}

/**
 * The line that names the objects of the game a version brings back,
 * grouped by name (the first few), and whose change of them goes.
 */
function bringsBackLine(p: ReturnType<typeof usePassageTexts>, restored: RestoredObject[]): string {
  const counts = new Map<string, number>();
  for (const { restore, game } of restored) {
    const name = restore.name || game.name;
    counts.set(name, (counts.get(name) ?? 0) + 1);
  }
  const names = [...counts]
    .slice(0, PREVIEW_NAMES)
    .map(([name, count]) => (count > 1 ? `${name} ×${count}` : name))
    .concat(counts.size > PREVIEW_NAMES ? [`+ ${counts.size - PREVIEW_NAMES}`] : [])
    .join(", ");
  const by = [...new Set(restored.map(({ restore }) => pluginName(restore.by)))].join(", ");
  return p.bringsBack(restored.length, names, by);
}

/** Why a part of the side given up stays, as its line says it. */
export function stayWhyOf(part: StayingPart): StayWhy {
  switch (part.fate) {
    case "game":
      return "game";
    case "walked":
      return "walked";
    case "locked":
      return part.reasons.includes("teleport-door")
        ? "door"
        : part.reasons.includes("quest-alias")
          ? "quest"
          : "needed";
    default:
      break;
  }
  const [first] = part.reasons;
  switch (first) {
    case "large-reference":
    case "visible-when-distant":
      return "afar";
    case "teleport-door":
      return "door";
    case "quest-alias":
      return "quest";
    case "linked-ref":
    case "activate-parent":
    case "enable-parent":
    case "location-role":
      return "linked";
    case "script":
      return "script";
    case "package":
      return "routine";
    case "persistent":
      return "loaded";
    default:
      return "tied";
  }
}

/** How many entries of the stays the pointed-at preview lists before it counts the rest. */
const PREVIEW_ENTRIES = 6;

/** How many names of objects brought back the pointed-at preview says before it counts the rest. */
const PREVIEW_NAMES = 3;

/**
 * The parts of a passage that stay although their side was given up,
 * grouped by name and reason, each group with a locate mark: pick one in
 * the view to see why, to move it, or to hide it anyway.
 */
function StayList({
  stays,
  passage,
  segments,
  limit = Number.POSITIVE_INFINITY,
}: {
  stays: StayingPart[];
  passage: MapPassage;
  segments: StageSegment[] | null;
  /** Entries shown; the rest is counted in a closing line, never dropped unseen. */
  limit?: number;
}) {
  const p = usePassageTexts();
  const names = new Map<string, string>();
  for (const segment of segments ?? []) {
    for (const part of [...segment.parts[0], ...segment.parts[1]]) {
      names.set(matchKey(part.id), part.name ?? part.model.split(/[/]/).pop() ?? "");
    }
  }
  for (const part of passage.parts.flat()) {
    names.set(matchKey(part.object), part.name);
  }
  const groups = new Map<string, { name: string; why: StayWhy; objects: ObjectRef[] }>();
  for (const part of stays) {
    const name =
      names.get(matchKey(part.object)) || `${part.object.plugin} ${objectHex(part.object)}`;
    const why = stayWhyOf(part);
    const key = `${name}|${why}`;
    const group = groups.get(key) ?? { name, why, objects: [] };
    group.objects.push(part.object);
    groups.set(key, group);
  }
  return (
    <ul className="passage-stays">
      {[...groups.entries()].slice(0, limit).map(([key, group]) => (
        <li key={key}>
          <span>
            {group.name}
            {group.objects.length > 1 && ` ×${group.objects.length}`}
            <span className="aside"> · {p.stayWhy[group.why]}</span>
          </span>
          <LocateButton objects={group.objects} />
        </li>
      ))}
      {groups.size > limit && (
        <li>
          <span className="aside">{p.moreStays(groups.size - limit)}</span>
        </li>
      )}
    </ul>
  );
}
