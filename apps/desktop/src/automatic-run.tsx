// Step by step's automatic mode (ADR 0116): one click, after the warning,
// runs the steps in the order of the analysis' §2.4. Each step takes only
// what `automatic-plan.ts` counts as safe, through the same functions the
// buttons call (`takeEverySuggestion`, `resolveDuel`, the patch's own
// install), waits for Vortex and the next scan where it asked Vortex for
// something, and lists what it left. The run is kept in the patch book as
// a journal; one button takes it back.

import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { type Session, useSession } from "./Actions";
import { isHandedOn } from "./action-outcomes";
import { listApartQuestions } from "./apart";
import { automaticHooks } from "./automatic-hooks";
import {
  AUTO_STEPS,
  type AutoScope,
  type AutoStep,
  duelsPlan,
  findingsPlan,
  type LeftItem,
  stepsOfScope,
  undoOf,
  viewOfStep,
} from "./automatic-plan";
import {
  type Answer,
  type AutoQuestion,
  apartSpotsOf,
  applyAnswers,
  planQuestions,
} from "./automatic-questions";
import { AutomaticQuestions } from "./automatic-questions.tsx";
import { useAutomaticQuestionTexts } from "./automatic-questions-texts";
import { bookAfterInstall, decidePlaces } from "./automatic-steps";
import { bytePicks } from "./automatic-technical.ts";
import { activePatch, tickedOf } from "./book";
import { resolveDuel } from "./Duels";
import { forecastOf, forecastOfRun, rememberForecast, storedForecast } from "./forecast";
import { checkListOf, stateOfRow } from "./game-check";
import { GameCheck } from "./game-check-list";
import type { BookPatch, PatchBook, RunRequest, RunRule, StepRun } from "./generated/patch-book";
import type { Action, Patch, RenderedReport } from "./generated/rendered-report";
import { healthOf, reportSpots } from "./health";
import { onProposalsProgress, proposeInBackground } from "./navmesh-automation";
import { fileDuels } from "./Overview";
import { usePromiseTexts } from "./overview-promise-texts";
import { pairAreas } from "./pair-areas";
import { hitsOf, withRule } from "./pair-rules";
import { usePairRuleTexts } from "./pair-rules-texts";
import { pairsOf } from "./patch";
import { installedName, patchMod, stateOf, writtenPatch } from "./patch-book";
import { usePatchCompactTexts } from "./patch-compact-texts";
import { modNamer } from "./patch-entries";
import { loadLastAction, writtenAgainst } from "./patch-housekeeping";
import { pathChecksOf } from "./path-repairs";
import { proofSummary } from "./repair-proofs";
import { collisionClusters, openIn } from "./review-clusters";
import {
  advance,
  elapsedLabel,
  fractionOf,
  type PhaseKey,
  phaseLine,
  phaseOfPatch,
  type RunPhaseInfo,
} from "./run-feedback";
import {
  decisionsDiff,
  handedOn,
  ruleChanges,
  undoDecisions,
  undoRequests,
  undoRules,
  untickedDiff,
  withRun,
} from "./run-journal";
import { isWorking, stopNeedsConfirm } from "./run-lifecycle";
import { runPanel, useRunPanel } from "./run-panel";
import { createRunStore, mayStartRun, useRunStore } from "./run-state";
import type { StageSegment } from "./segments";
import { useStepModesTexts } from "./step-modes-texts";
import { takeEverySuggestion } from "./take-suggestions-run";
import { LoadingLine, Notice } from "./ui/kit";
import { useWizardTexts } from "./use-home-texts";
import { useRunFeedbackTexts } from "./use-run-feedback-texts";
import { BatchProgress } from "./wizard";

/** Where a step stands. */
type StepState = "waiting" | "running" | "done" | "skipped" | "left";

/** What the run shows while it runs and after. */
interface Progress {
  states: Record<AutoStep, StepState>;
  lines: Record<AutoStep, string[]>;
  left: LeftItem[];
  /** Places left for Guided. */
  placesLeft: number;
  waiting: boolean;
  scoreBefore: number | null;
  scoreAfter: number | null;
  /** The forecast made when the run started: about this much after the click. */
  forecast: number | null;
  failed: number;
  /** What went wrong, where the run stopped early. */
  error: string | null;
  /** What the read-back of the written patch proved, once it was read. */
  proofs: { proven: number; total: number } | null;
  /** What the step that works does now, and how far (overview-and-tasks R1). */
  phase: RunPhaseInfo | null;
  /** Whether the user stopped the run, which ended after the step it was in. */
  stopped: boolean;
}

/** What the automatic run shows and whether it goes on; read by the tile that opens it, too. */
export const runStore = createRunStore<Progress>();

const fresh = (): Progress => ({
  states: Object.fromEntries(AUTO_STEPS.map((step) => [step, "waiting"])) as Record<
    AutoStep,
    StepState
  >,
  lines: Object.fromEntries(AUTO_STEPS.map((step) => [step, []])) as unknown as Record<
    AutoStep,
    string[]
  >,
  left: [],
  placesLeft: 0,
  waiting: false,
  scoreBefore: null,
  scoreAfter: null,
  forecast: null,
  failed: 0,
  error: null,
  proofs: null,
  phase: null,
  stopped: false,
});

/** Thrown at a step's start after the user asked to stop; it ends the run like a failure, without one. */
class StoppedByUser extends Error {}

/** Kinds about paths between mods, left for the Paths page unless a hook repairs them. */
const PATH_KINDS = new Set([
  "navmeshes.paths-broken",
  "navmeshes.changes-undone",
  "navmeshes.door-cut-off",
]);

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** How long the forecast waits in the background for the check of the paths before it goes without it. */
const FORECAST_WAIT_MS = 4_000;

/** How many collisions the engine is asked to propose moving apart for, before the questions. */
const APART_LOOKED_AT = 6;

