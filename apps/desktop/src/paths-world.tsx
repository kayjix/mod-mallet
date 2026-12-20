// "Mallet your world", the module under the Paths page: choose which
// places, how far and how many cores; look at the time it takes; start,
// pause or stop; read what was found in four groups; open a place in the
// view beside the list; keep the good repairs at once or one by one.
//
// Nothing here starts by itself and nothing here writes: a run only reads,
// and a repair is a choice in the patch (`pathworld:<place>`), like the
// paths built or taken back on the other cards.

import { Hammer as HammerIcon, Pause, Play, Square } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useMemo, useState } from "react";
import { useDecisions, useSession } from "./Actions";
import { ActionFailure } from "./action-failure";
import { errorText } from "./action-run";
import type { PathStack, RenderedReport } from "./generated/rendered-report";
import type { SlitCount, WorldCheck, WorldChoice } from "./generated/world-check";
import type {
  PathLocation,
  WorldEstimate,
  WorldPlace,
  WorldProgress,
  WorldResults,
  WorldRunRequest,
} from "./generated/world-module";
import { InfoTip } from "./info-tip";
import {
  changedSince,
  isSilent,
  type MalMemory,
  useMalMemory,
  withAcceptance,
  withoutSilence,
} from "./mal-paths";
import { pathsBetweenTexts } from "./paths-between-texts";
import { type FilterChip, FilterChips } from "./paths-card";
import { MalProposal } from "./paths-mal";
import { usePathsMalTexts } from "./paths-mal-texts";
import { type Cores, useWorldCores } from "./paths-world-cores";
import { WorldCoverageStrip } from "./paths-world-coverage";
import { pathsWorldTexts } from "./paths-world-texts";
import { Icon } from "./ui/icon";
import { Chip, Segmented } from "./ui/kit";
import {
  type AcceptedCheck,
  acceptAll,
  keptWorldChoice,
  laysAnew,
  withWorldChoice,
} from "./world-choice";
import type { WorldDrawn } from "./world-drawn";
import {
  firstGroup,
  fractionOf,
  goodOnes,
  groupPlaces,
  isRunning,
  needsQuestion,
  secondsAsWords,
  WORLD_GROUPS,
  type WorldGroup,
} from "./world-groups";
import "./paths-world.css";

type Scope = "touched" | "area" | "whole";

const IDLE: WorldResults = {
  progress: { phase: "idle", paused: false, done: 0, total: 0, found: 0 },
  places: [],
  failed: 0,
  skipped: 0,
  changed: 0,
  coverage: undefined,
};

/** The places the scan found something at, outside and inside, once each. */
function knownLocations(report: RenderedReport): PathLocation[] {
  const seen = new Set<string>();
  const found: PathLocation[] = [];
  for (const place of [...(report.pathConflicts ?? []), ...(report.pathStacks ?? [])]) {
    const key = JSON.stringify(place.location);
    if (!seen.has(key)) {
      seen.add(key);
      found.push(place.location);
    }
  }
  return found;
}

/**
 * The run the engine keeps outside the page: what it found so far, read
 * again whenever it says it moved on, so that leaving the page and coming
 * back loses nothing.
 */
function useWorldRun(): { results: WorldResults; refresh: () => void; readError: string | null } {
  const { api } = useSession();
  const [results, setResults] = useState<WorldResults>(IDLE);
  // Why the places could not be read, so that the page does not show an empty run as a fact.
  const [readError, setReadError] = useState<string | null>(null);
  const refresh = useCallback(() => {
    void api
      .worldResults()
      .then((found) => {
        setResults(found);
        setReadError(null);
      })
      .catch((error: unknown) => setReadError(errorText(error)));
  }, [api]);
  useEffect(() => {
    refresh();
    let waiting = false;
    const stop = api.onWorldProgress((progress) => {
      // A few hundred events a run: take the places along only when they can have changed.
      setResults((now) => ({ ...now, progress }));
      if (
        progress.phase === "checking" ||
        progress.phase === "finished" ||
        progress.phase === "stopped"
      ) {
        if (!waiting) {
          waiting = true;
          window.setTimeout(() => {
            waiting = false;
            refresh();
          }, 250);
        }
      }
    });
    return stop;
  }, [api, refresh]);
  return { results, refresh, readError };
}

