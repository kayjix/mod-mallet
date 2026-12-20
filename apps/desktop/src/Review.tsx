// The guided review (ADR 0050): the setup step by step, the collisions
// structure by structure. It owns nothing: it shows the homes' own rows
// and writes the same choices the homes write.

import { ArrowLeftRight, ArrowUpRight } from "lucide-react";
import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useDecisions, useSession } from "./Actions";
import { ActionFailure } from "./action-failure";
import { readAnchorsAnswer } from "./anchor-lookup";
import { AreaLayer, LOOK, objectKey } from "./area-layer";
import { isCollision, stepOf } from "./arrange";
import { AutomaticRun } from "./automatic-run";
import { activePatch } from "./book";
import {
  CompareStage3D,
  type StageGroup,
  type StagePlace,
  type StageSegment,
} from "./CompareStage3D";
import { useCollisionStepTexts } from "./collision-step-texts";
import { collisionsBarTexts } from "./collisions-bar-texts";
import { DecisionBar, type DecisionChoice } from "./decision-bar";
import {
  decidedOfParts,
  leftoversOf,
  mergeDoors,
  type SidePlan,
  withLeftOnPurpose,
} from "./decisions";
import { DoorPanel } from "./doors";
import { GameIcon } from "./game-icon";
import { isTheGamesOwn } from "./game-plugins";
import type { AreaObject } from "./generated/area-objects";
import type { ObjectAnchors } from "./generated/object-anchors";
import type {
  DoorMerge,
  MapSpot,
  ObjectRef,
  RenderedFinding,
  RenderedReport,
} from "./generated/rendered-report";
import { reportSpots } from "./health";
import { InfoTip } from "./info-tip";
import { LookupUnknown } from "./lookup-unknown";
import { CELL, KINDS_WORST_FIRST, worldOrCell } from "./map-places";
import { fileDuels } from "./Overview";
import { AnchorReasons } from "./object-actions";
import { PairQuestions } from "./pair-questions";
import { counted, rememberObjects } from "./pair-report";
import { partKind } from "./part-groups";
import { type ListedPart, PartList, type PartNote } from "./part-list";
import { type PartFate, fateOf as partFate } from "./passage-choices";
import { usePassageTexts } from "./passage-texts";
import { PassageSummary } from "./passages";
import { chooseObject, forgetObjects, matchKey, type PatchChoices } from "./patch";
import type { PathsOverlay } from "./paths-layer";
import { PinButton } from "./pins";
import { pluginName } from "./plugin-names";
import { PreferenceMark } from "./preferences-ui";
import { ReachNote, useReach } from "./reach";
import { RepairPaths } from "./repair-paths";
import {
  type Cluster,
  collisionClusters,
  type Decided,
  decidedOf,
  openIn,
} from "./review-clusters";
import { assetTally, isStepDone, seenOnShow } from "./review-progress";
import { ReportStep } from "./review-report";
import { ModeChoice, PatchChoice, type ReviewMode, takeReviewIntent } from "./review-start";
import { AssetsStep, InstallStep, MapStep } from "./review-steps";
import { type ReviewStep, useReviewTexts } from "./review-texts";
import { findSegments } from "./segments";
import { useStepModesTexts } from "./step-modes-texts";
import { type Suggestion, suggestionOf, suggestionOfPassage } from "./suggest";
import { placeSuggestion, type TakeResult, withBatch } from "./take-suggestions";
import {
  measuredPlaces,
  suggestedPlaces,
  TakenNote,
  takeEverySuggestion,
} from "./take-suggestions-run";
import { Disclosure, DisclosureMark } from "./ui/disclosure";
import { Icon } from "./ui/icon";
import { type MenuItem, OverflowMenu } from "./ui/overflow-menu";
import { useGuarded } from "./use-guarded";
import { useWizardTexts } from "./use-home-texts";
import { Eye } from "./view-tools";
import { PathIcon, useWalkedState, useWalkTexts, type WalkQuery } from "./walkways";
import { BatchProgress, WizardBar } from "./wizard";
import "./review.css";
import { Chip, Notice, UndoButton } from "./ui/kit";

/** The places measured, per scan, while the window is open. */

/** The steps, in their order. */
export const REVIEW_STEPS: ReviewStep[] = ["install", "assets", "map", "collisions", "report"];

/** Where the review leads for more than it shows. */
export type ReviewTarget = "overview" | "mods" | "assets" | "map";

/** Kinds about plugins and their order: a group of their own in the installation step (ADR 0083). */
const ORDER_KINDS = new Set([
  "plugins.loot-note",
  "plugins.loot-warning",
  "plugins.incompatible",
  "plugins.generated-outdated",
  "plugins.needs-cleaning",
  "plugins.identical-records",
  "plugins.contained",
  "setup.load-order-unknown",
  "navmeshes.changes-undone",
  "navmeshes.door-cut-off",
]);

/** Kinds about whose files the game shows: the assets' step, through their duels. */
const ASSET_KINDS = new Set(["meshes.retexture-bypassed", "npcs.face-mismatch"]);

/** What the review remembers per game: the step the user is on, and the steps looked at. */
interface Stored {
  step: ReviewStep;
  /** How the user chose to go through it (ADR 0116); guided until chosen. */
  mode?: ReviewMode;
  seen: ReviewStep[];
  /** The place the collisions step shows, so that coming back finds it again. */
  place?: string | null;
  /**
   * Parts of a mod given up that the user said to leave as they are
   * where they still collide (ADR 0080), as the review kept them before
   * they moved into the settings with the other decisions. They move once,
   * the next time the review is open, and are gone from here afterwards.
   */
  accepted?: string[];
}

const storageKey = (game: string) => `mallet.review.${game}`;

/** What the review remembers of a game, if anything. */
export function storedReview(game: string): Stored | null {
  try {
    const text = localStorage.getItem(storageKey(game));
    if (text === null) {
      return null;
    }
    const value = JSON.parse(text) as Partial<Stored>;
    // The load order was a step of its own until it joined the installation (ADR 0083).
    const was = (value.step as string | undefined) === "order" ? "install" : value.step;
    const step = REVIEW_STEPS.find((candidate) => candidate === was);
    const seen = (value.seen ?? []).filter((candidate) => REVIEW_STEPS.includes(candidate));
    const place = typeof value.place === "string" ? value.place : null;
    const mode = value.mode === "automatic" ? "automatic" : "guided";
    const accepted = Array.isArray(value.accepted)
      ? value.accepted.filter((key): key is string => typeof key === "string")
      : [];
    if (step === undefined) {
      return null;
    }
    return accepted.length === 0
      ? { step, seen, place, mode }
      : { step, seen, place, mode, accepted };
  } catch {
    return null;
  }
}

function remember(game: string, stored: Stored) {
  try {
    localStorage.setItem(storageKey(game), JSON.stringify(stored));
  } catch {
    // Only a convenience: the decisions themselves are kept elsewhere.
  }
}

/** The open findings of a step, set aside ones and notes left out. */
function findingsOf(
  report: RenderedReport,
  ignored: Set<string>,
  group: "mods" | "plugins",
): RenderedFinding[] {
  return report.findings.filter((rendered) => {
    if (isCollision(rendered) || ASSET_KINDS.has(rendered.finding.kind)) {
      return false;
    }
    const what = stepOf(rendered, ignored);
    if (what === null || what === "notes" || what === "ignored") {
      return false;
    }
    return ORDER_KINDS.has(rendered.finding.kind) === (group === "plugins");
  });
}

/**
 * The games whose Step by step was started in this window: the start
 * (which patch, which mode) is asked once per window, not on every return
 * to the page (ADR 0116).
 */
const startedIn = new Set<string>();

/** Where the start of Step by step is: the patch, the mode, or past both. */
type Start = "patch" | "mode" | null;

interface ReviewProps {
  report: RenderedReport;
  /** The game in use, to remember the review by. */
  game: string;
  onOpen: (view: ReviewTarget) => void;
}

/**
 * The setup step by step (ADR 0050): what is installed, the load order,
 * the assets, the world map and the collisions, the last decided here
 * place by place, and a report at the end. Where the user was is
 * remembered per game.
 */