/** How long the run waits for Vortex's changes to settle (its deployments take two to three minutes). */
const SCAN_WAIT_MS = 240_000;
/** How long it waits for a first sign of change before it takes it that nothing changed. */
const IDLE_GIVE_UP_MS = 45_000;
/** How often it asks the engine whether the changes settled. */
const POLL_MS = 2_000;
/** How long Vortex is given before the scan is asked for. */
const SETTLE_MS = 3_000;

/** A patch as the journal keeps an install of it: its name, not its contents. */
function installMark(name: string): Action {
  return { type: "hide-objects", patch: { name, parts: [] } as unknown as Patch };
}

/**
 * The automatic run, and the last run's report with its undo. `start` is
 * true only right after the user ticked the warning and clicked start.
 * A `scope` other than "all" limits it to one sort of problem, as a tile of
 * the overview asks for it: the other steps are skipped and the questions
 * before the run are not asked.
 */
export function AutomaticRun({
  report,
  survey,
  start,
  scope = "all",
  onStarted,
  fromTile = false,
  onGuided,
}: {
  report: RenderedReport;
  survey: ReadonlyMap<string, StageSegment[]>;
  start: boolean;
  /** What the run is limited to; everything where absent. */
  scope?: AutoScope;
  /** Called once the run began, so that it does not start again. */
  onStarted: () => void;
  /** Whether the run was started from a tile of the overview rather than from Step by step. */
  fromTile?: boolean;
  /** Goes on in Guided, for what the run left. */
  onGuided: () => void;
}) {
  const s = useStepModesTexts();
  const w = useWizardTexts();
  const promise = usePromiseTexts();
  const pr = usePairRuleTexts();
  const session = useSession();
  // Every step reads the latest report, choices and book: they change as
  // the run decides and as Vortex acts.
  // The run outlives its page: the user may go elsewhere while Vortex works,
  // so it reads the window's latest state, not that of this page's last render.
  const rendered = useRef({ session, report });
  rendered.current = { session, report };
  const latest = useRef({
    get current(): { session: Session; report: RenderedReport } {
      const live = rendered.current.session.run?.live();
      return live?.report == null
        ? rendered.current
        : { session: live.session, report: live.report };
    },
  }).current as { current: { session: Session; report: RenderedReport } };
  // Held outside this page: leaving it must not lose the run's report.
  const { progress, running, undone } = useRunStore(runStore);
  const { setProgress, setRunning, setUndone } = runStore;
  const [confirming, setConfirming] = useState(false);
  const [confirmingStop, setConfirmingStop] = useState(false);
  const panel = useRunPanel();
  const feedback = useRunFeedbackTexts();
  const now = useNow(running);
  /** Asks to stop; after something was written, only after a question (R2). */
  const stop = () => {
    if (stopNeedsConfirm(panel) && !confirmingStop) {
      setConfirmingStop(true);
      return;
    }
    setConfirmingStop(false);
    runPanel.dispatch({ type: "stop" });
  };
  const started = useRef(false);
  const q = useAutomaticQuestionTexts();
  const steps = stepsOfScope(scope);
  const shownSteps = AUTO_STEPS.filter((step) => steps.has(step));
  // The questions before the run, and what the user answered.
  const [preparing, setPreparing] = useState(false);
  const [asking, setAsking] = useState<AutoQuestion[] | null>(null);
  const [answers, setAnswers] = useState<Record<string, Answer>>({});

  // biome-ignore lint/correctness/useExhaustiveDependencies: starts once, on the user's click.
  useEffect(() => {
    if (start && !started.current) {
      started.current = true;
      onStarted();
      // The window of a run may be closed and opened again while it goes
      // on: the click then shows that run, it does not start another.
      if (mayStartRun(runStore.get())) {
        void prepare();
      }
    }
  }, [start]);

  /** Finds the few questions the run needs answered; none means it starts at once. */
  const prepare = async () => {
    if (isWorking(runPanel.get().phase)) {
      // A run that works is shown, never started a second time (R3).
      return;
    }
    if (scope !== "all") {
      // A tile asked for one sort of problem and was confirmed: no questions.
      void run([], {});
      return;
    }
    setPreparing(true);
    const { session: current, report: scanned } = latest.current;
    const modOf = modNamer(scanned);
    const clustersOf = (choices: typeof current.patchChoices) =>
      collisionClusters(reportSpots(scanned, current.ignored, choices), scanned.map.passages ?? []);
    const clusters = clustersOf(current.patchChoices).filter((cluster) => openIn(cluster) > 0);
    const every = pairAreas(clusters, scanned.map.worlds, modOf);
    const hits = hitsOf(current.book?.pairRules ?? [], every);
    const proposals = await proposeInBackground(current.api, scanned, current.ignored).catch(
      () => [],
    );
    const apart = await listApartQuestions(
      current.api,
      apartSpotsOf(
        clusters,
        (cluster) => {
          const location = cluster.spots[0]?.item.spot.location;
          if (location === undefined || location.type === "interior") {
            return null;
          }
          const parent = scanned.map.worlds.find((world) =>
            (world.children ?? []).includes(location.world),
          );
          return parent?.name ?? location.world;
        },
        APART_LOOKED_AT,
      ),
    ).catch(() => []);
    const planned = planQuestions({
      report: scanned,
      groups: every.filter((group) => group.places.length >= 2),
      hits,
      survey,
      clusters,
      apart,
      proposals,
      choices: current.patchChoices,
    });
    setPreparing(false);
    if (planned.length === 0) {
      void run([], {});
    } else {
      setAsking(planned);
    }
  };

  const update = (change: (before: Progress) => Progress) =>
    setProgress(change(runStore.get().progress ?? fresh()));
  const mark = (step: AutoStep, state: StepState, ...lines: string[]) =>
    update((before) => ({
      ...before,
      states: { ...before.states, [step]: state },
      lines: { ...before.lines, [step]: [...before.lines[step], ...lines] },
    }));
  /** Says what the run does now, and how far where that is counted. */
  const doing = (key: PhaseKey, done = 0, of = 0) =>
    update((before) => ({ ...before, phase: advance(before.phase, key, Date.now(), done, of) }));
  /** Lets React commit what the run just changed, so the next step reads it. */
  const settle = () => sleep(60);
  /**
   * Waits for Vortex to act, then has the window read again what changed,
   * as much of it as the engine says (ADR 0120), not the whole setup.
   */
  const waitForScan = async (key: PhaseKey = "settling") => {
    doing(key);
    update((before) => ({ ...before, waiting: true }));
    const control = latest.current.session.run;
    const since = latest.current.session.scannedAt;
    await sleep(SETTLE_MS);
    if (control === undefined) {
      latest.current.session.rescan();
      const until = Date.now() + SCAN_WAIT_MS;
      while (latest.current.session.scannedAt === since && Date.now() < until) {
        await sleep(500);
      }
    } else {
      const from = Date.now();
      const until = from + SCAN_WAIT_MS;
      let seen = false;
      let checked = false;
      while (Date.now() < until) {
        const state = await control.checkChanged();
        if (state === "checked") {
          checked = true;
          break;
        }
        seen ||= state === "settling";
        if (!seen && Date.now() - from > IDLE_GIVE_UP_MS) {
          // Nothing changed: there is nothing to read again.
          checked = true;
          break;
        }
        await sleep(POLL_MS);
      }
      if (!checked) {
        // Changes went on, but the engine never said they settled: look at all of it.
        latest.current.session.rescan();
        await sleep(SETTLE_MS);
      }
    }
    await settle();
    update((before) => ({ ...before, waiting: false }));
  };

  const run = async (questions: readonly AutoQuestion[], given: Record<string, Answer>) => {
    if (!mayStartRun(runStore.get()) || isWorking(runPanel.get().phase)) {
      // Another click started a run while this one was still asking.
      setAsking(null);
      setPreparing(false);
      return;
    }
    setAsking(null);
    setRunning(true);
    setUndone(null);
    setProgress(fresh());
    const { session: first, report: atStart } = latest.current;
    const session0 = first;
    const { api, lang, ignored } = first;
    const book = first.book;
    const patch = book === null ? undefined : activePatch(book);
    if (book === null || patch === undefined) {
      // Nothing to write to: the run says so instead of ending without a word.
      setProgress(null);
      setRunning(false);
      setUndone(s.noPatchToRun);
      return;
    }
    runPanel.begin(fromTile);
    const bookBefore = book;
    const beforeDecisions = { ...patch.decisions };
    const requests: RunRequest[] = [];
    let ruleLog: RunRule[] = [];
    let failed = 0;
    let stoppedByUser = false;
    const runId = `run-${Date.now().toString(36)}`;
    // Set when the run is over: a forecast that finishes later is still kept
    // for its run, but no longer touches the screen of a run that has ended.
    let ended = false;
    const scoreBefore = healthOf(atStart, ignored, first.patchChoices).score;
    update((before) => ({ ...before, scoreBefore }));
    // The promise of the overview, kept to be read against what comes of it.
    // The run does not wait for it: the check of the paths may take a while,
    // so the forecast is finished in the background, from what the run starts with.
    const startedAt = Math.floor(Date.now() / 1000);
    const forecastFrom = {
      report: atStart,
      ignored,
      choices: first.patchChoices,
      decisions: first.decisions,
      clusters: collisionClusters(
        reportSpots(atStart, ignored, first.patchChoices),
        atStart.map.passages ?? [],
      ),
    };
    void Promise.race([
      pathChecksOf(atStart)?.then((checked) => checked.offers) ?? Promise.resolve(null),
      sleep(FORECAST_WAIT_MS).then(() => null),
    ])
      .catch(() => null)
      .then((offers) => {
        const forecast = forecastOf({ ...forecastFrom, pathOffers: offers, scope });
        rememberForecast(first.game, forecast, startedAt, runId);
        if (!ended) {
          update((before) => ({ ...before, forecast: forecast.oneClick }));
        }
      });
    /** Keeps a request in the journal. */
    const keep = (request: RunRequest) => {
      requests.push(request);
      failed += handedOn(request) ? 0 : 1;
      if (handedOn(request)) {
        runPanel.dispatch({ type: "wrote" });
      }
    };
    /** Hands requests to Vortex and keeps them in the journal; whether any was taken. */
    const ask = async (planned: { action: Action; undo: Action | null }[]): Promise<boolean> => {
      if (planned.length === 0) {
        return false;
      }
      const outcomes = await api
        .runActions(
          planned.map((each) => each.action),
          false,
          lang,
        )
        .catch(() => []);
      let taken = false;
      for (const [at, each] of planned.entries()) {
        const status = outcomes[at]?.outcome.status ?? "failed";
        const request: RunRequest = { action: each.action, status };
        if (each.undo !== null) {
          request.undo = each.undo;
        }
        keep(request);
        taken ||= handedOn(request);
      }
      return taken;
    };

    /** The user's stop takes effect at the start of the next step, never halfway through one. */
    const checkpoint = () => {
      if (runPanel.get().phase === "stopping") {
        throw new StoppedByUser();
      }
    };
    // What the engine reports while it writes and installs the patch, and how far the paths are checked.
    const stopPatch = api.onPatchProgress?.((progress) =>
      update((before) =>
        before.states.patch === "running"
          ? {
              ...before,
              phase: advance(
                before.phase,
                phaseOfPatch(progress),
                Date.now(),
                progress.done,
                progress.of,
              ),
            }
          : before,
      ),
    );
    const stopChecking = onProposalsProgress((done, total) => {
      if (runStore.get().progress?.states.paths === "running") {
        doing("paths", done, total);
      }
    });
    session0.run?.setActive(true);
    let crashed: string | null = null;
    // Where the run stood when something went wrong: what was done is still journaled.
    try {
      // 0. Ready check.
      mark("ready", "running");
      doing("ready");
      const link = await api.managerLink(lang).catch(() => null);
      const byHand = atStart.mods.some((info) => info.mod.source === "mo2");
      const vortex =
        !byHand && link !== null && link.installed && link.running && !link.restartNeeded;
      const lines = [];
      if (!vortex) {
        lines.push(s.noLink);
      }
      if (!atStart.objectSwapper) {
        lines.push(s.noSwapper);
      }
      mark("ready", "done", ...lines);

      // The user's answers: carried out first, inside the run, so that the
      // journal holds them and one button takes them back.
      let carried = "";
      let modsMarked = false;
      if (questions.length > 0) {
        doing("answers");
        const clustersOf = (choices: typeof first.patchChoices) =>
          collisionClusters(reportSpots(atStart, ignored, choices), atStart.map.passages ?? []);
        const applied = await applyAnswers(api, {
          report: atStart,
          questions,
          answers: given,
          choices: first.patchChoices,
          clusters: clustersOf(first.patchChoices),
          survey,
          takeEvery: takeEverySuggestion,
        });
        first.setPatchChoices(applied.choices);
        const bookNow = latest.current.session.book ?? book;
        let nextBook = bookNow;
        for (const rule of applied.rules) {
          nextBook = withRule(nextBook, rule);
        }
        if (applied.rules.length > 0) {
          // Kept in the journal, so that the one button takes the rules back too.
          ruleLog = ruleChanges(bookNow, applied.rules);
          latest.current.session.setBook(nextBook);
        }
        await settle();
        if (applied.removes.length > 0) {
          if (vortex) {
            await ask(
              applied.removes.map((mod) => ({
                action: { type: "disable-mod", mod } as Action,
                undo: { type: "enable-mod", mod } as Action,
              })),
            );
            mark("mods", "done", s.requests(applied.removes.length));
            modsMarked = true;
            await waitForScan();
          } else {
            update((before) => ({
              ...before,
              left: [
                ...before.left,
                ...applied.removes.map((mod) => ({
                  id: `remove:${mod.id}`,
                  label: mod.name,
                  why: "no-link" as const,
                  step: "mods" as const,
                })),
              ],
            }));
            mark("mods", "left", q.removeNotAsked(applied.removes.length));
            modsMarked = true;
          }
        }
        carried = q.carried(applied.counts);
      }

      checkpoint();
      // 1.–4. What the findings say: blockers, clean-up, installers, whole mods.
      // After answers that removed mods the scan is a new one: what follows
      // reads it, never the report of the run's start.
      const { report: afterAnswers, session: afterSession } = latest.current;
      const planned0 = findingsPlan(afterAnswers.findings, afterSession.ignored);
      const findings = {
        requests: steps.has("cleanup") ? planned0.requests : [],
        left: planned0.left.filter((item) => steps.has(item.step)),
      };
      const leftOf = (step: AutoStep) => findings.left.filter((item) => item.step === step);
      for (const step of ["blockers", "installers", "mods"] as const) {
        if (!steps.has(step)) {
          mark(step, "skipped");
          continue;
        }
        if (step === "mods" && modsMarked) {
          // The answers already switched mods off or left them: that stays.
          continue;
        }
        mark(step, leftOf(step).length > 0 ? "left" : "skipped");
      }
      // Without the link, what would be asked of Vortex is left too.
      const unasked: LeftItem[] = vortex
        ? []
        : findings.requests.flatMap((request) => {
            const rendered = afterAnswers.findings.find(
              (each) => each.finding.id === request.finding,
            );
            return rendered === undefined
              ? []
              : [
                  {
                    id: rendered.finding.id,
                    label: rendered.headline,
                    why: "no-link",
                    step: "cleanup",
                  },
                ];
          });
      update((before) => ({
        ...before,
        left: [...before.left, ...findings.left, ...unasked],
      }));
      mark("cleanup", "running");
      doing("cleanup");
      if (vortex && findings.requests.length > 0) {
        // One deployment, after the rest, however many findings ask for it.
        const deploys = findings.requests.some((request) => request.action.type === "deploy");
        const taken = await ask([
          ...findings.requests.filter((request) => request.action.type !== "deploy"),
          ...(deploys ? [{ action: { type: "deploy" } as Action, undo: null }] : []),
        ]);
        mark("cleanup", "done", s.requests(findings.requests.length));
        if (taken || deploys) {
          await waitForScan();
        }
      } else {
        mark("cleanup", unasked.length > 0 ? "left" : "skipped");
      }

      // 5.–6. Load order and files: a sort with LOOT, then the duels that are safe.
      checkpoint();
      if (!steps.has("files")) {
        mark("order", "skipped");
        mark("files", "skipped");
      } else {
        mark("order", "running");
        mark("files", "running");
        doing("files");
        const now = latest.current;
        const byId = new Map(
          now.report.findings.map((rendered) => [rendered.finding.id, rendered]),
        );
        const planned = duelsPlan(fileDuels(now.report), now.session.decisions, byId);
        // What the files' bytes settle (identical copies, the DLL that fits the game).
        const bytes = await bytePicks(
          (paths, mods) => api.compareFiles(paths, mods),
          fileDuels(now.report),
          planned.left,
        );
        const duels = { picks: [...planned.picks, ...bytes.picks], left: bytes.left };
        update((before) => ({ ...before, left: [...before.left, ...duels.left] }));
        if (vortex) {
          await ask([{ action: { type: "sort-plugins" }, undo: null }]);
          let toDeploy = false;
          let decided = 0;
          for (const pick of duels.picks) {
            doing("files", decided, duels.picks.length);
            const current = latest.current.session;
            const rendered = fileDuels(latest.current.report).find(
              (each) => each.duel.id === pick.duel.id,
            );
            const applied = await resolveDuel(
              current,
              pick.duel,
              byId,
              pick.side,
              current.patchChoices,
              { deploy: false, steps: rendered?.resolutionSteps },
            );
            if (applied.hidden > 0) {
              current.setPatchChoices(applied.choices);
            }
            current.decide(pick.duel.id, pick.side);
            await settle();
            for (const sent of applied.sent) {
              const request: RunRequest = { action: sent.action, status: sent.status };
              const undo = undoOf(sent.action);
              if (undo !== null) {
                request.undo = undo;
              }
              keep(request);
            }
            toDeploy ||= applied.toDeploy;
            decided += 1;
          }
          if (toDeploy) {
            await ask([{ action: { type: "deploy" }, undo: null }]);
          }
          mark("order", "done");
          mark("files", decided > 0 ? "done" : "skipped", s.duelsDecided(decided));
          await waitForScan();
        } else {
          // Without the link, the duels it would decide are left too.
          const unaskedDuels: LeftItem[] = duels.picks.map((pick) => ({
            id: pick.duel.id,
            label: `${pick.duel.sides[0].name} ⟷ ${pick.duel.sides[1].name}`,
            why: "no-link",
            step: "files",
          }));
          update((before) => ({ ...before, left: [...before.left, ...unaskedDuels] }));
          mark("order", "skipped");
          mark("files", unaskedDuels.length > 0 ? "left" : "skipped");
        }
      }

      // 7. Places: first what the user's rules answer (the same function the
      // questions use), then every clear suggestion, the careful way, then the
      // game's version where the kept mod stands on a swapped game object.
      checkpoint();
      if (!steps.has("places")) {
        mark("places", "skipped");
      } else {
        mark("places", "running");
        doing("places");
        const { session: current, report: scanned } = latest.current;
        const modOf = modNamer(scanned);
        const done = await decidePlaces(api, takeEverySuggestion, {
          report: scanned,
          choices: current.patchChoices,
          rules: current.book?.pairRules ?? [],
          clustersOf: (choices) =>
            collisionClusters(
              reportSpots(scanned, current.ignored, choices),
              scanned.map.passages ?? [],
            ),
          survey,
          modOf,
          onProgress: (finished, total, rules) =>
            update((before) => ({
              ...before,
              phase: advance(before.phase, rules ? "rules" : "places", Date.now(), finished, total),
            })),
        });
        current.setPatchChoices(done.choices);
        await settle();
        update((before) => ({ ...before, placesLeft: done.left }));
        mark(
          "places",
          done.taken > 0 || done.byRules !== null ? "done" : "skipped",
          ...(carried === "" ? [] : [carried]),
          ...(done.byRules === null ? [] : [pr.applied(done.byRules.places, done.byRules.kept)]),
          s.placesDecided(done.taken),
          ...(done.restored > 0 ? [q.gameBack(done.restored)] : []),
          ...(done.left > 0 ? [s.placesLeft(done.left)] : []),
        );
      }

      // 8. Paths: "repair all safe" through its hook; the patch's own repairs always.
      checkpoint();
      if (!steps.has("paths")) {
        mark("paths", "skipped");
      } else {
        mark("paths", "running");
        doing("paths");
        const lines = [s.pathsOwn];
        const repair = automaticHooks.repairPaths;
        let repairedCount = 0;
        if (repair !== undefined) {
          const { session: current, report: scanned } = latest.current;
          const repaired = await repair(api, scanned, current.patchChoices, current.ignored).catch(
            () => null,
          );
          if (repaired === null) {
            lines.push(s.pathsRepairFailed);
          } else {
            current.setPatchChoices(repaired.choices);
            await settle();
            repairedCount = repaired.kept.length;
            lines.push(s.pathsRepaired(repaired.kept.length));
          }
        }
        // What the repairs did not cover stays for the Paths page, and the report says so.
        const open = latest.current.report.findings.filter(
          (rendered) =>
            PATH_KINDS.has(rendered.finding.kind) &&
            !latest.current.session.ignored.has(rendered.finding.id),
        ).length;
        const stillOpen = Math.max(0, open - repairedCount);
        if (stillOpen > 0) {
          lines.push(s.pathsLeft(stillOpen));
          update((before) => ({
            ...before,
            left: [
              ...before.left,
              {
                id: "paths:open",
                label: s.pathsLeft(stillOpen),
                why: "by-page" as const,
                step: "paths" as const,
              },
            ],
          }));
        }
        mark("paths", stillOpen > 0 ? "left" : "done", ...lines);
      }

      // 9. Write the patch, install it, switch it on, load it last.
      checkpoint();
      if (!steps.has("patch")) {
        mark("patch", "skipped");
      } else {
        mark("patch", "running");
        doing("patch-moves");
        await installPatch({
          latest,
          patchId: patch.id,
          vortex,
          ask,
          keep,
          waitForScan,
          mark,
          doing,
          onProofs: (proven, total) =>
            update((before) => ({ ...before, proofs: { proven, total } })),
          texts: s,
        });
      }
    } catch (error: unknown) {
      const stopped = error instanceof StoppedByUser;
      stoppedByUser = stopped;
      crashed = stopped ? null : error instanceof Error ? error.message : String(error);
      update((before) => ({
        ...before,
        error: crashed,
        stopped,
        states: Object.fromEntries(
          AUTO_STEPS.map((step) => [
            step,
            before.states[step] === "running" ? "left" : before.states[step],
          ]),
        ) as Record<AutoStep, StepState>,
      }));
    }
    // 10. Check: the score after, the journal; also after a failure, so that
    // what was done so far can be taken back.
    try {
      mark("check", "running");
      doing("check");
      const end = latest.current;
      const scoreAfter = healthOf(end.report, end.session.ignored, end.session.patchChoices).score;
      const endBook = end.session.book;
      const endPatch = endBook?.patches.find((each) => each.id === patch.id);
      const journal: StepRun = {
        id: runId,
        at: Math.floor(Date.now() / 1000),
        patch: patch.id,
        decisions: decisionsDiff(beforeDecisions, endPatch?.decisions ?? beforeDecisions),
        requests,
        rules: ruleLog,
        unticked: untickedDiff(bookBefore, endBook ?? bookBefore),
        scoreBefore: Math.round(scoreBefore),
        scoreAfter: Math.round(scoreAfter),
        undone: false,
      };
      if (endBook !== null) {
        end.session.setBook(withRun(endBook, journal));
      }
      update((before) => ({ ...before, scoreAfter, failed }));
      mark("check", "done");
    } catch {
      // The journal could not be kept; the report below still says what happened.
    } finally {
      ended = true;
      stopPatch?.();
      stopChecking();
      update((before) => ({ ...before, phase: null }));
      session0.run?.setActive(false);
      setRunning(false);
      runPanel.dispatch({ type: "end", stopped: stoppedByUser });
    }
  };

  const lastRun = (session.book?.runs ?? []).at(-1) ?? null;
  const kept = forecastOfRun(storedForecast(session.game), lastRun?.id);
  const undo = async (journal: StepRun) => {
    setConfirming(false);
    const { session: current, report: now } = latest.current;
    const book = current.book;
    if (book === null) {
      return;
    }
    const decided = undoDecisions(book, journal);
    const ruled = undoRules(decided.book, journal);
    const back = ruled.book;
    const kept = decided.kept + ruled.kept;
    current.setBook(back);
    const { actions, without } = undoRequests(journal);
    // An install is taken back by switching off the patch's mod, found by its name.
    const resolved = actions.flatMap((action): Action[] => {
      if (action.type === "disable-mod" && action.mod.id === "") {
        const mod = patchMod(now, action.mod.name);
        return mod === null
          ? []
          : [
              {
                type: "disable-mod",
                mod: { id: mod.id, name: mod.name, source: mod.source },
              },
            ];
      }
      return [action];
    });
    // What could not be asked at all (its mod is not found any more) or was
    // not taken by the mod manager is still in place.
    let notBack = actions.length - resolved.length;
    if (resolved.length > 0) {
      const outcomes = await current.api
        .runActions(resolved, false, current.lang)
        .catch(() => null);
      // `runActions` answers one outcome per action, in the order asked; an
      // outcome that is missing counts as not taken (fail closed).
      notBack += resolved.filter(
        (_, at) => outcomes === null || !isHandedOn(outcomes[at]?.outcome.status ?? "failed"),
      ).length;
      current.rescan();
    }
    const installed = (journal.requests ?? []).some(
      (request) => request.action.type === "hide-objects",
    );
    setUndone(
      `${s.undone(kept, without)}${notBack > 0 ? ` ${s.undoNotBack(notBack)}` : ""}${
        installed ? ` ${s.writeAgainAfterUndo}` : ""
      }`,
    );
    // The result is no longer in effect: it is not shown as if it were.
    setProgress(null);
  };

  if (preparing) {
    return (
      <section className="automatic-run" aria-label={s.automatic}>
        <LoadingLine text={q.preparing} />
      </section>
    );
  }
  if (asking !== null) {
    return (
      <AutomaticQuestions
        report={report}
        questions={asking}
        answers={answers}
        onAnswer={(id, answer) => setAnswers((before) => ({ ...before, [id]: answer }))}
        onStart={() => void run(asking, answers)}
        onCancel={() => setAsking(null)}
      />
    );
  }
  const goingElsewhere = progress === null && !running && session.run?.active() === true;
  if (progress === null && !running && lastRun === null && undone === null && !goingElsewhere) {
    return (
      <section className="automatic-run" aria-label={s.automatic}>
        <NotRunning text={s.notStarted} onStart={() => void prepare()} onGuided={onGuided} />
      </section>
    );
  }
  return (
    <section
      className="automatic-run"
      aria-label={s.automatic}
      data-result={!running && progress !== null}
    >
      {goingElsewhere && <LoadingLine text={s.runGoing} />}
      {progress !== null && (
        <div className="automatic-progress">
          <BatchProgress
            done={
              shownSteps.filter((step) =>
                ["done", "skipped", "left"].includes(progress.states[step]),
              ).length
            }
            total={shownSteps.length}
            label={w.runProgress(
              shownSteps.filter((step) =>
                ["done", "skipped", "left"].includes(progress.states[step]),
              ).length,
              shownSteps.length,
            )}
          />
        </div>
      )}
      {running && (
        <div className="automatic-control">
          {panel.open && panel.reopened && <p role="status">{feedback.sameRun}</p>}
          {panel.phase === "stopping" ? (
            <p role="status">{feedback.stopping}</p>
          ) : confirmingStop ? (
            <>
              <p>{feedback.stopSure}</p>
              <button type="button" className="danger" onClick={stop}>
                {feedback.stopYes}
              </button>
              <button type="button" onClick={() => setConfirmingStop(false)}>
                {feedback.stopNo}
              </button>
            </>
          ) : (
            <button
              type="button"
              disabled={progress?.states.patch === "running"}
              title={progress?.states.patch === "running" ? feedback.stopLast : feedback.stopHint}
              onClick={stop}
            >
              {feedback.stop}
            </button>
          )}
        </div>
      )}
      {progress !== null && (
        <ol className="automatic-steps">
          {shownSteps.map((step) => (
            <li key={step} data-state={progress.states[step]}>
              <span className="automatic-step-title">{s.step[step]}</span>
              <span className="automatic-step-state">
                {progress.states[step] === "running"
                  ? s.stepRunning
                  : progress.states[step] === "done"
                    ? s.stepDone
                    : progress.states[step] === "skipped"
                      ? s.stepSkipped
                      : progress.states[step] === "left"
                        ? s.stepLeft
                        : s.stepWaiting}
              </span>
              {running && progress.states[step] === "running" && progress.phase !== null && (
                <RunNow phase={progress.phase} now={now} />
              )}
              {progress.lines[step].map((line) => (
                <p key={line} className="aside">
                  {line}
                </p>
              ))}
            </li>
          ))}
        </ol>
      )}
      {!running && progress?.stopped === true && <p role="status">{feedback.stopped}</p>}
      {progress?.error != null && <p role="alert">{s.runFailed(progress.error)}</p>}
      {!running && progress !== null && (
        <RunReport report={report} progress={progress} onGuided={onGuided} />
      )}
      {!running && progress !== null && <RunCheckList report={report} />}
      {progress === null && !running && !goingElsewhere && (
        <NotRunning
          text={undone ?? s.notStarted}
          onStart={() => void prepare()}
          onGuided={onGuided}
        />
      )}
      {!running && lastRun !== null && !lastRun.undone && (
        <Notice
          actions={
            confirming ? (
              <>
                <button type="button" className="danger" onClick={() => void undo(lastRun)}>
                  {s.undoRun}
                </button>
                <button type="button" onClick={() => setConfirming(false)}>
                  {s.keepRun}
                </button>
              </>
            ) : (
              <button type="button" title={s.undoRunHint} onClick={() => setConfirming(true)}>
                {s.undoRun}
              </button>
            )
          }
        >
          <p>
            {confirming ? s.confirmUndo : s.lastRun(new Date(lastRun.at * 1000).toLocaleString())}
            {!confirming && lastRun.scoreBefore != null && lastRun.scoreAfter != null
              ? ` · ${s.score(lastRun.scoreBefore, lastRun.scoreAfter)}`
              : ""}
            {!confirming && kept !== null && lastRun.scoreAfter != null
              ? ` · ${promise.forecastVsReal(kept.oneClick, lastRun.scoreAfter)}`
              : ""}
          </p>
        </Notice>
      )}
    </section>
  );
}