/** The module, in the left column of the Paths page. */
export function WorldModule({
  report,
  around,
  chosen,
  check,
  onChoose,
  onPreview,
  onClose,
}: {
  report: RenderedReport;
  /** The place that is open on the page, for the choice "around here"; null if none. */
  around: PathLocation | null;
  /** The key of the place open in the view, if it is one of the module's. */
  chosen: string | null;
  /** What the run found at the open place, once read. */
  check: WorldCheck | null;
  onChoose: (place: WorldPlace | null) => void;
  /** What Mal tries at the open place, for the view to draw; null to draw it as it is. */
  onPreview: (drawn: WorldDrawn | null) => void;
  onClose: () => void;
}) {
  const { api, lang, game } = useSession();
  const { decisions, setChoices } = useDecisions();
  const w = pathsWorldTexts[lang];
  const t = pathsBetweenTexts[lang];
  const [memory, setMemory] = useMalMemory(game);
  const { results, refresh, readError } = useWorldRun();
  const { progress } = results;
  const running = isRunning(progress);
  const [scope, setScope] = useState<Scope>("touched");
  const [style, setStyle] = useState<"minimal" | "thorough">("minimal");
  const [cores, setCores] = useWorldCores();
  const [confirming, setConfirming] = useState(false);
  const [group, setGroup] = useState<WorldGroup | null>(null);
  const [estimate, setEstimate] = useState<WorldEstimate | null>(null);
  const [changed, setChanged] = useState<number | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  // Pause, resume and stop: a refused one is said, and the state is read again.
  const runControl = (control: Promise<unknown>) => {
    setFailure(null);
    control.then(refresh).catch((error: unknown) => setFailure(errorText(error)));
  };

  const request = useMemo<WorldRunRequest>(
    () => ({
      scope:
        scope === "area" && around !== null
          ? { type: "area", location: around, radius: 3 }
          : scope === "whole"
            ? { type: "whole" }
            : { type: "touched" },
      style,
      cores,
      known: knownLocations(report),
      stacks: (report.pathStacks ?? []) as PathStack[],
    }),
    [scope, style, cores, around, report],
  );
  useEffect(() => {
    let current = true;
    void api
      .worldEstimate(request)
      .then((found) => current && setEstimate(found))
      .catch(() => current && setEstimate(null));
    return () => {
      current = false;
    };
  }, [api, request]);
  // How many places changed since the last run: asked once, cheaply, when no run is going.
  useEffect(() => {
    if (running) {
      return;
    }
    let current = true;
    void api
      .worldChanged()
      .then((count) => current && setChanged(count))
      .catch(() => current && setChanged(null));
    return () => {
      current = false;
    };
  }, [api, running]);

  const words = { seconds: w.seconds, minutes: w.minutes };
  const time = estimate === null ? null : secondsAsWords(estimate.seconds, words);
  const start = () => {
    setConfirming(false);
    setFailure(null);
    void api
      .worldStart(request)
      .then(refresh)
      .catch((error: unknown) => setFailure(errorText(error)));
  };
  const onStart = () => {
    if (needsQuestion(estimate, scope === "whole")) {
      setConfirming(true);
    } else {
      start();
    }
  };

  const groups = useMemo(() => groupPlaces(results.places), [results.places]);
  const active = group !== null && groups[group].length > 0 ? group : firstGroup(groups);
  const good = useMemo(
    () => goodOnes(results.places, decisions.choices, memory),
    [results.places, decisions.choices, memory],
  );
  const keptCount = results.places.filter(
    (place) => keptWorldChoice(decisions.choices, place.location) !== null,
  ).length;
  const repairableKept = groups.repairable.filter(
    (place) => keptWorldChoice(decisions.choices, place.location) !== null,
  ).length;
  const chips: FilterChip<WorldGroup>[] = WORLD_GROUPS.filter(
    (each) => groups[each].length > 0,
  ).map((each) => ({
    id: each,
    label: w.group[each],
    count: groups[each].length,
    hint: w.groupHint[each],
  }));

  const acceptGood = async () => {
    const checks: AcceptedCheck[] = [];
    for (const place of good) {
      checks.push({ place, check: await api.worldPlace(place.key).catch(() => null) });
    }
    const taken = acceptAll(decisions.choices, memory, checks);
    setChoices(taken.choices);
    setMemory(taken.memory);
  };
  const lookAtRest = () => {
    const next =
      results.places.find(
        (place) =>
          place.group === "repairable" &&
          keptWorldChoice(decisions.choices, place.location) === null &&
          !isSilent(memory, place.key),
      ) ??
      results.places.find((place) => keptWorldChoice(decisions.choices, place.location) === null);
    if (next !== undefined) {
      setGroup(next.group);
      onChoose(next);
    }
  };

  const status = statusLine(progress, results, w);
  return (
    <section className="world" aria-label={w.listLabel}>
      <div className="world-head">
        <button type="button" className="small world-back" onClick={onClose}>
          {w.close}
        </button>
        <InfoTip text={w.openHint} />
      </div>
      <div className="world-controls">
        <Control label={w.scopeLabel}>
          <Segmented<Scope>
            small
            label={w.scopeLabel}
            value={scope}
            onChange={setScope}
            items={[
              { id: "touched", label: w.scopeTouched, hint: w.scopeTouchedHint },
              {
                id: "area",
                label: w.scopeArea,
                hint: around === null ? w.scopeAreaNone : w.scopeAreaHint,
                disabled: around === null,
              },
              { id: "whole", label: w.scopeWhole, hint: w.scopeWholeHint },
            ]}
          />
        </Control>
        <Control label={w.styleLabel}>
          <Segmented<"minimal" | "thorough">
            small
            label={w.styleLabel}
            value={style}
            onChange={setStyle}
            items={[
              { id: "minimal", label: w.styleMinimal, hint: w.styleMinimalHint },
              { id: "thorough", label: w.styleThorough, hint: w.styleThoroughHint },
            ]}
          />
        </Control>
        <Control label={w.coresLabel} tip={w.coresHint}>
          <Segmented<Cores>
            small
            label={w.coresLabel}
            value={cores}
            onChange={setCores}
            items={[
              { id: "few", label: w.coresFew(2) },
              { id: "half", label: w.coresHalf },
              { id: "all", label: w.coresAll },
            ]}
          />
        </Control>
      </div>
      <div className="world-run">
        {!running && !confirming && (
          <button type="button" className="primary world-start" onClick={onStart}>
            <Icon of={HammerIcon} />
            {progress.phase === "finished" || progress.phase === "stopped" ? w.startAgain : w.start}
          </button>
        )}
        {confirming && (
          <div className="world-confirm" role="alertdialog" aria-label={w.confirmWhole(time ?? "")}>
            <span>{w.confirmWhole(time ?? "")}</span>
            <button type="button" className="small primary" onClick={start}>
              {w.confirmYes}
            </button>
            <button type="button" className="small quiet" onClick={() => setConfirming(false)}>
              {w.confirmNo}
            </button>
          </div>
        )}
        {running && (
          <div className="world-controls-run">
            {progress.paused ? (
              <button type="button" className="small" onClick={() => runControl(api.worldResume())}>
                <Icon of={Play} />
                {w.resume}
              </button>
            ) : (
              <button type="button" className="small" onClick={() => runControl(api.worldPause())}>
                <Icon of={Pause} />
                {w.pause}
              </button>
            )}
            <button type="button" className="small" onClick={() => runControl(api.worldCancel())}>
              <Icon of={Square} />
              {w.stop}
            </button>
          </div>
        )}
        {!running && estimate !== null && time !== null && (
          <span className="world-estimate">
            {w.estimate(time, estimate.threads, !estimate.known)}
          </span>
        )}
      </div>
      <ActionFailure error={failure ?? readError} lang={lang} row />
      {(running || status !== null) && (
        <div className="world-progress" role="status">
          {running && <progress max={1} value={fractionOf(progress)} aria-label={status ?? ""} />}
          <span>{status}</span>
        </div>
      )}
      {!running && changed !== null && changed > 0 && (
        <p className="world-line">
          {w.changed(changed)} <InfoTip text={w.changedHint} />
        </p>
      )}
      {results.coverage !== undefined && results.coverage.cells > 0 && (
        <WorldCoverageStrip
          coverage={results.coverage}
          failed={results.failed}
          kept={keptCount}
          offered={Math.max(0, groups.repairable.length - repairableKept)}
        />
      )}
      {results.places.length > 0 && (
        <div className="world-results">
          <FilterChips chips={chips} value={active} onChange={setGroup} t={t} />
          {(good.length > 0 || keptCount > 0) && (
            <div className="world-accept">
              {good.length > 0 && (
                <button
                  type="button"
                  className="small primary"
                  title={w.acceptAllHint}
                  onClick={() => void acceptGood()}
                >
                  {w.acceptAll(good.length)}
                </button>
              )}
              <button type="button" className="small" title={w.lookAtRestHint} onClick={lookAtRest}>
                {w.lookAtRest}
              </button>
              {keptCount > 0 && (
                <Chip tone="ok" icon>
                  {w.accepted(keptCount)}
                </Chip>
              )}
            </div>
          )}
          <ul className="paths-list" aria-label={w.group[active]}>
            {groups[active].map((place) => {
              const keptChoice = keptWorldChoice(decisions.choices, place.location);
              return (
                <PlaceRow
                  key={place.key}
                  place={place}
                  open={place.key === chosen}
                  memory={memory}
                  kept={keptChoice !== null}
                  laid={keptChoice === null ? place.relay === true : laysAnew(keptChoice)}
                  report={report}
                  check={place.key === chosen ? check : null}
                  stacks={request.stacks ?? []}
                  onPreview={onPreview}
                  onToggle={() => onChoose(place.key === chosen ? null : place)}
                  onBringBack={() => setMemory(withoutSilence(memory, place.key))}
                />
              );
            })}
          </ul>
        </div>
      )}
    </section>
  );
}

