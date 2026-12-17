// A passage (ADR 0072) in Map collisions: picked by its name in the
// worklist, it is framed in the page's one 3D view. A switch in the view
// shows the place now or with one mod's version only, and the panel above
// keeps one version for the whole passage, or both. The side-by-side
// comparison of three views stays in the guided review.

import { Check } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { useSession } from "./Actions";
import type { Api } from "./api";
import { type AreaLayer, isGamePlugin } from "./area-layer";
import { collisionsBarTexts } from "./collisions-bar-texts";
import { DecisionBar } from "./decision-bar";
import type { NotFineMark } from "./game-check-tests";
import { dayOf, gameCheckTexts } from "./game-check-texts";
import type { AreaObjects } from "./generated/area-objects";
import type { ObjectAnchors } from "./generated/object-anchors";
import type { MapPassage, ObjectRef, RenderedReport } from "./generated/rendered-report";
import { LocateButton } from "./locate";
import { NotFineSign } from "./not-fine-mark";
import type { PassageSide, RestoredObject, StayingPart } from "./passage-choices";
import { type StayWhy, usePassageTexts } from "./passage-texts";
import { usePassageTitle } from "./passages";
import { matchKey } from "./patch";
import { groupsOf } from "./Review";
import type { Cluster, Decided } from "./review-clusters";
import { useReviewTexts } from "./review-texts";
import { findSegments, type StageSegment } from "./segments";
import { Icon } from "./ui/icon";
import { Notice } from "./ui/notice";
import { OverflowMenu } from "./ui/overflow-menu";
import "./passage-view.css";
import { GameIcon } from "./game-icon";
import { type PassageKeep, passageRestores } from "./restores";
import { ToggleChip, UndoButton } from "./ui/kit";

/** What the view shows of a passage: the place now, one side's version only, or the game's (ADR 0117). */
export type PassageVersion = "now" | PassageKeep;

/** A plugin's name without its extension. */
const short = (plugin: string) => plugin.replace(/\.(esp|esm|esl)$/i, "");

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
 * passage is decided. Empty where the ties cannot be read.
 */