/** The time now, renewed every second while `on`, for the elapsed time of a phase. */
function useNow(on: boolean): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!on) {
      return;
    }
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [on]);
  return now;
}

/**
 * What the working step does now: the phase with its count, a thin bar where
 * a count is known, and the time it has gone after ten seconds (R1).
 */
function RunNow({ phase, now }: { phase: RunPhaseInfo; now: number }) {
  const words = useRunFeedbackTexts();
  const fraction = fractionOf(phase);
  const elapsed = elapsedLabel(phase.since, now, words);
  return (
    <div className="automatic-now" role="status">
      <span className="automatic-now-line">
        {phaseLine(phase, words)}
        {elapsed !== null && <span className="automatic-now-time"> · {elapsed}</span>}
      </span>
      <span
        className="automatic-now-bar"
        data-counted={fraction !== null}
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={phase.of > 0 ? phase.of : undefined}
        aria-valuenow={phase.of > 0 ? phase.done : undefined}
      >
        <span
          className="automatic-now-fill"
          style={fraction === null ? undefined : { width: `${Math.round(fraction * 100)}%` }}
        />
      </span>
    </div>
  );
}

/** What the page shows when no result is on it: a short word and the two ways on. */
function NotRunning({
  text,
  onStart,
  onGuided,
}: {
  text: string;
  onStart: () => void;
  onGuided: () => void;
}) {
  const s = useStepModesTexts();
  return (
    <Notice
      actions={
        <>
          <button type="button" className="primary" onClick={onStart}>
            {s.startRun}
          </button>
          <button type="button" onClick={onGuided}>
            {s.toGuided}
          </button>
        </>
      }
    >
      <p role="status">{text}</p>
    </Notice>
  );
}