export function Review({ report, game, onOpen }: ReviewProps) {
  const { ignored, decisions, patchChoices, decided, book, setBook } = useSession();
  const { leaveOnPurpose } = useDecisions();
  const r = useReviewTexts();
  const [stored, setStored] = useState<Stored>(
    () => storedReview(game) ?? { step: "install", seen: [] },
  );
  useEffect(() => remember(game, stored), [game, stored]);
  // The place the collisions step shows, kept here so that the report can
  // lead there, and remembered so that coming back from another page finds it.
  const clusterAt = stored.place ?? null;
  const setClusterAt = (place: string) => setStored((before) => ({ ...before, place }));
  // Parts left on purpose are kept with the other decisions (ADR 0080);
  // those the review kept in the window's storage before move there once.
  const legacyAccepted = stored.accepted;
  useEffect(() => {
    if (book === null || legacyAccepted === undefined) {
      return;
    }
    setBook(withLeftOnPurpose(book, legacyAccepted));
    setStored(({ accepted: _moved, ...rest }) => rest);
  }, [book, setBook, legacyAccepted]);
  // Where the collisions step puts its buttons for every place: in the bar of the steps.
  const [bar, setBar] = useState<HTMLElement | null>(null);
  // The segments of the places measured so far, by place, for the suggestions
  // by size: kept per scan while the window is open, so that leaving the page
  // does not forget them.
  const [survey, setSurvey] = useState(() => measuredPlaces.of(report));
  useEffect(() => setSurvey(measuredPlaces.of(report)), [report]);
  const s = useStepModesTexts();
  // "Fix my Skyrim" on the overview asks for the start again, with Automatic offered first.
  const [wanted] = useState(() => takeReviewIntent());
  const [start, setStart] = useState<Start>(() =>
    wanted === null && startedIn.has(game) ? null : "patch",
  );
  // True only between the click on the automatic start and the run beginning.
  const [autoStart, setAutoStart] = useState(false);
  const mode: ReviewMode = stored.mode ?? "guided";
  const chooseMode = (chosen: ReviewMode) => {
    startedIn.add(game);
    setStored((before) => ({ ...before, mode: chosen }));
    setAutoStart(chosen === "automatic");
    setStart(null);
  };
  const working = book === null ? undefined : activePatch(book);
  const index = REVIEW_STEPS.indexOf(stored.step);
  const previous = REVIEW_STEPS[index - 1];
  const following = REVIEW_STEPS[index + 1];

  const mods = useMemo(() => findingsOf(report, ignored, "mods"), [report, ignored]);
  const plugins = useMemo(() => findingsOf(report, ignored, "plugins"), [report, ignored]);
  const allDuels = useMemo(() => fileDuels(report), [report]);
  const assets = assetTally(allDuels, decisions);
  const clusters = useMemo(
    () => collisionClusters(reportSpots(report, ignored, patchChoices), report.map.passages ?? []),
    [report, ignored, patchChoices],
  );
  const openClusters = clusters.filter((cluster) => openIn(cluster) > 0).length;
  const open: Record<ReviewStep, number | null> = {
    install: mods.length + plugins.length,
    assets: assets.open,
    map: null,
    collisions: openClusters,
    report: null,
  };
  const go = (step: ReviewStep) => setStored((before) => ({ ...before, step }));
  // The report has no next step: it counts as seen once it is shown.
  // biome-ignore lint/correctness/useExhaustiveDependencies: asked again whenever another step is shown.
  useEffect(() => {
    setStored((before) => {
      const seen = seenOnShow(before.seen, before.step);
      return seen === before.seen ? before : { ...before, seen: [...seen] };
    });
  }, [stored.step]);
  const next = () => {
    const seen = stored.seen.includes(stored.step) ? stored.seen : [...stored.seen, stored.step];
    setStored({ ...stored, step: following ?? stored.step, seen });
  };

  if (start === "patch") {
    return (
      <section className="review">
        <article className="panel review-body">
          <PatchChoice report={report} onChosen={() => setStart("mode")} />
        </article>
      </section>
    );
  }
  if (start === "mode") {
    return (
      <section className="review">
        <article className="panel review-body">
          <ModeChoice onMode={chooseMode} onBack={() => setStart("patch")} initial={wanted} />
        </article>
      </section>
    );
  }
  const modeChip = (
    <p className="review-mode-chip">
      {s.working(working?.name ?? "", mode === "automatic" ? s.automatic : s.guided)}{" "}
      <button type="button" className="quiet small" onClick={() => setStart("patch")}>
        {s.change}
      </button>
    </p>
  );
  if (mode === "automatic") {
    return (
      <section className="review">
        {modeChip}
        <article className="panel review-body">
          <AutomaticRun
            report={report}
            survey={survey}
            start={autoStart}
            onStarted={() => setAutoStart(false)}
            onGuided={() => setStored((before) => ({ ...before, mode: "guided" }))}
          />
        </article>
      </section>
    );
  }

  return (
    <section className="review">
      <div className="review-steps-bar">
        <WizardBar
          current={stored.step}
          onGo={(step) => go(step as ReviewStep)}
          steps={REVIEW_STEPS.map((step) => {
            const count = open[step];
            return {
              id: step,
              label: r.step[step].title,
              note:
                count !== null && count > 0
                  ? step === "collisions"
                    ? r.openPlaces(count)
                    : r.open(count)
                  : undefined,
              done: isStepDone(step, count, stored.seen),
            };
          })}
        />
        {stored.step === "collisions" && <div ref={setBar} className="review-steps-tools" />}
        {modeChip}
      </div>

      <article className="panel review-body" aria-label={r.step[stored.step].title}>
        <div className="review-step-body">
          {stored.step === "install" && (
            <InstallStep
              report={report}
              mods={mods}
              plugins={plugins}
              onTasks={() => onOpen("overview")}
              onMods={() => onOpen("mods")}
            />
          )}
          {stored.step === "assets" && (
            <AssetsStep duels={allDuels} onOpen={() => onOpen("assets")} />
          )}
          {stored.step === "map" && (
            <MapStep
              report={report}
              clusters={clusters}
              onPlace={(key) => {
                setClusterAt(key);
                go("collisions");
              }}
              onMap={() => onOpen("map")}
            />
          )}
          {stored.step === "collisions" && (
            <PairQuestions
              report={report}
              clusters={clusters}
              survey={survey}
              onGo={setClusterAt}
              labelOf={(key) => {
                const cluster = clusters.find((each) => each.key === key);
                return cluster === undefined
                  ? null
                  : `${pluginName(cluster.plugins[0])} ⟷ ${pluginName(cluster.plugins[1])}`;
              }}
            />
          )}
          {stored.step === "collisions" && (
            <CollisionsStep
              report={report}
              game={game}
              bar={bar}
              accepted={decided.leftOnPurpose}
              onAccept={leaveOnPurpose}
              survey={survey}
              onSurvey={(key, found) => setSurvey(measuredPlaces.add(report, key, found))}
              clusters={clusters}
              cursor={clusterAt}
              onCursor={setClusterAt}
            />
          )}
          {stored.step === "report" && (
            <ReportStep
              report={report}
              game={game}
              clusters={clusters}
              open={open}
              assets={assets}
              onCluster={(key) => {
                setClusterAt(key);
                go("collisions");
              }}
              onStep={go}
            />
          )}
        </div>
        {/* Between the steps; moving within a step is the step's own. */}
        <footer className="review-foot">
          {previous !== undefined && (
            <button type="button" className="quiet" onClick={() => go(previous)}>
              {r.stepBack(r.step[previous].title)}
            </button>
          )}
          <span className="spacer" />
          {following === undefined ? (
            <button type="button" className="quiet" onClick={() => go("install")}>
              {r.restart}
            </button>
          ) : (
            <button type="button" className="primary" onClick={next}>
              {r.stepNext(r.step[following].title)}
            </button>
          )}
        </footer>
      </article>
    </section>
  );
}

/** Game units in a cubic metre: 70 to the metre. */
const ROOM_UNITS = 70 ** 3;

/** How many times the room of the other side makes a section's side the bigger one. */
const BIGGER = 1.5;

/**
 * Where a spot is, for the stage. A city inside its walls (RiftenWorld)
 * stands on the land of its parent world, whose reading takes in the
 * city's objects too: the stage reads the parent, as the collisions' stage
 * does.
 */
function placeOf(
  spot: MapSpot,
  worlds: RenderedReport["map"]["worlds"],
): { place: StagePlace; centre: [number, number, number] } {
  const { location } = spot;
  if (location.type === "interior") {
    return { place: { type: "interior", cell: location.cell }, centre: spot.position ?? [0, 0, 0] };
  }
  return {
    place: {
      type: "exterior",
      world:
        worlds.find((world) => (world.children ?? []).includes(location.world))?.name ??
        location.world,
    },
    centre: spot.position ?? [(location.x + 0.5) * CELL, (location.y + 0.5) * CELL, 0],
  };
}

/**
 * The collisions, place by place (ADR 0050): a cluster of spots of the
 * same two mods, its structures side by side, and below them its
 * segments, each with what is decided there. One choice decides the whole
 * place; each segment can be decided on its own. Moving goes place by
 * place, decided ones included; deciding moves on to the next open place.
 */
