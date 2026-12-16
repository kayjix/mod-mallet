// Step by step's automatic mode (ADR 0116): one click, after the warning,
// runs the steps in the order of the analysis' §2.4. Each step takes only
// what `automatic-plan.ts` counts as safe, through the same functions the
// buttons call (`takeEverySuggestion`, `resolveDuel`, the patch's own
// install), waits for Vortex and the next scan where it asked Vortex for
// something, and lists what it left. The run is kept in the patch book as
// a journal; one button takes it back.

import { type ReactNode, useEffect, useRef, useState } from "react";
import { type Session, useSession } from "./Actions";
import { automaticHooks } from "./automatic-hooks";
import {
  AUTO_STEPS,
  type AutoStep,
  duelsPlan,
  findingsPlan,
  type LeftItem,
  undoOf,
} from "./automatic-plan";
import { bytePicks } from "./automatic-technical.ts";
import { activePatch, withPatch } from "./book";
import { resolveDuel } from "./Duels";
import type { BookPatch, PatchBook, RunRequest, StepRun } from "./generated/patch-book";
import type { Action, Patch, RenderedReport } from "./generated/rendered-report";
import { healthOf, reportSpots } from "./health";
import { fileDuels } from "./Overview";
import { pairAreas } from "./pair-areas";
import { hitsOf } from "./pair-rules";
import { applyPairRules } from "./pair-rules-run";
import { usePairRuleTexts } from "./pair-rules-texts";
import { pairsOf } from "./patch";
import { patchMod, stateOf, writtenPatch } from "./patch-book";
import { modNamer } from "./patch-entries";
import { loadLastAction, writtenAgainst } from "./patch-housekeeping";
import { collisionClusters, openIn } from "./review-clusters";
import { decisionsDiff, handedOn, undoDecisions, undoRequests, withRun } from "./run-journal";
import type { StageSegment } from "./segments";
import { useStepModesTexts } from "./step-modes-texts";
import { takeEverySuggestion } from "./take-suggestions-run";
import { Notice } from "./ui/kit";
import { useWizardTexts } from "./use-home-texts";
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
  failed: number;
  /** How far the places have been looked at, while they are. */
  taking: { done: number; total: number; rules: boolean } | null;
}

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
  failed: 0,
  taking: null,
});

/** Kinds about paths between mods, left for the Paths page unless a hook repairs them. */
const PATH_KINDS = new Set([
  "navmeshes.paths-broken",
  "navmeshes.changes-undone",
  "navmeshes.door-cut-off",
]);

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** How long the run waits for Vortex and the scan after it before it goes on. */
const SCAN_WAIT_MS = 180_000;
/** How long Vortex is given before the scan is asked for. */
const SETTLE_MS = 3_000;

/** A patch as the journal keeps an install of it: its name, not its contents. */
function installMark(name: string): Action {
  return { type: "hide-objects", patch: { name, parts: [] } as unknown as Patch };
}

/**
 * The automatic run, and the last run's report with its undo. `start` is
 * true only right after the user ticked the warning and clicked start.
 */