/** The in-game check list of the patch the run wrote: where to look, with a console command each. */
function RunCheckList({ report }: { report: RenderedReport }) {
  const { book, setBook, ignored, showPatch } = useSession();
  const s = useStepModesTexts();
  const patch = book === null ? undefined : activePatch(book);
  const written = useMemo(
    () =>
      patch === undefined
        ? null
        : writtenPatch(report, pairsOf(report, ignored), patch, modNamer(report)),
    [report, ignored, patch],
  );
  if (book === null || patch === undefined || written === null) {
    return null;
  }
  // The patch is tested in the game only once it is in it.
  if (stateOf(report, patch) !== "in-game") {
    return (
      <Notice
        actions={
          <button type="button" onClick={showPatch}>
            {s.toPatchPage}
          </button>
        }
      >
        <p>{s.installFirst}</p>
      </Notice>
    );
  }
  return (
    <GameCheck
      report={report}
      book={book}
      patch={patch}
      written={written}
      ticked={tickedOf(patch)}
      offered
      editable
      onChange={setBook}
    />
  );
}

/** What the run left for the user, grouped by why, with the way on in Guided. */
function RunReport({
  report,
  progress,
  onGuided,
}: {
  report: RenderedReport;
  progress: Progress;
  onGuided: () => void;
}) {
  const s = useStepModesTexts();
  const c = usePatchCompactTexts();
  const p = usePromiseTexts();
  const { openView, book, ignored, showPatch } = useSession();
  // What the user said did not fit in the game comes back as something left.
  const notFine = useMemo(() => {
    const patch = book === null ? undefined : activePatch(book);
    if (patch === undefined) {
      return [];
    }
    const written = writtenPatch(report, pairsOf(report, ignored), patch, modNamer(report));
    return checkListOf(report, written, tickedOf(patch), modNamer(report))
      .filter((row) => stateOfRow(row, patch).status === "notFine")
      .map((row) => row.label);
  }, [report, book, ignored]);
  const byWhy = new Map<string, LeftItem[]>();
  for (const item of progress.left) {
    byWhy.set(item.why, [...(byWhy.get(item.why) ?? []), item]);
  }
  // Each open place is one thing left for the user, not the whole list of them.
  const total = progress.left.length + progress.placesLeft + notFine.length;
  const groups: ReactNode[] = [...byWhy.entries()].map(([why, items]) => (
    <li key={why}>
      <strong>{s.leftWhy[why as LeftItem["why"]]}</strong>
      <ul>
        {items.slice(0, 8).map((item) => (
          <li key={item.id}>
            {openView === undefined ? (
              item.label
            ) : (
              <button
                type="button"
                className="quiet small"
                title={s.goThere}
                onClick={() => openView(viewOfStep(item.step))}
              >
                {item.label}
              </button>
            )}
          </li>
        ))}
        {items.length > 8 && <li>…</li>}
      </ul>
    </li>
  ));
  return (
    <div className="automatic-report">
      <h3>{s.reportTitle}</h3>
      {progress.scoreBefore !== null && progress.scoreAfter !== null && (
        <p className="automatic-score">
          {s.score(Math.round(progress.scoreBefore), Math.round(progress.scoreAfter))}
        </p>
      )}
      {progress.forecast !== null && progress.scoreAfter !== null && (
        <p className="automatic-score">
          {p.forecastVsReal(progress.forecast, Math.round(progress.scoreAfter))}
        </p>
      )}
      {progress.failed > 0 && <p>{s.failed(progress.failed)}</p>}
      {progress.proofs !== null && (
        <p>
          {progress.proofs.proven === progress.proofs.total
            ? c.proofsAll(progress.proofs.total)
            : c.proofsSome(progress.proofs.proven, progress.proofs.total)}
        </p>
      )}
      {total > 0 && (
        <>
          <h4>{s.leftTitle(total)}</h4>
          <ul className="automatic-left">
            {progress.placesLeft > 0 && (
              <li>
                {openView === undefined ? (
                  s.leftPlaces(progress.placesLeft)
                ) : (
                  <button
                    type="button"
                    className="quiet small"
                    title={s.goThere}
                    onClick={() => openView("collisions")}
                  >
                    {s.leftPlaces(progress.placesLeft)}
                  </button>
                )}
              </li>
            )}
            {notFine.map((label) => (
              <li key={`not-fine:${label}`}>
                <button type="button" className="quiet small" title={s.goThere} onClick={showPatch}>
                  {s.notFineInGame(label)}
                </button>
              </li>
            ))}
            {groups}
          </ul>
        </>
      )}
      <button type="button" className="primary" onClick={onGuided}>
        {s.toGuided}
      </button>
    </div>
  );
}