export async function tiedIn(
  api: Api,
  place: string,
  objects: ObjectRef[],
): Promise<Map<string, ObjectAnchors>> {
  const asked = objects.filter((object) => !isGamePlugin(object.plugin));
  if (asked.length === 0) {
    return new Map();
  }
  const found = await api.objectAnchors(place, asked).catch(() => null);
  return new Map((found ?? []).map((one) => [matchKey(one.object), one] as const));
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

/** The switch in the 3D view's bar: the place now, or with one side's version only. */
export function VersionSwitch({
  plugins,
  version,
  onVersion,
}: {
  plugins: [string, string];
  version: PassageVersion;
  onVersion: (version: PassageVersion) => void;
}) {
  const p = usePassageTexts();
  const options: { value: PassageVersion; label: string }[] = [
    { value: "now", label: p.versionNow },
    { value: 0, label: p.version(short(plugins[0])) },
    { value: 1, label: p.version(short(plugins[1])) },
    { value: "game", label: p.versionGame },
  ];
  return (
    <fieldset
      className="segmented view-tool passage-versions"
      data-size="small"
      title={p.versionHint}
      aria-label={p.versionHint}
    >
      {options.map((option) => (
        <button
          type="button"
          key={String(option.value)}
          aria-pressed={version === option.value}
          onClick={() => onVersion(option.value)}
        >
          {option.label}
        </button>
      ))}
    </fieldset>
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
  previewed,
  gameKept,
  bringBack,
  onBringBack,
  onHideAnyway,
  onKeep,
  onUndo,
  onHideAgain,
  onUndecide,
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
  /** While a version is previewed: what keeping it would leave of the other side, and bring back. */
  previewed: { side: PassageKeep; stays: StayingPart[]; restored: RestoredObject[] } | null;
  /** Whether the passage is kept as the game has it (ADR 0117). */
  gameKept: boolean;
  /** Whether keeping one version brings back what it stands on. */
  bringBack: boolean;
  onBringBack: (on: boolean) => void;
  /** Hides parts that stayed, as the user asks. */
  onHideAnyway: (objects: ObjectRef[]) => void;
  /** Keeps one side's version (0 or 1), both (null), or the game's. */
  onKeep: (side: PassageSide) => void;
  /** Takes the last decision back. */
  onUndo: () => void;
  /** Hides again the parts hidden by hand that the decision showed. */
  onHideAgain: () => void;
  /** Takes the whole passage's decision back: its spots and parts are open again. */
  onUndecide: () => void;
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
  const { t: r2, lang } = useSession();
  const g = gameCheckTexts[lang];
  const collisionsBars = collisionsBarTexts[lang];
  const title = usePassageTitle();
  const passage = cluster.passage?.passage;
  if (passage === undefined) {
    return null;
  }
  const names = [short(passage.plugins[0]), short(passage.plugins[1])] as const;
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
  // Whether a version would bring anything back: else the tick says nothing.
  const canBringBack = passageRestores(passage, 0).length + passageRestores(passage, 1).length > 0;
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
          ? r.stateHidden(short(decided.plugin))
          : decided.open === 0
            ? p.withExceptions
            : r.stateMixed(decided.open);
  const sideNames = (side: 0 | 1) => (
    <div className="spot-side" data-side={side === 0 ? "a" : "b"}>
      <div className="spot-side-head">
        <strong title={passage.plugins[side]}>{names[side]}</strong>
      </div>
      <span className="aside">{p.partsOf(passage.parts[side].length)}</span>
    </div>
  );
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
        {sideNames(0)}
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
              },
              {
                id: "both",
                label: collisionsBars.both,
                hint: collisionsBars.bothTip,
                pressed: kept === null,
                disabled: pending,
                onPick: () => onKeep(null),
              },
              {
                id: "game",
                label: p.keepGame,
                hint: `${p.keepGame}: ${p.keepGameHint}`,
                icon: <GameIcon />,
                pressed: kept === "game",
                disabled: pending,
                onPick: () => onKeep("game"),
              },
              {
                id: "keep-1",
                label: collisionsBars.keep(names[1]),
                hint: p.keepVersion(names[1]),
                pressed: kept === 1,
                disabled: pending,
                onPick: () => onKeep(1),
              },
            ]}
            undecide={
              decided.type === "open" && !gameKept
                ? null
                : { label: r2.workReset, onClick: onUndecide, inside: true }
            }
          />
          {canBringBack && (
            <span className="passage-bring-back">
              <ToggleChip
                on={bringBack}
                onChange={onBringBack}
                label={p.bringBack}
                hint={p.bringBackHint}
              />
            </span>
          )}
          {up !== null && up !== undefined && <div className="spot-up">{up}</div>}
        </div>
        {sideNames(1)}
        <div className="passage-notes">
          {pending && (
            <Notice tone="neutral" role="status" row>
              <p>{p.deciding}</p>
            </Notice>
          )}
          {!pending && previewed !== null && previewed.restored.length > 0 && (
            <Notice tone="neutral" role="status" row>
              <p>{bringsBackLine(p, previewed.restored)}</p>
            </Notice>
          )}
          {!pending && previewed !== null && previewed.stays.length > 0 && (
            <Notice tone="neutral" role="status" row>
              <p>{p.wouldStay(previewed.stays.length, other(previewed.side))}</p>
              <StayList stays={previewed.stays} passage={passage} segments={segments} />
            </Notice>
          )}
          {!pending &&
            previewed === null &&
            stays.length > 0 &&
            kept !== undefined &&
            kept !== null && (
              <Notice
                tone="warning"
                row
                actions={
                  stays.some((part) => part.fate === "careful" || part.fate === "walked") && (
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
                  )
                }
              >
                <p>{p.stays(stays.length, other(kept))}</p>
                <StayList stays={stays} passage={passage} segments={segments} />
              </Notice>
            )}
          {!pending && outcome !== null && (
            <Notice
              tone="ok"
              role="status"
              row
              actions={
                <>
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
            </Notice>
          )}
        </div>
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
 * The line that names the objects of the game a version brings back,
 * grouped by name, and whose change of them goes.
 */
function bringsBackLine(p: ReturnType<typeof usePassageTexts>, restored: RestoredObject[]): string {
  const counts = new Map<string, number>();
  for (const { restore, game } of restored) {
    const name = restore.name || game.name;
    counts.set(name, (counts.get(name) ?? 0) + 1);
  }
  const names = [...counts]
    .map(([name, count]) => (count > 1 ? `${name} ×${count}` : name))
    .join(", ");
  const by = [...new Set(restored.map(({ restore }) => short(restore.by)))].join(", ");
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

/**
 * The parts of a passage that stay although their side was given up,
 * grouped by name and reason, each group with a locate mark: pick one in
 * the view to see why, to move it, or to hide it anyway.
 */
function StayList({
  stays,
  passage,
  segments,
}: {
  stays: StayingPart[];
  passage: MapPassage;
  segments: StageSegment[] | null;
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
      names.get(matchKey(part.object)) ||
      `${part.object.plugin} ${part.object.localId.toString(16).padStart(6, "0").toUpperCase()}`;
    const why = stayWhyOf(part);
    const key = `${name}|${why}`;
    const group = groups.get(key) ?? { name, why, objects: [] };
    group.objects.push(part.object);
    groups.set(key, group);
  }
  return (
    <ul className="passage-stays">
      {[...groups.entries()].map(([key, group]) => (
        <li key={key}>
          <span>
            {group.name}
            {group.objects.length > 1 && ` ×${group.objects.length}`}
            <span className="aside"> · {p.stayWhy[group.why]}</span>
          </span>
          <LocateButton objects={group.objects} />
        </li>
      ))}
    </ul>
  );
}