/** What a finished or stopped run says in one line; null before any run. */
function statusLine(
  progress: WorldProgress,
  results: WorldResults,
  w: (typeof pathsWorldTexts)["en"],
): string | null {
  switch (progress.phase) {
    case "reading":
      return w.reading;
    case "looking":
      return progress.paused ? w.paused : w.looking(progress.done, progress.total);
    case "checking":
      return progress.paused ? w.paused : w.checking(progress.done, progress.total);
    case "finished":
      return [
        w.finished(progress.found),
        results.failed > 0 ? w.failed(results.failed) : "",
        results.skipped > 0 ? w.skipped(results.skipped) : "",
      ]
        .filter((part) => part !== "")
        .join(" ");
    case "stopped":
      return w.stopped(progress.found);
    default:
      return null;
  }
}

/** One choice of the run: its name, its switch, and a ⓘ if it needs one. */
function Control({ label, tip, children }: { label: string; tip?: string; children: ReactNode }) {
  return (
    <div className="world-control">
      <span className="world-control-label">
        {label} {tip !== undefined && <InfoTip text={tip} />}
      </span>
      {children}
    </div>
  );
}

/** One place the run found, as a card of the list; it opens in the view beside the list. */
function PlaceRow({
  place,
  open,
  memory,
  kept,
  laid,
  report,
  check,
  stacks,
  onPreview,
  onToggle,
  onBringBack,
}: {
  place: WorldPlace;
  open: boolean;
  memory: MalMemory;
  kept: boolean;
  /** Whether paths are laid anew here: by the choice kept, else by what is offered. */
  laid: boolean;
  report: RenderedReport;
  check: WorldCheck | null;
  stacks: PathStack[];
  onPreview: (drawn: WorldDrawn | null) => void;
  onToggle: () => void;
  onBringBack: () => void;
}) {
  const { lang } = useSession();
  const w = pathsWorldTexts[lang];
  const t = pathsBetweenTexts[lang];
  const m = usePathsMalTexts();
  const silent = isSilent(memory, place.key);
  const protectedPaths = place.protected ?? 0;
  const changedHere = changedSince(memory, place.key, place.fingerprint);
  const refused = place.graftRefusal ?? null;
  // An open card shows its place in the view beside the list; the card itself
  // only grows where there is something to answer or to read.
  const slitsLeft = check?.slits === undefined ? 0 : slitsLeftOf(check.slits);
  const slitsClosed = check?.slits?.closed ?? 0;
  const slitsUnseen = check?.slits?.unseenEdges ?? 0;
  const slitsTold = slitsClosed + slitsLeft + slitsUnseen > 0;
  const hasBody = silent || place.group === "repairable" || slitsTold;
  const parts = [
    place.buried > 0 ? w.buried(place.buried) : null,
    (place.floating ?? 0) > 0 ? w.floating(place.floating ?? 0) : null,
    (place.slits ?? 0) > 0 ? w.slitsClosed(place.slits ?? 0) : null,
    protectedPaths > 0 ? w.protectedPaths(protectedPaths) : null,
    place.displaced ? w.displaced : null,
    place.inside > 0 ? w.inside(place.inside) : null,
    place.notJudged > 0 ? w.notJudged(place.notJudged) : null,
  ].filter((part): part is string => part !== null);
  return (
    <li className="paths-card" data-open={open || undefined}>
      <button type="button" className="paths-row" aria-expanded={open} onClick={onToggle}>
        <span className="paths-row-place">{place.name}</span>
        <span className="paths-row-lost" title={protectedPaths > 0 ? w.protectedHint : undefined}>
          {parts.join(" · ")}
        </span>
        {(kept || silent || laid || refused !== null) && (
          <span className="paths-row-chips">
            {refused !== null && (
              <Chip title={w.graftRefused(t.reasons[refused.type])}>{w.laterBuilt}</Chip>
            )}
            {kept && (
              <Chip tone="ok" icon title={w.keptHint}>
                {w.kept}
              </Chip>
            )}
            {laid && <Chip title={w.laidAnewHint}>{w.laidAnew}</Chip>}
            {silent && <Chip title={m.notHereHint}>{w.malAway}</Chip>}
          </span>
        )}
        {changedHere && <span className="world-quiet">{w.changedHere}</span>}
        <span className="paths-row-chevron" aria-hidden="true" />
      </button>
      {open && hasBody && (
        <div className="paths-card-body world-body">
          {silent && (
            <button type="button" className="small" onClick={onBringBack}>
              {m.undo}
            </button>
          )}
          {check?.slits !== undefined && slitsTold && (
            <span className="world-quiet" title={w.slitsHint(check.slits)}>
              {w.slitsLine(slitsClosed, slitsLeft, slitsUnseen)}
            </span>
          )}
          {place.group === "repairable" &&
            (memory.enabled && !silent ? (
              <MalProposal
                scope={report}
                location={place.location}
                stacks={stacks}
                style={place.relay ? "thorough" : "minimal"}
                onPreview={onPreview}
              />
            ) : (
              <KeepRepair place={place} choice={check?.choice ?? null} />
            ))}
        </div>
      )}
    </li>
  );
}

/** How many holes over roads a check leaves open, for whatever reason. */
function slitsLeftOf(slits: SlitCount): number {
  return slits.leftWide + slits.leftWater + slits.leftDoor + slits.leftAnchor + slits.leftBlocked;
}

/** Keeps the repair of an open place in the patch, or takes it back, for places Mal does not speak about. */
export function KeepRepair({ place, choice }: { place: WorldPlace; choice: WorldChoice | null }) {
  const { lang, game } = useSession();
  const { decisions, setChoices } = useDecisions();
  const [memory, setMemory] = useMalMemory(game);
  const w = pathsWorldTexts[lang];
  const kept = keptWorldChoice(decisions.choices, place.location) !== null;
  if (kept) {
    return (
      <button
        type="button"
        className="small"
        onClick={() => setChoices(withWorldChoice(decisions.choices, place.location, null))}
      >
        {w.takeBack}
      </button>
    );
  }
  if (choice === null) {
    return null;
  }
  return (
    <button
      type="button"
      className="small primary"
      title={w.keepHint}
      onClick={() => {
        setChoices(withWorldChoice(decisions.choices, place.location, choice));
        setMemory(withAcceptance(memory, place.key, choice.fingerprint));
      }}
    >
      {w.keep}
    </button>
  );
}