/** Step 9: the patch written, installed, switched on and loaded last, as the patch page does it. */
async function installPatch({
  latest,
  patchId,
  vortex,
  ask,
  keep,
  waitForScan,
  mark,
  doing,
  onProofs,
  texts: s,
}: {
  latest: { current: { session: Session; report: RenderedReport } };
  patchId: string;
  vortex: boolean;
  ask: (planned: { action: Action; undo: Action | null }[]) => Promise<boolean>;
  keep: (request: RunRequest) => void;
  waitForScan: (key?: PhaseKey) => Promise<void>;
  mark: (step: AutoStep, state: StepState, ...lines: string[]) => void;
  doing: (key: PhaseKey, done?: number, of?: number) => void;
  onProofs: (proven: number, total: number) => void;
  texts: ReturnType<typeof useStepModesTexts>;
}) {
  const { session, report } = latest.current;
  const book: PatchBook | null = session.book;
  const patch: BookPatch | undefined = book?.patches.find((each) => each.id === patchId);
  if (book === null || patch === undefined) {
    mark("patch", "skipped");
    return;
  }
  const modOf = modNamer(report);
  const toWrite = writtenPatch(report, pairsOf(report, session.ignored), patch, (plugin) =>
    modOf(plugin),
  );
  const hides = toWrite.parts.some((part) => part.objects.length > 0);
  const plugins =
    (toWrite.moves?.moves.length ?? 0) > 0 ||
    (toWrite.repairs?.places.some((place) => place.navmeshes.length > 0 || place.every) ?? false) ||
    (toWrite.repairs?.between?.length ?? 0) > 0;
  if (!hides && !plugins) {
    mark("patch", "skipped", s.patchNothing);
    return;
  }
  if (!vortex || (hides && !report.objectSwapper)) {
    mark("patch", "left", s.patchNotInstalled);
    return;
  }
  const before = stateOf(report, patch);
  const written = writtenAgainst(report, toWrite.manifest?.mods ?? [], plugins, Date.now());
  // Taken back by switching the patch's mod off, where it was not installed before;
  // its id is known only once Vortex installed it, so it is found by name then.
  const undo: Action | null =
    before === "not-installed"
      ? { type: "disable-mod", mod: { id: "", name: patch.name, source: "vortex" } }
      : null;
  // The patch is read back as the game will read it, so that the report can
  // say how many repairs were proven; the install then writes it as before.
  if (plugins) {
    const made = await session.api.createPatch(toWrite).catch(() => null);
    const proofs = made === null ? null : proofSummary(made);
    if (proofs !== null && proofs.total > 0) {
      onProofs(proofs.proven, proofs.total);
    }
  }
  const outcomes = await session.api
    .runAction({ type: "hide-objects", patch: toWrite }, session.lang)
    .catch(() => null);
  const status = outcomes?.outcome.status ?? "failed";
  const lines = [s.patchWritten(patch.name)];
  // The journal keeps the install by the patch's name, not its whole contents.
  const request: RunRequest = { action: installMark(patch.name), status };
  if (undo !== null) {
    request.undo = undo;
  }
  keep(request);
  const marked = bookAfterInstall(book, patch.id, written, status);
  if (marked === null) {
    // Vortex did not take the install: the patch is not in the game, so it is not said written.
    mark("patch", "left", s.patchFailed(patch.name));
    return;
  }
  session.setBook(marked);
  await sleep(60);
  await waitForScan("patch-scan");
  const after = latest.current.report;
  const now = latest.current.session.book?.patches.find((each) => each.id === patchId) ?? patch;
  const state = stateOf(after, now);
  if (state === "switched-off") {
    const mod = patchMod(after, installedName(after, now));
    if (mod !== null) {
      const ref = { id: mod.id, name: mod.name, source: mod.source };
      doing("patch-switch-on");
      await ask([
        { action: { type: "enable-mod", mod: ref }, undo: { type: "disable-mod", mod: ref } },
      ]);
      await waitForScan("patch-scan");
    }
  }
  const last = loadLastAction(latest.current.report, now);
  if (last !== null) {
    doing("patch-load-last");
    await ask([{ action: last, undo: undoOf(last) }]);
    lines.push(s.loadedLast);
  }
  mark("patch", "done", ...lines);
}