export function AutomaticRun({
  report,
  survey,
  start,
  onStarted,
  onGuided,
}: {
  report: RenderedReport;
  survey: ReadonlyMap<string, StageSegment[]>;
  start: boolean;
  /** Called once the run began, so that it does not start again. */
  onStarted: () => void;
  /** Goes on in Guided, for what the run left. */
  onGuided: () => void;
}) {
  const s = useStepModesTexts();
  const w = useWizardTexts();
  const pr = usePairRuleTexts();
  const session = useSession();
  // Every step reads the latest report, choices and book: they change as
  // the run decides and as Vortex acts.
  const latest = useRef({ session, report });
  latest.current = { session, report };
  const [progress, setProgress] = useState<Progress | null>(null);
  const [running, setRunning] = useState(false);
  const [undone, setUndone] = useState<string | null>(null);
  const started = useRef(false);

  // biome-ignore lint/correctness/useExhaustiveDependencies: starts once, on the user's click.
  useEffect(() => {
    if (start && !started.current) {
      started.current = true;
      onStarted();
      void run();
    }
  }, [start]);

  const update = (change: (before: Progress) => Progress) =>
    setProgress((before) => change(before ?? fresh()));
  const mark = (step: AutoStep, state: StepState, ...lines: string[]) =>
    update((before) => ({
      ...before,
      states: { ...before.states, [step]: state },
      lines: { ...before.lines, [step]: [...before.lines[step], ...lines] },
    }));
  /** Lets React commit what the run just changed, so the next step reads it. */
  const settle = () => sleep(60);
  /** Waits for Vortex to act and the scan after it. */
  const waitForScan = async () => {
    update((before) => ({ ...before, waiting: true }));
    const since = latest.current.session.scannedAt;
    await sleep(SETTLE_MS);
    latest.current.session.rescan();
    const until = Date.now() + SCAN_WAIT_MS;
    while (latest.current.session.scannedAt === since && Date.now() < until) {
      await sleep(500);
    }
    await settle();
    update((before) => ({ ...before, waiting: false }));
  };

  const run = async () => {
    setRunning(true);
    setUndone(null);
    setProgress(fresh());
    const { session: first, report: atStart } = latest.current;
    const { api, lang, ignored } = first;
    const book = first.book;
    const patch = book === null ? undefined : activePatch(book);
    if (book === null || patch === undefined) {
      setRunning(false);
      return;
    }
    const beforeDecisions = { ...patch.decisions };
    const requests: RunRequest[] = [];
    let failed = 0;
    const scoreBefore = healthOf(atStart, ignored, first.patchChoices).score;
    update((before) => ({ ...before, scoreBefore }));
    /** Keeps a request in the journal. */
    const keep = (request: RunRequest) => {
      requests.push(request);
      failed += handedOn(request) ? 0 : 1;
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

    // 0. Ready check.
    mark("ready", "running");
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

    // 1.–4. What the findings say: blockers, clean-up, installers, whole mods.
    const findings = findingsPlan(atStart.findings, ignored);
    const leftOf = (step: AutoStep) => findings.left.filter((item) => item.step === step);
    for (const step of ["blockers", "installers", "mods"] as const) {
      mark(step, leftOf(step).length > 0 ? "left" : "skipped");
    }
    // Without the link, what would be asked of Vortex is left too.
    const unasked: LeftItem[] = vortex
      ? []
      : findings.requests.flatMap((request) => {
          const rendered = atStart.findings.find((each) => each.finding.id === request.finding);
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
    mark("order", "running");
    mark("files", "running");
    const now = latest.current;
    const byId = new Map(now.report.findings.map((rendered) => [rendered.finding.id, rendered]));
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

    // 7. Places: first what the user's rules answer (the same function the
    // questions use), then every clear suggestion, the careful way.
    mark("places", "running");
    {
      const { session: current, report: scanned } = latest.current;
      const modOf = modNamer(scanned);
      let choices = current.patchChoices;
      const clustersOf = (now: typeof choices) =>
        collisionClusters(reportSpots(scanned, current.ignored, now), scanned.map.passages ?? []);
      const hits = hitsOf(
        current.book?.pairRules ?? [],
        pairAreas(clustersOf(choices), scanned.map.worlds, modOf),
      );
      const ruleLines: string[] = [];
      if (hits.length > 0) {
        const applied = await applyPairRules(api, takeEverySuggestion, {
          choices,
          hits,
          survey,
          worlds: scanned.map.worlds,
          modOf,
          onProgress: (done, total) =>
            update((before) => ({ ...before, taking: { done, total, rules: true } })),
        });
        choices = applied.choices;
        ruleLines.push(pr.applied(applied.places, applied.kept));
      }
      const clusters = clustersOf(choices);
      const result = await takeEverySuggestion(api, {
        choices,
        clusters,
        survey,
        worlds: scanned.map.worlds,
        onProgress: (done, total) =>
          update((before) => ({ ...before, taking: { done, total, rules: false } })),
      });
      update((before) => ({ ...before, taking: null }));
      current.setPatchChoices(result.choices);
      await settle();
      const open = clusters.filter((cluster) => openIn(cluster) > 0).length;
      const left = open - result.taken.length;
      update((before) => ({ ...before, placesLeft: left }));
      mark(
        "places",
        result.taken.length > 0 || ruleLines.length > 0 ? "done" : "skipped",
        ...ruleLines,
        s.placesDecided(result.taken.length),
        ...(left > 0 ? [s.placesLeft(left)] : []),
      );
    }

    // 8. Paths: "repair all safe" through its hook; the patch's own repairs always.
    mark("paths", "running");
    {
      const lines = [s.pathsOwn];
      const repair = automaticHooks.repairPaths;
      if (repair !== undefined) {
        const { session: current, report: scanned } = latest.current;
        const repaired = await repair(api, scanned, current.patchChoices).catch(() => null);
        if (repaired !== null) {
          current.setPatchChoices(repaired.choices);
          await settle();
          lines.push(s.pathsRepaired(repaired.kept.length));
        }
      } else {
        const open = latest.current.report.findings.filter(
          (rendered) => PATH_KINDS.has(rendered.finding.kind) && !ignored.has(rendered.finding.id),
        ).length;
        if (open > 0) {
          lines.push(s.pathsLeft(open));
        }
      }
      mark("paths", "done", ...lines);
    }

    // 9. Write the patch, install it, switch it on, load it last.
    mark("patch", "running");
    await installPatch({
      latest,
      patchId: patch.id,
      vortex,
      ask,
      keep,
      waitForScan,
      mark,
      texts: s,
    });

    // 10. Check: the score after, the journal.
    mark("check", "running");
    const end = latest.current;
    const scoreAfter = healthOf(end.report, end.session.ignored, end.session.patchChoices).score;
    const endBook = end.session.book;
    const endPatch = endBook?.patches.find((each) => each.id === patch.id);
    const journal: StepRun = {
      id: `run-${Date.now().toString(36)}`,
      at: Math.floor(Date.now() / 1000),
      patch: patch.id,
      decisions: decisionsDiff(beforeDecisions, endPatch?.decisions ?? beforeDecisions),
      requests,
      scoreBefore: Math.round(scoreBefore),
      scoreAfter: Math.round(scoreAfter),
      undone: false,
    };
    if (endBook !== null) {
      end.session.setBook(withRun(endBook, journal));
    }
    update((before) => ({ ...before, scoreAfter, failed }));
    mark("check", "done");
    setRunning(false);
  };

  const lastRun = (session.book?.runs ?? []).at(-1) ?? null;
  const undo = async (journal: StepRun) => {
    const { session: current, report: now } = latest.current;
    const book = current.book;
    if (book === null) {
      return;
    }
    const { book: back, kept } = undoDecisions(book, journal);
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
    if (resolved.length > 0) {
      await current.api.runActions(resolved, false, current.lang).catch(() => []);
      current.rescan();
    }
    const installed = (journal.requests ?? []).some(
      (request) => request.action.type === "hide-objects",
    );
    setUndone(`${s.undone(kept, without)}${installed ? ` ${s.writeAgainAfterUndo}` : ""}`);
  };

  if (progress === null && lastRun === null) {
    return null;
  }
  return (
    <section className="automatic-run" aria-label={s.automatic}>
      {progress !== null && (
        <div className="automatic-progress">
          <BatchProgress
            done={
              AUTO_STEPS.filter((step) =>
                ["done", "skipped", "left"].includes(progress.states[step]),
              ).length
            }
            total={AUTO_STEPS.length}
            label={w.runProgress(
              AUTO_STEPS.filter((step) =>
                ["done", "skipped", "left"].includes(progress.states[step]),
              ).length,
              AUTO_STEPS.length,
            )}
          />
          {progress.taking !== null && (
            <BatchProgress
              done={progress.taking.done}
              total={progress.taking.total}
              label={
                progress.taking.rules
                  ? w.rulesProgress(progress.taking.done, progress.taking.total)
                  : w.takeProgress(progress.taking.done, progress.taking.total)
              }
            />
          )}
        </div>
      )}
      {progress !== null && (
        <ol className="automatic-steps">
          {AUTO_STEPS.map((step) => (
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
              {progress.lines[step].map((line) => (
                <p key={line} className="aside">
                  {line}
                </p>
              ))}
            </li>
          ))}
        </ol>
      )}
      {progress?.waiting === true && <p role="status">{s.waitingForVortex}</p>}
      {!running && progress !== null && <RunReport progress={progress} onGuided={onGuided} />}
      {!running && lastRun !== null && !lastRun.undone && (
        <Notice
          actions={
            <button type="button" title={s.undoRunHint} onClick={() => void undo(lastRun)}>
              {s.undoRun}
            </button>
          }
        >
          <p>
            {s.lastRun(new Date(lastRun.at * 1000).toLocaleString())}
            {lastRun.scoreBefore != null && lastRun.scoreAfter != null
              ? ` · ${s.score(lastRun.scoreBefore, lastRun.scoreAfter)}`
              : ""}
          </p>
        </Notice>
      )}
      {undone !== null && <p role="status">{undone}</p>}
    </section>
  );
}

/** What the run left for the user, grouped by why, with the way on in Guided. */
function RunReport({ progress, onGuided }: { progress: Progress; onGuided: () => void }) {
  const s = useStepModesTexts();
  const byWhy = new Map<string, LeftItem[]>();
  for (const item of progress.left) {
    byWhy.set(item.why, [...(byWhy.get(item.why) ?? []), item]);
  }
  const total = progress.left.length + (progress.placesLeft > 0 ? 1 : 0);
  const groups: ReactNode[] = [...byWhy.entries()].map(([why, items]) => (
    <li key={why}>
      <strong>{s.leftWhy[why as LeftItem["why"]]}</strong>
      <ul>
        {items.slice(0, 8).map((item) => (
          <li key={item.id}>{item.label}</li>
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
      {progress.failed > 0 && <p>{s.failed(progress.failed)}</p>}
      {total > 0 && (
        <>
          <h4>{s.leftTitle(total)}</h4>
          <ul className="automatic-left">
            {progress.placesLeft > 0 && <li>{s.leftPlaces(progress.placesLeft)}</li>}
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
  texts: s,
}: {
  latest: { current: { session: Session; report: RenderedReport } };
  patchId: string;
  vortex: boolean;
  ask: (planned: { action: Action; undo: Action | null }[]) => Promise<boolean>;
  keep: (request: RunRequest) => void;
  waitForScan: () => Promise<void>;
  mark: (step: AutoStep, state: StepState, ...lines: string[]) => void;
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
  session.setBook(withPatch(book, patch.id, (each) => ({ ...each, written })));
  await sleep(60);
  // Taken back by switching the patch's mod off, where it was not installed before;
  // its id is known only once Vortex installed it, so it is found by name then.
  const undo: Action | null =
    before === "not-installed"
      ? { type: "disable-mod", mod: { id: "", name: patch.name, source: "vortex" } }
      : null;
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
  if (!["installing", "started", "applied"].includes(status)) {
    mark("patch", "done", ...lines);
    return;
  }
  await waitForScan();
  const after = latest.current.report;
  const now = latest.current.session.book?.patches.find((each) => each.id === patchId) ?? patch;
  const state = stateOf(after, now);
  if (state === "switched-off") {
    const mod = patchMod(after, patch.name);
    if (mod !== null) {
      const ref = { id: mod.id, name: mod.name, source: mod.source };
      await ask([
        { action: { type: "enable-mod", mod: ref }, undo: { type: "disable-mod", mod: ref } },
      ]);
      await waitForScan();
    }
  }
  const last = loadLastAction(latest.current.report, now);
  if (last !== null) {
    await ask([{ action: last, undo: undoOf(last) }]);
    lines.push(s.loadedLast);
  }
  mark("patch", "done", ...lines);
}