export function CollisionsStep({
  report,
  game,
  bar,
  accepted,
  onAccept,
  survey,
  onSurvey,
  clusters,
  cursor,
  onCursor,
}: {
  report: RenderedReport;
  game: string;
  /** Where the buttons for every place go, if not above the place. */
  bar: HTMLElement | null;
  /** Parts left where they still collide on purpose, by {@link objectKey}. */
  accepted: ReadonlySet<string>;
  /** Leaves these parts as they are where they still collide. */
  onAccept: (keys: string[]) => void;
  survey: ReadonlyMap<string, StageSegment[]>;
  onSurvey: (key: string, segments: StageSegment[]) => void;
  clusters: Cluster[];
  cursor: string | null;
  onCursor: (key: string) => void;
}) {
  const {
    api,
    lang,
    ignored,
    patchChoices,
    setPatchChoices,
    spots,
    decidePassage,
    decideSpot,
    decided: shared,
  } = useSession();
  const r = useReviewTexts();
  const c = useCollisionStepTexts();
  const p = usePassageTexts();
  const w = useWalkTexts();
  const [history, setHistory] = useState<PatchChoices[]>([]);
  // The choices as they are now, for a batch that ends after the user went on.
  const latestChoices = useRef(patchChoices);
  latestChoices.current = patchChoices;
  // What the last batch of suggestions taken did, with the choices before it.
  const [taken, setTaken] = useState<{ result: TakeResult; before: PatchChoices } | null>(null);
  const takeGuard = useGuarded();
  // How far "Take suggestions" has come: it asks the game about each place in turn.
  const [taking, setTaking] = useState<{ done: number; total: number } | null>(null);
  const wz = useWizardTexts();
  // The check of every place in the background: how far, and whether to stop.
  const [measuring, setMeasuring] = useState<{ done: number; total: number } | null>(null);
  const stopMeasuring = useRef(false);
  const [segments, setSegments] = useState<StageSegment[]>([]);
  // The repair of the paths over what a choice would hide, shown on the
  // stage (ADR 0058).
  const [repairShown, setRepairShown] = useState<PathsOverlay | null>(null);
  // Why the game may rely on the parts of the place (ADR 0046), by key, for
  // the parts asked last; null while asking.
  const [anchors, setAnchors] = useState<{
    key: string;
    byPart: Map<string, ObjectAnchors>;
  } | null>(null);
  // Whether asking for the ties failed (nothing is then known, and nothing is hidden), and asking again.
  const [tiesFailed, setTiesFailed] = useState(false);
  // The plugins that could not be read, when that is why the ties are not known.
  const [tiesPlugins, setTiesPlugins] = useState<string[]>([]);
  const [tiesAttempt, setTiesAttempt] = useState(0);
  // The section whose other choices are open, if any.
  const [sectionChoices, setSectionChoices] = useState<number | null>(null);
  // What the last click in the views did.
  const [note, setNote] = useState<string | null>(null);
  // What the last decision of a section did, in one line under it, with
  // the parts of the side given up it could not hide on its own.
  const [sectionNote, setSectionNote] = useState<{
    index: number;
    text: string;
    stays: Part[];
    loser: string;
  } | null>(null);
  // Parts shown in the views with the rest dimmed (ADR 0080): what a
  // button names, such as the parts a choice hides.
  const [shownApart, setShownApart] = useState<{
    id: string;
    keys: string[];
    label: string;
  } | null>(null);
  // The parts the pointer is on in a list, lit up in the views.
  const [pointed, setPointed] = useState<string[] | null>(null);
  // The parts picked in the lists, by key.
  const [picked, setPicked] = useState<Set<string>>(new Set());
  // Whether each side's list of single parts is open.
  const [singles, setSingles] = useState<[boolean, boolean]>([false, false]);
  const found = clusters.findIndex((cluster) => cluster.key === cursor);
  const at = Math.max(0, found >= 0 ? found : clusters.findIndex((cluster) => openIn(cluster) > 0));
  const cluster = clusters[at];
  const currentKey = cluster?.key ?? null;
  // The place shown is held on to, so that deciding parts of it by hand
  // does not move on to the next open one; only deciding it all does.
  useEffect(() => {
    if (currentKey !== null && currentKey !== cursor) {
      onCursor(currentKey);
    }
  }, [currentKey, cursor, onCursor]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the structures belong to the place.
  useEffect(() => {
    setSegments([]);
    setSectionChoices(null);
    setSectionNote(null);
    setNote(null);
    setShownApart(null);
    setPointed(null);
    setPicked(new Set());
    setSingles([false, false]);
  }, [currentKey]);
  // What is hidden, the same on every page (ADR 0081).
  const hidden = shared.hiddenKeys;
  // One door of stacked doors looked at alone (ADR 0067): the others as ghosts.
  const [doorLook, setDoorLook] = useState<{ object: ObjectRef; others: ObjectRef[] } | null>(null);
  const stageHidden = useMemo(
    () => (doorLook === null ? hidden : new Set([...hidden, ...doorLook.others.map(matchKey)])),
    [hidden, doorLook],
  );
  // The parts of the place that a decision might hide, to ask the game's ties of.
  const asking = cluster === undefined ? null : partsToAsk(cluster, segments);
  const askingKey = asking === null ? "" : `${asking.place}|${asking.keys.join(",")}`;
  // biome-ignore lint/correctness/useExhaustiveDependencies: the parts are compared by their keys.
  useEffect(() => {
    if (asking === null || asking.refs.length === 0) {
      setAnchors({ key: askingKey, byPart: new Map() });
      return;
    }
    let outdated = false;
    setAnchors(null);
    setTiesFailed(false);
    setTiesPlugins([]);
    api
      .objectAnchorsAnswer(asking.place, asking.refs)
      .then((answer) => {
        if (outdated) {
          return;
        }
        const { anchors: found, plugins } = readAnchorsAnswer(answer);
        if (found === null) {
          setTiesFailed(true);
          setTiesPlugins(plugins);
          return;
        }
        setAnchors({
          key: askingKey,
          byPart: new Map(
            found.map((one) => [objectKey(one.object.plugin, one.object.localId), one]),
          ),
        });
      })
      .catch(() => {
        if (!outdated) {
          setTiesFailed(true);
        }
      });
    return () => {
      outdated = true;
    };
  }, [api, askingKey, tiesAttempt]);
  // The paths characters walk on over the same parts (ADR 0051), asked as
  // the stage reads the place: outside in the parent worldspace, near the
  // place's middle.
  const stagePlace =
    cluster?.spots[0] === undefined ? null : placeOf(cluster.spots[0].item.spot, report.map.worlds);
  const {
    walked,
    failed: walksFailed,
    retry: retryWalks,
  } = useWalkedState(
    askingKey,
    stagePlace === null
      ? null
      : stagePlace.place.type === "exterior"
        ? stagePlace.place.world
        : stagePlace.place.cell,
    stagePlace === null || stagePlace.place.type === "interior" || cluster === undefined
      ? null
      : [cluster.centre[0], cluster.centre[1]],
    asking?.queries ?? [],
  );
  const decidedPlaces = clusters.filter((candidate) => openIn(candidate) === 0).length;
  const undo = (
    <UndoButton
      disabled={history.length === 0}
      onClick={() => {
        const previous = history[history.length - 1];
        if (previous !== undefined) {
          setHistory(history.slice(0, -1));
          setPatchChoices(previous);
          setSectionNote(null);
        }
      }}
    />
  );

  const first = cluster?.spots[0];
  if (cluster === undefined || first === undefined) {
    return (
      <div className="review-rows">
        <p>{r.allDecided}</p>
        {history.length > 0 && <div className="review-choices">{undo}</div>}
      </div>
    );
  }
  const sides = cluster.plugins;
  const names: [string, string] = [pluginName(sides[0]), pluginName(sides[1])];
  const groups = groupsOf(cluster);
  const { place } = placeOf(first.item.spot, report.map.worlds);
  const reach = cluster.radius + 2048;
  const radius = Math.min(2 * CELL, Math.max(CELL, cluster.radius + 2048));
  const bySpot = new Map(cluster.spots.map((spot) => [spot.key, spot]));
  // Until the stage has found them, every spot is a segment of its own.
  const shownSegments: StageSegment[] =
    segments.length > 0
      ? segments
      : cluster.spots.map(({ key }) => ({
          groups: [key],
          parts: [[], []],
          volumes: [0, 0],
          decor: [],
        }));
  const spotsOf = (segment: StageSegment) =>
    segment.groups.flatMap((key) => {
      const spot = bySpot.get(key);
      return spot === undefined ? [] : [spot];
    });
  const describe = (decided: Decided) =>
    decided.type === "open"
      ? r.stateOpen
      : decided.type === "kept"
        ? r.stateKept
        : decided.type === "hidden"
          ? r.stateHidden(pluginName(decided.plugin))
          : r.stateMixed(decided.open);
  const keptSideOf = (decided: Decided) =>
    decided.type !== "hidden"
      ? null
      : decided.plugin.toLowerCase() === sides[1].toLowerCase()
        ? 0
        : 1;
  const placeDecided = decidedOf(cluster.spots, patchChoices, cluster.passage?.passage);

  /** A side's parts in `chosen`, or the spots' own parts until the structures are known. */
  const partsOf = (chosen: StageSegment[], side: 0 | 1): Part[] => {
    const known = chosen.flatMap((segment) => segment.parts[side]);
    if (known.length > 0) {
      return known.map((object) => ({
        id: object.id,
        game: isTheGamesOwn(object.id),
        name: object.name ?? object.model.split(/[\\/]/).pop() ?? object.model,
        model: object.model,
      }));
    }
    return chosen.flatMap((segment) =>
      spotsOf(segment).flatMap(({ item }) =>
        (item.spot.parts ?? [])
          .filter((part) => part.plugin === sides[side])
          .map((part) => ({
            id: part.object,
            game: isTheGamesOwn(part.object),
            name: part.name,
            hideable: part.hideable,
          })),
      ),
    );
  };
  /**
   * What becomes of a part the patch would hide: it goes; it is tied into
   * the game and goes only when the user says so (careful); the game needs
   * it (locked); or it is the game's own. Unknown while the ties are asked.
   */
  const fateOf = (part: Part): Fate => {
    if (part.game) {
      return "game";
    }
    const key = objectKey(part.id.plugin, part.id.localId);
    // The same rule as deciding a passage in Map collisions (ADR 0072).
    return partFate(part.id, {
      tie: () => anchors?.byPart.get(key),
      hideable: () => part.hideable,
      walked: () => (walked?.get(key) ?? 0) > 0,
    });
  };
  /** What keeping `side` in `chosen` does to the other side's parts. */
  const effectOf = (side: 0 | 1, chosen: StageSegment[]) => {
    const parts = partsOf(chosen, side === 0 ? 1 : 0);
    const by = (fate: Fate) => parts.filter((part) => fateOf(part) === fate);
    return {
      parts,
      go: by("go"),
      careful: by("careful"),
      walked: by("walked"),
      locked: by("locked"),
      game: by("game"),
    };
  };
  const keyOfPart = (part: Part) => objectKey(part.id.plugin, part.id.localId);
  /**
   * What of a mod given up still collides with the other here after
   * `choices` (ADR 0080): parts the game needs or characters walk on,
   * tied ones and parts kept by hand. At its spots, where a part of the
   * other mod is left too; in a passage, every part left in the sections
   * given up and among the passage's other parts. Parts the user said to
   * leave as they are no longer count.
   */
  const leftoversIn = (choices: PatchChoices) =>
    leftoversOf(shared.whatIf(choices), {
      sides,
      spots: cluster.spots.map(({ key, item }) => ({
        key,
        spot: item.spot,
        finding: item.finding,
      })),
      partOf: (part): Part => ({
        id: part.object,
        game: isTheGamesOwn(part.object),
        name: part.name,
        hideable: part.hideable,
      }),
      // A section whose spots are not known is not counted as given up.
      sections:
        cluster.passage === undefined
          ? undefined
          : shownSegments
              .filter((segment) => segment.groups.length === 0 || spotsOf(segment).length > 0)
              .map((segment) => ({
                spots: spotsOf(segment).map(({ item }) => ({
                  spot: item.spot,
                  finding: item.finding,
                })),
                parts: [partsOf([segment], 0), partsOf([segment], 1)] as const,
              })),
      accepted,
    });
  /**
   * Keeps the choices; deciding the whole place moves on to the next open
   * one, unless parts of the mod given up still collide here.
   */
  const apply = (next: PatchChoices, moveOn: boolean) => {
    setHistory([...history, patchChoices]);
    setPatchChoices(next);
    if (!moveOn || leftoversIn(next) !== null) {
      return;
    }
    const after = collisionClusters(reportSpots(report, ignored, next), report.map.passages ?? []);
    for (let step = 1; step <= clusters.length; step++) {
      const candidate = clusters[(at + step) % clusters.length];
      const now = after.find((other) => other.key === candidate?.key);
      if (candidate !== undefined && now !== undefined && openIn(now) > 0) {
        onCursor(candidate.key);
        return;
      }
    }
  };
  /**
   * Keeps `side` in `chosen`: the other side's parts that may go are
   * hidden, the careful ones and those characters walk on only when
   * `anyway`; what the game needs stays.
   */
  const keepPlan = (side: 0 | 1, chosen: StageSegment[], anyway: boolean): SidePlan => {
    const effect = effectOf(side, chosen);
    const gone = anyway ? [...effect.go, ...effect.careful, ...effect.walked] : effect.go;
    const stays = anyway ? effect.locked : [...effect.careful, ...effect.walked, ...effect.locked];
    // Every spot of the segments is decided, also where the losing side's
    // parts there are the game's own and stay.
    return {
      kept: partsOf(chosen, side).map((part) => part.id),
      gone: gone.map((part) => part.id),
      spots: chosen.flatMap((segment) => spotsOf(segment).map(({ key }) => key)),
      loser: sides[side === 0 ? 1 : 0],
      stays: stays.map((part) => part.id),
    };
  };
  /**
   * The first side's parts that go when the place is kept as the game had
   * it (the second side's go with the spots): what that choice hides on
   * top of keeping the first side.
   */
  const gameParts = (chosen: StageSegment[]) => effectOf(1, chosen).go.map((part) => part.id);
  /**
   * The decisions to plan from: where the place is kept as the game had
   * it, without what that hid part by part, so that the next choice is
   * the only one.
   */
  const planFrom = (chosen: StageSegment[]) =>
    keptAsGame ? shared.whatIf(forgetObjects(patchChoices, gameParts(chosen))) : shared;
  const keep = (side: 0 | 1, chosen: StageSegment[], moveOn: boolean, anyway = false) => {
    const next = planFrom(chosen).keepSide(keepPlan(side, chosen, anyway));
    apply(next, moveOn);
    return next;
  };
  const keepBoth = (chosen: StageSegment[], moveOn: boolean) => {
    const next = planFrom(chosen).keepSide({
      kept: [...partsOf(chosen, 0), ...partsOf(chosen, 1)].map((part) => part.id),
      gone: [],
      spots: chosen.flatMap((segment) => spotsOf(segment).map(({ key }) => key)),
      loser: null,
    });
    apply(next, moveOn);
    return next;
  };
  /**
   * Keeps the place as the game had it: the first side is kept as above,
   * then its own parts that may go are hidden one by one.
   */
  const keepGame = (chosen: StageSegment[], moveOn: boolean) => {
    let next = planFrom(chosen).keepSide(keepPlan(0, chosen, false));
    for (const object of gameParts(chosen)) {
      next = chooseObject(next, object, true);
    }
    apply(next, moveOn);
    return next;
  };
  /**
   * What is decided for a section: by its spots; a section without any
   * (a passage's other parts) by its parts' own choices, else as the
   * whole place (ADR 0081).
   */
  const sectionDecided = (segment: StageSegment, choices: PatchChoices) => {
    const here = spotsOf(segment);
    if (here.length > 0) {
      return decidedOf(here, choices);
    }
    const then = shared.whatIf(choices);
    return decidedOfParts(
      then,
      [...partsOf([segment], 0), ...partsOf([segment], 1)].map((part) => part.id),
      decidedOf(cluster.spots, choices, cluster.passage?.passage),
    );
  };
  const placeKept = keptSideOf(placeDecided);
  // Kept as the game had it: the first side kept, its parts that go hidden.
  const keptAsGame =
    placeKept === 0 &&
    gameParts(shownSegments).length > 0 &&
    gameParts(shownSegments).every((object) => shared.isHidden(object));
  // The suggested side of this place, by size (ADR 0050): from the stage's
  // segments, else from the check of every place.
  const measured = segments.length > 0 ? segments : (survey.get(cluster.key) ?? []);
  const suggested =
    measured.length === 0 && cluster.passage !== undefined
      ? suggestionOfPassage(cluster.passage.passage)
      : suggestionOf(measured);
  // Where nothing is clear by size, the scan's spare copy, as *Take
  // suggestions* takes it (`placeSuggestion`).
  const copies = suggested === null ? placeSuggestion(cluster, measured) : null;
  const roomText = (cubic: number) =>
    cubic < 10
      ? cubic.toLocaleString(lang, { maximumFractionDigits: cubic < 1 ? 2 : 1 })
      : Math.round(cubic).toLocaleString(lang);
  const suggestReason = (suggestion: Suggestion) => {
    const winner = suggestion.side;
    const loser = winner === 0 ? 1 : 0;
    return r.suggestReason(
      names[winner],
      suggestion.parts[winner],
      roomText(suggestion.volumes[winner]),
      names[loser],
      suggestion.parts[loser],
      roomText(suggestion.volumes[loser]),
      suggestion.single,
    );
  };
  /** The open places with a clear suggestion, as Map collisions counts them. */
  const clear = suggestedPlaces(clusters, survey);
  const unmeasured = clusters.filter(
    (candidate) => openIn(candidate) > 0 && !survey.has(candidate.key),
  ).length;
  /** Measures every open place not measured yet, in the background, one after the other. */
  const measureAll = async () => {
    const todo = clusters.filter(
      (candidate) => openIn(candidate) > 0 && !survey.has(candidate.key),
    );
    const gl = document.createElement("canvas").getContext("webgl2");
    if (gl === null || todo.length === 0) {
      return;
    }
    stopMeasuring.current = false;
    setMeasuring({ done: 0, total: todo.length });
    const layer = new AreaLayer(gl, api, () => {});
    try {
      for (const [index, candidate] of todo.entries()) {
        if (stopMeasuring.current) {
          break;
        }
        const found = await measure(layer, candidate);
        if (found !== null) {
          onSurvey(candidate.key, found);
        }
        setMeasuring({ done: index + 1, total: todo.length });
      }
    } finally {
      layer.dispose();
      setMeasuring(null);
    }
  };
  /** One place measured: its area read, its models read, its segments found. */
  const measure = async (layer: AreaLayer, candidate: Cluster) => {
    const spot = candidate.spots[0]?.item.spot;
    if (spot === undefined) {
      return null;
    }
    const where = placeOf(spot, report.map.worlds).place;
    const reachHere = candidate.radius + 2048;
    const radiusHere = Math.min(2 * CELL, Math.max(CELL, candidate.radius + 2048));
    const area = await (where.type === "exterior"
      ? api.areaObjects(where.world, candidate.centre[0], candidate.centre[1], radiusHere)
      : api.interiorObjects(where.cell)
    ).catch(() => null);
    if (area === null) {
      return null;
    }
    layer.show(area, () => LOOK.plain);
    // The models arrive one after the other; at most twenty seconds per place.
    for (let wait = 0; wait < 200; wait++) {
      const progress = layer.progress;
      if (progress.done === progress.total || stopMeasuring.current) {
        break;
      }
      await new Promise((resolve) => window.setTimeout(resolve, 100));
    }
    return findSegments(
      layer,
      area,
      groupsOf(candidate),
      candidate.centre,
      reachHere,
      candidate.passage?.keys ?? null,
    );
  };
  /**
   * Takes every clear suggestion at once by the rule Map collisions uses
   * too (`take-suggestions.ts`): of the side given up only the parts that
   * may go are hidden; what is tied in or needed stays; a place where
   * characters walk on what would go stays open; decisions made by hand
   * stay. One undo takes the whole batch back.
   */
  const takeAll = async () => {
    const before = patchChoices;
    setTaking({ done: 0, total: clusters.length });
    const result = await takeEverySuggestion(api, {
      choices: before,
      clusters,
      survey,
      worlds: report.map.worlds,
      onProgress: (done, total) => setTaking({ done, total }),
    }).finally(() => setTaking(null));
    const after =
      result.choices === before ? before : withBatch(latestChoices.current, before, result.choices);
    if (result.choices !== before) {
      setHistory([...history, before]);
      setPatchChoices(after);
    }
    setNote(null);
    setTaken({ result: { ...result, choices: after }, before });
  };
  /** Hides one object on its own, or shows it again (ADR 0040). */
  const toggle = (part: Part) => {
    const key = objectKey(part.id.plugin, part.id.localId);
    apply(hidden.has(key) ? shared.show([part.id]) : shared.hide([part.id]), false);
  };
  /** An object clicked in the views: of the two mods, it is hidden or shown again. */
  const pick = (object: AreaObject) => {
    const part: Part = {
      id: object.id,
      game: isTheGamesOwn(object.id),
      name: object.name ?? object.model.split(/[\\/]/).pop() ?? object.model,
    };
    const plugin = object.id.plugin.toLowerCase();
    if (!sides.some((side) => side.toLowerCase() === plugin)) {
      setNote(r.pickedOther(part.name, pluginName(object.id.plugin)));
      return;
    }
    const isHidden = hidden.has(objectKey(object.id.plugin, object.id.localId));
    const fate = fateOf(part);
    if (!isHidden && (fate === "game" || fate === "locked")) {
      setNote(r.pickedStays(part.name));
      return;
    }
    toggle(part);
    const triangles = walked?.get(objectKey(object.id.plugin, object.id.localId)) ?? 0;
    setNote(
      isHidden
        ? r.pickedShown(part.name)
        : triangles > 0
          ? w.pickedWalked(part.name, triangles)
          : r.pickedHidden(part.name),
    );
  };
  /**
   * Several objects picked in the views, hidden or shown again at once: of
   * the two mods only, and what the game needs stays.
   */
  const pickMany = (objects: AreaObject[], hide: boolean) => {
    const mine = objects.filter((object) =>
      sides.some((side) => side.toLowerCase() === object.id.plugin.toLowerCase()),
    );
    const allowed = mine.filter((object) => {
      const fate = fateOf({
        id: object.id,
        game: isTheGamesOwn(object.id),
        name: object.name ?? object.model.split(/[\\/]/).pop() ?? object.model,
      });
      return !hide || (fate !== "game" && fate !== "locked");
    });
    if (allowed.length === 0) {
      setNote(
        r.pickedStays(mine.length > 0 ? c.partsCount(mine.length) : pluginName(sides[0] ?? "")),
      );
      return;
    }
    const ids = allowed.map((object) => object.id);
    apply(hide ? shared.hide(ids) : shared.show(ids), false);
    setNote(null);
  };
  /**
   * A segment's decision with the objects decided otherwise: of the side
   * hidden, parts that stay though they could go; of the side kept, parts
   * hidden; where nothing is decided, the parts hidden on their own.
   */
  const describeSegment = (segment: StageSegment, decided: Decided) => {
    const isHidden = (part: Part) => hidden.has(objectKey(part.id.plugin, part.id.localId));
    const all = [...partsOf([segment], 0), ...partsOf([segment], 1)];
    let exceptions = 0;
    let stays = 0;
    if (decided.type === "hidden") {
      const loser = decided.plugin.toLowerCase();
      exceptions = all.filter((part) =>
        part.id.plugin.toLowerCase() === loser
          ? !isHidden(part) && fateOf(part) === "go"
          : isHidden(part),
      ).length;
      stays = all.filter((part) => {
        const fate = fateOf(part);
        return (
          part.id.plugin.toLowerCase() === loser &&
          !isHidden(part) &&
          (fate === "careful" || fate === "walked")
        );
      }).length;
    } else if (decided.type === "kept") {
      exceptions = all.filter(isHidden).length;
    } else if (decided.type === "open") {
      const single = all.filter(isHidden).length;
      return single > 0 ? `${r.stateOpen} · ${r.singlyHidden(single)}` : r.stateOpen;
    }
    const said =
      exceptions > 0 ? `${describe(decided)} ${r.withExceptions(exceptions)}` : describe(decided);
    return decided.type === "hidden" && stays > 0
      ? `${said} · ${c.sectionStays(stays, pluginName(decided.plugin))}`
      : said;
  };
  const asked = anchors !== null && anchors.key === askingKey && walked !== null;
  const effects = [effectOf(0, shownSegments), effectOf(1, shownSegments)] as const;
  /** Whether keeping `side` can hide anything of the other side at all. */
  const canGo = (effect: (typeof effects)[number]) =>
    effect.go.length + effect.careful.length + effect.walked.length > 0;
  /** Shows `parts` in the views with the rest dimmed, or everything again for the same button. */
  const showApart = (id: string, parts: Part[], label: string) =>
    setShownApart((before) =>
      before?.id === id || parts.length === 0 ? null : { id, keys: parts.map(keyOfPart), label },
    );
  const decor = new Set(shownSegments.flatMap((segment) => segment.decor));
  /** A part as the lists show it. */
  const listed = (part: Part): ListedPart => {
    const key = keyOfPart(part);
    const fate = fateOf(part);
    const isHidden = hidden.has(key);
    const notes: PartNote[] = [
      ...(fate === "careful" ? (["tied"] as const) : []),
      ...(fate === "locked" ? (["needed"] as const) : []),
      ...(fate === "walked" ? (["walked"] as const) : []),
      ...(fate === "game" ? (["game"] as const) : []),
      ...(decor.has(key) ? (["rests"] as const) : []),
    ];
    return {
      key,
      id: part.id,
      name: part.name,
      side: part.id.plugin.toLowerCase() === sides[0].toLowerCase() ? 0 : 1,
      kind: partKind(part.model ?? ""),
      notes,
      hidden: isHidden,
      stays: fate === "game" ? "game" : fate === "locked" && !isHidden ? "locked" : null,
      walked: walked?.get(key) ?? 0,
    };
  };
  // Hidden and shown again as on every page (ADR 0081).
  const hideParts = (chosen: ListedPart[]) =>
    apply(shared.hide(chosen.map((part) => part.id)), false);
  const showParts = (chosen: ListedPart[]) =>
    apply(shared.show(chosen.map((part) => part.id)), false);
  const partList = (parts: Part[]) => (
    <PartList
      parts={parts.map(listed)}
      names={names}
      picked={picked}
      onPicked={setPicked}
      onHide={hideParts}
      onShow={showParts}
      onHover={setPointed}
    />
  );
  const leftovers = leftoversIn(patchChoices);
  // What can still be hidden of the leftovers; the notice offers it behind its menu.
  const leftHidable =
    leftovers === null
      ? []
      : leftovers.parts.filter((part) => {
          const fate = fateOf(part);
          return fate !== "game" && fate !== "locked";
        });
  const leftCanHide = leftHidable.length > 0;
  const leftItems: MenuItem[] =
    leftovers === null
      ? []
      : [
          ...(leftCanHide
            ? [{ label: c.leftHide, onClick: () => hideParts(leftHidable.map(listed)) }]
            : []),
          {
            label: c.leftOpen,
            icon: <Eye open />,
            onClick: () => {
              showApart(
                "left",
                leftovers.parts,
                c.leftParts(leftovers.parts.length, pluginName(leftovers.loser)),
              );
              setPicked(new Set(leftovers.parts.map(keyOfPart)));
              setSingles(leftovers.side === 0 ? [true, singles[1]] : [singles[0], true]);
            },
          },
        ];
  const stagePlaceName =
    stagePlace === null
      ? null
      : stagePlace.place.type === "exterior"
        ? stagePlace.place.world
        : stagePlace.place.cell;
  const stageCentre: [number, number] | null =
    stagePlace === null || stagePlace.place.type === "interior"
      ? null
      : [cluster.centre[0], cluster.centre[1]];
  const openInMap = () => {
    if (cluster.passage !== undefined) {
      decidePassage(first.item.spot, cluster.key);
    } else {
      decideSpot(first.item.spot);
    }
  };

  const barTools = (
    <div className="review-bar-tools">
      {measuring !== null ? (
        <>
          <span className="aside">{r.measuring(measuring.done, measuring.total)}</span>
          <button
            type="button"
            className="small quiet"
            onClick={() => {
              stopMeasuring.current = true;
            }}
          >
            {r.measureStop}
          </button>
        </>
      ) : (
        <button
          type="button"
          className="small"
          title={c.measureTip}
          disabled={unmeasured === 0}
          onClick={() => {
            measureAll().catch(() => setMeasuring(null));
          }}
        >
          {c.measure(unmeasured)}
        </button>
      )}
      <button
        type="button"
        className={clear.length > 0 ? "small primary" : "small"}
        title={c.takeTip}
        disabled={clear.length === 0 || measuring !== null || taking !== null}
        onClick={() => {
          void takeGuard.run(takeAll);
        }}
      >
        {c.take(clear.length)}
      </button>
      <ActionFailure error={takeGuard.error} lang={lang} row />
      {taking !== null && (
        <BatchProgress
          done={taking.done}
          total={taking.total}
          label={wz.takeProgress(taking.done, taking.total)}
        />
      )}
      <InfoTip text={`${c.measureTip} ${c.takeTip}`} />
    </div>
  );

  // The one bar of the page decides the place: keep one mod, or both.
  const barTexts = collisionsBarTexts[lang];
  const keepChoice = (side: 0 | 1): DecisionChoice => {
    const why =
      suggested?.side === side
        ? suggestReason(suggested)
        : copies?.side === side
          ? r.suggestCopies(names[side], names[side === 0 ? 1 : 0])
          : null;
    return {
      id: `keep-${side}`,
      label: barTexts.keep(names[side]),
      hint:
        why ??
        (cluster.passage === undefined ? r.keepHere(names[side]) : p.keepVersion(names[side])),
      pressed: placeKept === side && !keptAsGame,
      disabled: !(asked && canGo(effects[side])),
      mark: why === null ? undefined : r.suggestedTag,
      onPick: () => keep(side, shownSegments, true),
    };
  };
  const bothChoice: DecisionChoice = {
    id: "both",
    label: barTexts.both,
    hint: barTexts.bothTip,
    pressed: placeDecided.type === "kept",
    onPick: () => keepBoth(shownSegments, true),
  };
  const gameChoice: DecisionChoice = {
    id: "game",
    label: barTexts.originalGame,
    hint: barTexts.originalGameTip,
    icon: <GameIcon />,
    pressed: keptAsGame,
    disabled: !(asked && canGo(effects[1])),
    onPick: () => keepGame(shownSegments, true),
  };

  return (
    <div className="review-collision">
      {bar !== null ? createPortal(barTools, bar) : barTools}
      {tiesFailed && (
        <LookupUnknown
          what="ties"
          lang={lang}
          plugins={tiesPlugins}
          onRetry={() => setTiesAttempt((n) => n + 1)}
        />
      )}
      {walksFailed && <LookupUnknown what="walks" lang={lang} onRetry={retryWalks} />}
      <div className="review-collision-top">
        <nav className="review-structures" aria-label={r.clusterOf(at + 1, clusters.length)}>
          <button
            type="button"
            className="small"
            onClick={() =>
              onCursor(clusters[(at - 1 + clusters.length) % clusters.length]?.key ?? "")
            }
          >
            {r.previousStructure}
          </button>
          <span className="review-structures-where">
            <strong>
              {cluster.passage === undefined
                ? r.clusterOf(at + 1, clusters.length)
                : p.passageOf(at + 1, clusters.length)}
            </strong>
            <span className="aside">· {r.reportCollisions(decidedPlaces, clusters.length)}</span>
          </span>
          <button
            type="button"
            className="small"
            onClick={() => onCursor(clusters[(at + 1) % clusters.length]?.key ?? "")}
          >
            {r.nextStructure}
          </button>
        </nav>
        {decidedPlaces === clusters.length && <p className="aside">{r.allDecided}</p>}
        <div className="review-collision-head">
          <strong>
            {names[0]} <Icon of={ArrowLeftRight} /> {names[1]}
          </strong>
          <span className="aside">
            {r.clusterSpots(cluster.spots.length, shownSegments.length)} ·{" "}
            <code>{first.item.spot.console}</code>
          </span>
          <span className="review-state" data-decided={placeDecided.type !== "open"}>
            {describe(placeDecided)}
          </span>
          <span className="spacer" />
          <button type="button" className="small quiet" title={c.openInMapTip} onClick={openInMap}>
            {c.openInMap} <Icon of={ArrowUpRight} />
          </button>
        </div>
        {cluster.passage !== undefined && (
          <PassageSummary passage={cluster.passage.passage} worlds={report.map.worlds} />
        )}
      </div>
      <CompareStage3D
        place={place}
        centre={cluster.centre}
        groups={groups}
        reach={reach}
        within={cluster.passage?.keys ?? null}
        radius={radius}
        focus={doorLook === null ? null : [matchKey(doorLook.object)]}
        names={names}
        hidden={stageHidden}
        walked={walked}
        onSegments={(found) => {
          setSegments(found);
          onSurvey(cluster.key, found);
          // Their names, for the report of parts hidden on their own.
          rememberObjects(
            game,
            worldOrCell(first.item.spot.location),
            found.flatMap((segment) => [...segment.parts[0], ...segment.parts[1]]),
          );
        }}
        onPick={pick}
        onPickMany={pickMany}
        paths={repairShown}
        highlight={shownApart}
        onClearHighlight={() => setShownApart(null)}
        hover={pointed ?? (picked.size > 0 ? [...picked] : null)}
        tools={
          <>
            <PinButton
              keys={cluster.spots.filter(({ item }) => item.state === "open").map(({ key }) => key)}
            />
            {undo}
          </>
        }
      />
      <div className="review-collision-rest">
        {cluster.spots.map(({ key, item }) => {
          const group = item.spot.doors;
          if (group === null || group === undefined) {
            return null;
          }
          const at = placeOf(item.spot, report.map.worlds);
          const merge = (plan: DoorMerge | null) =>
            apply(mergeDoors(patchChoices, key, group, plan, spots), false);
          return (
            <DoorPanel
              key={key}
              group={group}
              hidden={(object) => hidden.has(matchKey(object))}
              keptAll={patchChoices[key] === null}
              onMerge={merge}
              onKeepAll={() => merge(null)}
              looking={doorLook?.object ?? null}
              onLookAt={(object) =>
                setDoorLook(
                  object === null
                    ? null
                    : {
                        object,
                        others: group.doors
                          .map((door) => door.object)
                          .filter((other) => matchKey(other) !== matchKey(object)),
                      },
                )
              }
              place={at.place.type === "exterior" ? at.place.world : at.place.cell}
              centre={at.place.type === "exterior" ? [at.centre[0], at.centre[1]] : null}
            />
          );
        })}
        {note !== null && (
          <Notice role="status" row>
            <p>{note}</p>
          </Notice>
        )}
        {taken !== null && (
          <TakenNote
            result={taken.result}
            current={cluster.key}
            labelOf={(key) => {
              const index = clusters.findIndex((candidate) => candidate.key === key);
              const other = clusters[index];
              // A place decided since is no longer left to the user.
              const since =
                other === undefined
                  ? null
                  : decidedOf(other.spots, patchChoices, other.passage?.passage).type;
              return other === undefined || (since !== "open" && since !== "mixed")
                ? null
                : `${r.clusterOf(index + 1, clusters.length)}: ${pluginName(other.plugins[0])} ⟷ ${pluginName(other.plugins[1])}`;
            }}
            onGo={onCursor}
            onUndo={
              history[history.length - 1] === taken.before
                ? () => {
                    setHistory(history.slice(0, -1));
                    setPatchChoices(taken.before);
                    setTaken(null);
                  }
                : null
            }
          />
        )}
        <DecisionBar
          className="review-bar"
          label={barTexts.bar}
          choices={[keepChoice(0), bothChoice, keepChoice(1), gameChoice]}
        />
        <div className="review-sides">
          {([0, 1] as const).map((side) => (
            <SideColumn
              key={`${cluster.key}:${side}`}
              side={side}
              name={names[side]}
              other={names[side === 0 ? 1 : 0]}
              kept={placeKept === side}
              suggested={
                suggested?.side === side
                  ? suggestReason(suggested)
                  : copies?.side === side
                    ? r.suggestCopies(names[side], names[side === 0 ? 1 : 0])
                    : null
              }
              asked={asked}
              effect={effects[side]}
              anchors={anchors?.byPart ?? new Map()}
              walked={walked}
              walkPlace={stagePlaceName}
              walkCentre={stageCentre}
              decor={decor}
              onAnyway={() => keep(side, shownSegments, true, true)}
              onRepairShown={setRepairShown}
              shownApart={shownApart?.id ?? null}
              onShowApart={showApart}
              singles={singles[side]}
              onSingles={() =>
                setSingles(side === 0 ? [!singles[0], singles[1]] : [singles[0], !singles[1]])
              }
              list={partList(partsOf(shownSegments, side))}
              preference={
                <PreferenceMark
                  spots={cluster.spots.map(({ item }) => item.spot)}
                  plugin={cluster.plugins[side]}
                />
              }
            />
          ))}
        </div>
        <div className="review-choices">
          {leftovers !== null && (
            <Notice
              tone="warning"
              row
              className="review-left"
              details={c.leftDetails(pluginName(leftovers.loser), !leftCanHide)}
              actions={
                <>
                  <button
                    type="button"
                    className="small"
                    title={c.leftKeepBothTip}
                    onClick={() => onAccept(leftovers.parts.map(keyOfPart))}
                  >
                    {c.leftKeepBoth}
                  </button>
                  <OverflowMenu items={leftItems} />
                </>
              }
            >
              {c.leftNote(leftovers.parts.length)}
            </Notice>
          )}
        </div>
        <section className="review-segments">
          <h4>{c.sectionsTitle}</h4>
          <ol>
            {shownSegments.map((segment, index) => {
              const here = spotsOf(segment);
              const decided = sectionDecided(segment, patchChoices);
              const kept = keptSideOf(decided);
              const counts = [segment.parts[0].length, segment.parts[1].length] as const;
              const kinds = new Set(here.map(({ item }) => item.kind));
              const worst = KINDS_WORST_FIRST.find((kind) => kinds.has(kind));
              const suggestion = suggestionOf([segment]);
              // In m³; one side counts as bigger with half again the room.
              const room = [
                segment.volumes[0] / ROOM_UNITS,
                segment.volumes[1] / ROOM_UNITS,
              ] as const;
              const larger: 0 | 1 = room[0] >= room[1] ? 0 : 1;
              const bigger: 0 | 1 | null =
                suggestion?.side ??
                (counts[0] === 0 ||
                counts[1] === 0 ||
                room[larger] < BIGGER * room[larger === 0 ? 1 : 0]
                  ? null
                  : larger);
              const what =
                counts[0] === 0 || counts[1] === 0
                  ? c.sectionOnly(names[counts[0] === 0 ? 1 : 0], counts[0] + counts[1])
                  : bigger !== null
                    ? c.sectionBigger(
                        names[bigger],
                        counts[bigger],
                        roomText(room[bigger]),
                        names[bigger === 0 ? 1 : 0],
                        counts[bigger === 0 ? 1 : 0],
                        roomText(room[bigger === 0 ? 1 : 0]),
                      )
                    : c.sectionAlike(names[0], counts[0], names[1], counts[1]);
              // One thing to do: keep the bigger version, or what the whole
              // place keeps; where neither can hide anything, keep both.
              // Without a reason, the two versions are offered alike.
              const wanted = bigger ?? placeKept;
              const canKeep = (side: 0 | 1) => asked && canGo(effectOf(side, [segment]));
              const recommended: 0 | 1 | "both" | null =
                wanted !== null && canKeep(wanted)
                  ? wanted
                  : asked && !canKeep(0) && !canKeep(1)
                    ? "both"
                    : null;
              const offered: (0 | 1 | "both")[] = recommended === null ? [0, 1] : [recommended];
              // Every choice is recorded and said in one line under the
              // section, with what of the side given up stays and why.
              const choose = (choice: 0 | 1 | "both") => {
                setSectionChoices(null);
                if (choice === "both") {
                  keepBoth([segment], false);
                  setSectionNote({ index, text: c.sectionBoth(index + 1), stays: [], loser: "" });
                  return;
                }
                const effect = effectOf(choice, [segment]);
                const loser = names[choice === 0 ? 1 : 0];
                const next = keep(choice, [segment], false);
                // What stays once decided: a spot's decision hides tied parts at it too.
                const then = shared.whatIf(next).hiddenKeys;
                const stays = [...effect.careful, ...effect.walked].filter(
                  (part) => !then.has(keyOfPart(part)),
                );
                setSectionNote({
                  index,
                  text:
                    sectionDecided(segment, next).type === "open"
                      ? c.sectionOpen(index + 1, loser)
                      : c.sectionKept(index + 1, names[choice]),
                  stays,
                  loser,
                });
              };
              const label = (choice: 0 | 1 | "both") =>
                choice === "both" ? r.keepBothHere : r.keepHere(names[choice]);
              const others = ([0, 1, "both"] as const).filter(
                (choice) => decided.type !== "open" || !offered.includes(choice),
              );
              const parts = [...partsOf([segment], 0), ...partsOf([segment], 1)];
              const showId = `section:${index}`;
              const choicesOpen = sectionChoices === index;
              return (
                <li
                  key={segment.groups.join(",")}
                  className="review-section"
                  data-decided={decided.type !== "open" ? "" : undefined}
                >
                  <button
                    type="button"
                    className="review-section-show small"
                    aria-pressed={shownApart?.id === showId}
                    title={c.sectionShowTip}
                    disabled={parts.length === 0}
                    onClick={() =>
                      showApart(
                        showId,
                        parts,
                        segment.groups.length === 0 && cluster.passage !== undefined
                          ? p.looseParts(index + 1)
                          : r.segmentName(index + 1, segment.groups.length),
                      )
                    }
                  >
                    <Eye open /> {c.sectionShow}
                  </button>
                  <div className="review-section-body">
                    <div className="review-section-head">
                      <strong>
                        {segment.groups.length === 0 && cluster.passage !== undefined
                          ? p.looseParts(index + 1)
                          : r.segmentName(index + 1, segment.groups.length)}
                      </strong>
                      {worst !== undefined && <Chip>{c.spotKind[worst]}</Chip>}
                      <span className="review-state" data-decided={decided.type !== "open"}>
                        {decided.type === "open"
                          ? r.stateOpen
                          : `✓ ${describeSegment(segment, decided)}`}
                      </span>
                    </div>
                    <p className="review-section-what">{what}</p>
                    <div className="review-section-actions">
                      {decided.type === "open" ? (
                        <>
                          {recommended !== null && <span className="aside">{c.recommended}</span>}
                          {offered.map((choice) => (
                            <button
                              type="button"
                              key={choice}
                              className={recommended === null ? "small" : "small primary"}
                              disabled={choice !== "both" && !canKeep(choice)}
                              title={recommended === null ? undefined : c.recommendedTip}
                              onClick={() => choose(choice)}
                            >
                              {label(choice)}
                            </button>
                          ))}
                        </>
                      ) : null}
                      <button
                        type="button"
                        className="small quiet"
                        aria-expanded={choicesOpen}
                        onClick={() => setSectionChoices(choicesOpen ? null : index)}
                      >
                        {decided.type === "open" ? c.otherChoices : c.change}{" "}
                        <DisclosureMark open={choicesOpen} />
                      </button>
                      {choicesOpen && (
                        <>
                          {others.map((choice) => (
                            <button
                              type="button"
                              key={choice}
                              className="small"
                              aria-pressed={
                                choice === "both" ? decided.type === "kept" : kept === choice
                              }
                              disabled={
                                choice !== "both" && (!asked || !canGo(effectOf(choice, [segment])))
                              }
                              onClick={() => choose(choice)}
                            >
                              {label(choice)}
                            </button>
                          ))}
                          <PinButton
                            keys={here
                              .filter(({ item }) => item.state === "open")
                              .map(({ key }) => key)}
                          />
                        </>
                      )}
                    </div>
                    {sectionNote?.index === index && (
                      <Notice
                        role="status"
                        row
                        className="review-section-note"
                        details={
                          sectionNote.stays.length > 0
                            ? c.staysDetails(sectionNote.loser, sectionNote.stays.length)
                            : undefined
                        }
                        actions={
                          <>
                            {undo}
                            {sectionNote.stays.length > 0 && (
                              <OverflowMenu
                                items={[
                                  {
                                    label: r.hideAnyway(
                                      sectionNote.loser,
                                      sectionNote.stays.length,
                                    ),
                                    onClick: () => {
                                      apply(
                                        shared.hide(sectionNote.stays.map((part) => part.id)),
                                        false,
                                      );
                                      setSectionNote({ ...sectionNote, stays: [] });
                                    },
                                  },
                                ]}
                              />
                            )}
                          </>
                        }
                      >
                        {sectionNote.text}
                        {sectionNote.stays.length > 0 &&
                          ` ${c.staysShort(sectionNote.stays.length)}`}
                      </Notice>
                    )}
                    {parts.length > 0 && (
                      <Disclosure
                        className="review-section-parts"
                        title={c.sectionParts(parts.length)}
                      >
                        {partList(parts)}
                      </Disclosure>
                    )}
                  </div>
                </li>
              );
            })}
          </ol>
        </section>
      </div>
    </div>
  );
}

/** The spots of a place, each with the parts its structures start from. */
export function groupsOf(cluster: Cluster): StageGroup[] {
  const sides = cluster.plugins;
  return cluster.spots.map(({ item, key }): StageGroup => {
    const parts = item.spot.parts ?? [];
    return {
      key,
      seeds: [
        parts.filter((part) => part.plugin === sides[0]).map((part) => part.object),
        parts.filter((part) => part.plugin === sides[1]).map((part) => part.object),
      ],
    };
  });
}

/** A part a decision might hide, with what is known of it. */
interface Part {
  id: { plugin: string; localId: number };
  game: boolean;
  name: string;
  /** What the scan says of the spot's own parts: whether the patch may hide it. */
  hideable?: boolean;
  /** Its model below the data directory, where the stage knows it. */
  model?: string;
}

/**
 * What becomes of a part the patch would hide; `walked`: characters walk on
 * it, and it goes only when the user says so (ADR 0051).
 */
type Fate = PartFate;

/**
 * The parts of a place that a decision might hide, not the game's own, to
 * ask the game's ties of (ADR 0046), in the world or cell of its spots.
 */
function partsToAsk(
  cluster: Cluster,
  segments: StageSegment[],
): {
  place: string;
  refs: { plugin: string; localId: number }[];
  keys: string[];
  /** The same parts with where they stand, where the stage knows it. */
  queries: WalkQuery[];
} | null {
  const first = cluster.spots[0];
  if (first === undefined) {
    return null;
  }
  const { location } = first.item.spot;
  const place = worldOrCell(location);
  const found = new Map<string, WalkQuery>();
  const add = (id: { plugin: string; localId: number }) => {
    const key = objectKey(id.plugin, id.localId);
    if (!isTheGamesOwn(id) && !found.has(key)) {
      found.set(key, { id: { plugin: id.plugin, localId: id.localId } });
    }
  };
  for (const segment of segments) {
    for (const part of [...segment.parts[0], ...segment.parts[1]]) {
      // The game's own parts stay whatever is decided: nothing to ask.
      if (!isTheGamesOwn(part.id)) {
        found.set(objectKey(part.id.plugin, part.id.localId), {
          id: { plugin: part.id.plugin, localId: part.id.localId },
          position: part.position,
        });
      }
    }
  }
  for (const { item } of cluster.spots) {
    for (const part of item.spot.parts ?? []) {
      add(part.object);
    }
  }
  const keys = [...found.keys()].sort();
  const queries = keys.flatMap((key) => found.get(key) ?? []);
  return { place, refs: queries.map((query) => query.id), keys, queries };
}

/**
 * Parts with the same ties together, so that forty planks tied alike read
 * as one line: their names with how many of each, and the ties once.
 */
function tiedTogether(
  parts: Part[],
  anchors: Map<string, ObjectAnchors>,
): { key: string; names: string; tie: ObjectAnchors | undefined }[] {
  const groups = new Map<string, { tie: ObjectAnchors | undefined; names: Map<string, number> }>();
  for (const part of parts) {
    const tie = anchors.get(objectKey(part.id.plugin, part.id.localId));
    const key =
      tie === undefined
        ? "needed"
        : `${tie.verdict}|${tie.reasons
            .map(
              (reason) => `${reason.kind}:${reason.other?.name ?? ""}:${reason.other?.state ?? ""}`,
            )
            .join(",")}`;
    const group = groups.get(key) ?? { tie, names: new Map() };
    group.names.set(part.name, (group.names.get(part.name) ?? 0) + 1);
    groups.set(key, group);
  }
  return [...groups.entries()].map(([key, group]) => ({
    key,
    tie: group.tie,
    names: [...group.names.entries()]
      .map(([name, count]) => (count === 1 ? name : `${name} ×${count}`))
      .join(" · "),
  }));
}

/** What keeping one side does to the other's parts, grouped by their fate. */
interface Effect {
  parts: Part[];
  go: Part[];
  careful: Part[];
  walked: Part[];
  locked: Part[];
  game: Part[];
}

/** A note of a side's column that opens to say more: tied parts, parts that stay, and so on. */
type Badge = "tied" | "walked" | "stay" | "resting" | "restingStays" | "game";

/**
 * One mod's column (ADR 0080), in the mod's colour: keeping its version
 * here, what that does to the other mod's parts in a few words with the
 * way to see them, its notes as badges that open to say more, and its
 * own parts to hide one by one.
 */
function SideColumn({
  side,
  name,
  other,
  kept,
  suggested,
  asked,
  effect,
  anchors,
  walked,
  walkPlace,
  walkCentre,
  decor,
  onAnyway,
  onRepairShown,
  shownApart,
  onShowApart,
  singles,
  onSingles,
  list,
  preference,
}: {
  side: 0 | 1;
  name: string;
  /** The other mod, whose parts keeping this one hides. */
  other: string;
  kept: boolean;
  /** Why keeping this side is suggested, if it is. */
  suggested: string | null;
  /** Whether what the game needs here is known. */
  asked: boolean;
  effect: Effect;
  anchors: Map<string, ObjectAnchors>;
  /** The pieces of path characters walk on, by part. */
  walked: Map<string, number> | null;
  /** Where the paths are asked about, as for `walked`. */
  walkPlace: string | null;
  walkCentre: [number, number] | null;
  /** The parts that are decor resting on others, by key. */
  decor: Set<string>;
  onAnyway: () => void;
  /** Told what the repair of the paths shows in the view (ADR 0058). */
  onRepairShown: (overlay: PathsOverlay | null) => void;
  /** Which parts the views show apart now, by the button's id. */
  shownApart: string | null;
  onShowApart: (id: string, parts: Part[], label: string) => void;
  /** Whether the list of this side's parts is open. */
  singles: boolean;
  onSingles: () => void;
  list: ReactNode;
  /** The mark of a preference that keeps this side (ADR 0086). */
  preference?: ReactNode;
}) {
  const r = useReviewTexts();
  const c = useCollisionStepTexts();
  const w = useWalkTexts();
  const [open, setOpen] = useState<Badge | null>(null);
  const isDecor = (part: Part) => decor.has(objectKey(part.id.plugin, part.id.localId));
  const resting = effect.go.filter(isDecor);
  const restingStays = [
    ...effect.careful,
    ...effect.walked,
    ...effect.locked,
    ...effect.game,
  ].filter(isDecor);
  const pieces = effect.walked.reduce(
    (sum, part) => sum + (walked?.get(objectKey(part.id.plugin, part.id.localId)) ?? 0),
    0,
  );
  const anyway = effect.careful.length + effect.walked.length;
  // Where characters could no longer go with those parts hidden (ADR 0059).
  const reach = useReach(
    walkPlace,
    walkCentre,
    effect.walked.map((part) => part.id),
  );
  const nothing = effect.go.length + anyway === 0;
  const badges: { id: Badge; parts: Part[]; text: string; tone: "warning" | "neutral" }[] = [
    {
      id: "tied" as const,
      parts: effect.careful,
      text: c.badgeTied(effect.careful.length),
      tone: "warning" as const,
    },
    {
      id: "walked" as const,
      parts: effect.walked,
      text: c.badgeWalked(effect.walked.length),
      tone: "warning" as const,
    },
    {
      id: "stay" as const,
      parts: effect.locked,
      text: c.badgeStay(effect.locked.length),
      tone: "neutral" as const,
    },
    {
      id: "resting" as const,
      parts: resting,
      text: c.badgeResting(resting.length),
      tone: "neutral" as const,
    },
    {
      id: "restingStays" as const,
      parts: restingStays,
      text: c.badgeRestingStays(restingStays.length),
      tone: "neutral" as const,
    },
    {
      id: "game" as const,
      parts: effect.game,
      text: c.badgeGame(effect.game.length),
      tone: "neutral" as const,
    },
  ].filter((badge) => badge.parts.length > 0);
  const opened = badges.find((badge) => badge.id === open);
  const labelOf = (badge: Badge, parts: Part[]) =>
    badge === "tied"
      ? c.tiedParts(parts.length, other)
      : badge === "walked"
        ? c.walkedParts(parts.length, other)
        : badge === "stay" || badge === "game" || badge === "restingStays"
          ? c.stayingParts(parts.length, other)
          : c.goingParts(parts.length, other);
  const showWhich = (badge: Badge, parts: Part[]) => (
    <button
      type="button"
      className="small quiet"
      aria-pressed={shownApart === `${side}:${badge}`}
      onClick={() => onShowApart(`${side}:${badge}`, parts, labelOf(badge, parts))}
    >
      <Eye open /> {c.showWhich}
    </button>
  );
  const reasons = (parts: Part[]) => (
    <ul className="review-side-reasons">
      {tiedTogether(parts, anchors).map(({ key, names, tie }) => (
        <li key={key}>
          <strong>{names}</strong>
          {tie === undefined ? (
            <span className="aside"> {r.neededByGame}</span>
          ) : (
            <AnchorReasons anchors={tie} />
          )}
        </li>
      ))}
    </ul>
  );
  const hideAnywayButton = anyway > 0 && (
    <button type="button" className="small" onClick={onAnyway}>
      {effect.walked.length > 0
        ? w.hideAnyway(other, anyway)
        : r.hideAnyway(other, effect.careful.length)}
    </button>
  );

  return (
    <section className="review-side" data-side={side} data-kept={kept ? "" : undefined}>
      <header className="review-side-head">
        <strong className="stage3-swatch" data-side={side}>
          {name}
        </strong>
        {suggested !== null && (
          <Chip tone="info" title={suggested}>
            {r.suggestedTag}
          </Chip>
        )}
        {preference}
        {kept && (
          <Chip tone="ok" icon>
            {c.keptHere}
          </Chip>
        )}
      </header>
      {!asked ? (
        <p className="aside">{r.checkingTies}</p>
      ) : (
        effect.parts.length > 0 && (
          <>
            <Notice
              tone={nothing ? "warning" : "info"}
              row
              className="review-side-effect"
              details={nothing ? c.effectNothingTip : undefined}
              actions={
                effect.go.length > 0 && (
                  <button
                    type="button"
                    className="small quiet"
                    aria-pressed={shownApart === `${side}:go`}
                    onClick={() =>
                      onShowApart(`${side}:go`, effect.go, c.goingParts(effect.go.length, other))
                    }
                  >
                    <Eye open /> {c.showThese}
                  </button>
                )
              }
            >
              {nothing
                ? c.effectNothing(other)
                : c.effectGo(other, effect.go.length, effect.parts.length)}
            </Notice>
            {badges.length > 0 && (
              <div className="review-side-badges">
                {badges.map((badge) => (
                  <button
                    type="button"
                    key={badge.id}
                    className="review-side-badge"
                    data-tone={badge.tone}
                    aria-expanded={open === badge.id}
                    onClick={() => setOpen(open === badge.id ? null : badge.id)}
                  >
                    {badge.id === "walked" && <PathIcon />}
                    {badge.text}
                    <DisclosureMark open={open === badge.id} />
                  </button>
                ))}
              </div>
            )}
            {opened !== undefined && (
              <div className="review-side-more">
                {opened.id === "tied" && (
                  <>
                    <p>{c.tiedExplain}</p>
                    {reasons(opened.parts)}
                    <div className="review-side-actions">
                      {showWhich("tied", opened.parts)}
                      {hideAnywayButton}
                    </div>
                  </>
                )}
                {opened.id === "walked" && (
                  <>
                    <Notice
                      tone="warning"
                      row
                      className="walk-warning"
                      details={w.keepDetails(
                        other,
                        counted(effect.walked.map((part) => part.name)),
                        pieces,
                      )}
                    >
                      {w.keepWarning(effect.walked.length)}
                    </Notice>
                    <ReachNote
                      reach={reach}
                      follow={
                        walkPlace === null
                          ? null
                          : {
                              place: walkPlace,
                              centre: walkCentre,
                              hidden: effect.walked.map((part) => part.id),
                            }
                      }
                    />
                    {walkPlace !== null && (
                      <RepairPaths
                        place={walkPlace}
                        centre={walkCentre}
                        objects={[...effect.go, ...effect.walked].map((part) => part.id)}
                        onShow={onRepairShown}
                      />
                    )}
                    <div className="review-side-actions">
                      {showWhich("walked", opened.parts)}
                      {hideAnywayButton}
                    </div>
                  </>
                )}
                {opened.id === "stay" && (
                  <>
                    <p>{c.stayExplain}</p>
                    {reasons(opened.parts)}
                    <div className="review-side-actions">{showWhich("stay", opened.parts)}</div>
                  </>
                )}
                {(opened.id === "resting" || opened.id === "restingStays") && (
                  <>
                    <p>
                      {opened.id === "resting" ? c.restingExplain : c.restingStaysExplain}{" "}
                      {counted(opened.parts.map((part) => part.name))}
                    </p>
                    <div className="review-side-actions">{showWhich(opened.id, opened.parts)}</div>
                  </>
                )}
                {opened.id === "game" && (
                  <>
                    <p>{c.gameExplain}</p>
                    <div className="review-side-actions">{showWhich("game", opened.parts)}</div>
                  </>
                )}
              </div>
            )}
          </>
        )
      )}
      <button
        type="button"
        className="small quiet review-side-singles"
        aria-expanded={singles}
        onClick={onSingles}
      >
        <DisclosureMark open={singles} /> {c.hideSingles(name)}
      </button>
      {singles && list}
    </section>
  );
}
