// The page of paths between mods (ADR 0093, 0097): a diagnosis. Most
// navigation meshes that one mod replaces for another still work; only the
// places where characters demonstrably lose a door, a bed or a place are
// listed on top, each with what is lost, the mod that causes it and what can
// be done: "Repair" where the check of ADR 0093 says it is safe, else the
// next step. Changed paths that still work and those Mod Mallet repaired
// are folded away below.

import { Check } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { CopyButton, useDecisions, useSession } from "./Actions";
import { objectKey } from "./area-layer";
import { activePatch } from "./book";
import { useCheckedInGame } from "./checked-marks";
import type { Decisions, PatchRef } from "./decisions";
import { useEditTarget } from "./edit-target";
import { dayOf, gameCheckTexts } from "./game-check-texts";
import type { AreaObjects } from "./generated/area-objects";
import type { PathBuildCheck } from "./generated/path-build-check";
import type { PathFixCheck } from "./generated/path-fix-check";
import type {
  LostPlace,
  MapSpot,
  PathConflict,
  PathStack,
  RenderedReport,
} from "./generated/rendered-report";
import type { PathRepairOffer } from "./generated/safe-path-repairs";
import type { PathProof } from "./generated/written-patch";
import { InteriorView } from "./InteriorView";
import { InfoTip } from "./info-tip";
import { useWorldPicture } from "./MapView";
import { MapView3D } from "./MapView3D";
import type { Picked } from "./map-places";
import { useNavmeshProposals } from "./navmesh-automation";
import { patchTexts } from "./patch-texts";
import { buildOffers, pathBuildKey } from "./path-builds";
import { offerDoors, offeredDoor } from "./path-edit-tools";
import {
  checkOf,
  isProven,
  openOffers,
  type PathChecks,
  tickedInAdvance,
  usePathChecks,
  useProof,
  withOffers,
} from "./path-repairs";
import {
  findingsOf,
  isBroken,
  isSetAside,
  isSpokenName,
  lostCounts,
  lostOf,
  type PathDecision,
  pathFixKey,
  pathState,
  readablePlace,
} from "./paths-between";
import { type LostSort, type PathsBetweenTexts, pathsBetweenTexts } from "./paths-between-texts";
import type { PathMarks, PathsOverlay } from "./paths-layer";
import { usePathsMode, withPaths } from "./paths-mode";
import { lostArea } from "./paths-relay";
import { StackCard, stackKey, stackMiddle, stackOverlay } from "./paths-stacked";
import { pathsStackedTexts } from "./paths-stacked-texts";
import {
  buildOf,
  TIER_TONE,
  UnlaidCard,
  unlaidKey,
  unlaidMiddle,
  unlaidOverlay,
} from "./paths-unlaid";
import { pathsUnlaidTexts } from "./paths-unlaid-texts";
import { reachTexts } from "./reach-texts";
import { RelayPaths } from "./relay-paths";
import { Disclosure } from "./ui/disclosure";
import { Icon } from "./ui/icon";
import { Chip, EmptyState, LoadingLine, Notice, PageHeader } from "./ui/kit";
import { ExtraViewTools } from "./view-tool-control";
import "./paths-between.css";

/** Nothing left out in the view: the page is about paths. */
const NO_KEYS = new Set<string>();

/** How far from the place the camera comes, in cells. */
const CLOSE = 0.9;

/** Where this page remembers the paths mode: on unless switched off here. */
const PATHS_MODE = { name: "mod-mallet.paths-page.paths-mode", on: true };

/** The ring around a lost place: Okabe–Ito yellow, seen on paths of any colour. */
const LOST_RING: [number, number, number, number] = [0.94, 0.89, 0.26, 1];

/** The page, opened at a mesh or at the first mesh of a finding if `start` names one. */
export function PathsView({ report, start }: { report: RenderedReport; start: string | null }) {
  const { lang, ignored } = useSession();
  const { decisions } = useDecisions();
  const t = pathsBetweenTexts[lang];
  const checkedDays = useCheckedInGame(report);
  const checkedTitle = (key: string): string | null => {
    const day = checkedDays.get(key);
    return day === undefined ? null : gameCheckTexts[lang].checkedBadge(dayOf(day, lang));
  };
  const conflicts = useMemo(
    () => (report.pathConflicts ?? []).filter((conflict) => !isSetAside(conflict, ignored)),
    [report, ignored],
  );
  const stacks = useMemo(
    () => (report.pathStacks ?? []).filter((stack) => !ignored.has(stack.finding)),
    [report, ignored],
  );
  const unlaid = useMemo(
    () => (report.unlaidPaths ?? []).filter((place) => !ignored.has(place.finding)),
    [report, ignored],
  );
  const groups = useMemo(() => {
    const broken: PathConflict[] = [];
    const works: PathConflict[] = [];
    const repaired: PathConflict[] = [];
    const unchecked: PathConflict[] = [];
    for (const conflict of conflicts) {
      const state = pathState(conflict).type;
      if (isBroken(conflict)) {
        broken.push(conflict);
      } else if (state === "works") {
        works.push(conflict);
      } else if (state === "repaired") {
        repaired.push(conflict);
      } else {
        unchecked.push(conflict);
      }
    }
    return { broken, works, repaired, unchecked };
  }, [conflicts]);
  // A mesh by its name, else the first place of a finding: the one it is
  // named after first, else any it belongs to, broken ones first.
  const named =
    conflicts.find(
      (conflict) =>
        conflict.navmesh.toLowerCase() === start?.toLowerCase() || conflict.finding === start,
    ) ??
    conflicts.find((conflict) => start !== null && findingsOf(conflict).includes(start)) ??
    null;
  // A finding about paths laid over each other opens its first place.
  const firstStack =
    named === null && start !== null
      ? (stacks.find((stack) => stack.finding === start) ?? null)
      : null;
  // So does a finding about things placed without paths.
  const firstUnlaid =
    named === null && firstStack === null && start !== null
      ? (unlaid.find((place) => place.finding === start) ?? null)
      : null;
  const first =
    named ?? (firstStack === null && firstUnlaid === null ? (groups.broken[0] ?? null) : null);
  const firstMesh =
    first?.navmesh ??
    (firstStack !== null
      ? stackKey(firstStack)
      : firstUnlaid !== null
        ? unlaidKey(firstUnlaid)
        : null);
  const [chosen, setChosen] = useState<string | null>(firstMesh);
  // Opened again at another mesh or finding: show that one.
  useEffect(() => {
    if (start !== null && firstMesh !== null) {
      setChosen(firstMesh);
    }
  }, [start, firstMesh]);
  const shown = conflicts.find((conflict) => conflict.navmesh === chosen) ?? null;
  const shownStack = stacks.find((stack) => stackKey(stack) === chosen) ?? null;
  const s = pathsStackedTexts[lang];
  const shownUnlaid = unlaid.find((place) => unlaidKey(place) === chosen) ?? null;
  const u = pathsUnlaidTexts[lang];
  // What building paths for the open place without paths would do (ADR 0118).
  const [built, setBuilt] = useState<{ key: string; check: PathBuildCheck } | null>(null);
  const onBuilt = useCallback(
    (key: string, check: PathBuildCheck | null) => setBuilt(check === null ? null : { key, check }),
    [],
  );
  // What the repair of the open card would change, drawn in the view beside the list.
  const [checked, setChecked] = useState<{ mesh: string; check: PathFixCheck } | null>(null);
  // What the full check said of each place opened since this scan: its
  // chip then says so instead of what the scan guessed.
  const [verdicts, setVerdicts] = useState<{
    report: RenderedReport;
    repairable: Map<string, boolean>;
  }>(() => ({ report, repairable: new Map() }));
  const opened = verdicts.report === report ? verdicts.repairable : null;
  // The full check of every broken place, run in the background after the scan.
  const background = usePathChecks(report);
  const verdictOf = (navmesh: string): boolean | undefined => {
    const known = checkOf(background, navmesh);
    return known === undefined ? opened?.get(navmesh) : known.fix.type !== "refused";
  };
  const onCheck = useCallback(
    (mesh: string, check: PathFixCheck | null) => {
      setChecked(check === null ? null : { mesh, check });
      if (check !== null) {
        setVerdicts((known) => {
          const next = new Map(known.report === report ? known.repairable : []);
          next.set(mesh, check.fix != null && check.fix.type !== "refused");
          return { report, repairable: next };
        });
      }
    },
    [report],
  );
  const check = shown !== null && checked?.mesh === shown.navmesh ? checked.check : null;
  const shownGroup = (list: PathConflict[]) =>
    shown !== null && list.some((conflict) => conflict.navmesh === shown.navmesh);

  if (conflicts.length === 0 && stacks.length === 0 && unlaid.length === 0) {
    return <EmptyState>{t.empty}</EmptyState>;
  }
  const row = (conflict: PathConflict, quiet: boolean) => (
    <ConflictCard
      key={conflict.navmesh}
      report={report}
      conflict={conflict}
      quiet={quiet}
      open={conflict.navmesh === chosen}
      decision={decisions.pathDecision(conflict.navmesh)}
      checkedTitle={checkedTitle(pathFixKey(conflict.navmesh))}
      verdict={verdictOf(conflict.navmesh)}
      known={checkOf(background, conflict.navmesh)}
      onToggle={() => setChosen(conflict.navmesh === chosen ? null : conflict.navmesh)}
      onCheck={onCheck}
      t={t}
    />
  );
  const folded = (heading: string, list: PathConflict[], hint: string | null): ReactNode =>
    list.length === 0 ? null : (
      <Disclosure
        className="paths-fold"
        title={heading}
        hint={hint ?? undefined}
        defaultOpen={shownGroup(list)}
      >
        <ul className="paths-list">{list.map((conflict) => row(conflict, true))}</ul>
      </Disclosure>
    );

  return (
    <section className="paths-page">
      <PageHeader
        status={[
          ...(conflicts.length > 0
            ? [t.status(groups.broken.length, groups.works.length, groups.repaired.length)]
            : []),
          ...(stacks.length > 0 ? [s.status(stacks.length)] : []),
          ...(unlaid.length > 0 ? [u.status(unlaid.length)] : []),
        ].join(" · ")}
      />
      <div className="paths-columns">
        <nav className="paths-lists" aria-label={t.listLabel}>
          {(groups.broken.length > 0 || unlaid.length > 0) && (
            <RepairAllSafe
              report={report}
              checks={background}
              onOpen={(navmesh) => setChosen(navmesh)}
              onOpenBuild={(key) => {
                const place = unlaid.find((known) => pathBuildKey(buildOf(known)) === key);
                if (place !== undefined) {
                  setChosen(unlaidKey(place));
                }
              }}
              t={t}
            />
          )}
          {conflicts.length === 0 ? null : groups.broken.length === 0 ? (
            <Notice tone="ok">
              <p>{t.noneBroken}</p>
            </Notice>
          ) : (
            <section className="paths-group">
              <h2 className="paths-group-head">{t.brokenHeading(groups.broken.length)}</h2>
              <ul className="paths-list">
                {groups.broken.map((conflict) => row(conflict, false))}
              </ul>
            </section>
          )}
          {stacks.length > 0 && (
            <section className="paths-group">
              <h2 className="paths-group-head">
                {s.heading(stacks.length)}
                <InfoTip text={s.hint} />
              </h2>
              <ul className="paths-list">
                {stacks.map((stack) => {
                  const key = stackKey(stack);
                  return (
                    <StackCard
                      key={key}
                      report={report}
                      stack={stack}
                      open={key === chosen}
                      onToggle={() => setChosen(key === chosen ? null : key)}
                      t={t}
                    />
                  );
                })}
              </ul>
            </section>
          )}
          {unlaid.length > 0 && (
            <section className="paths-group">
              <h2 className="paths-group-head">
                {u.heading(unlaid.length)}
                <InfoTip text={u.hint} />
              </h2>
              <ul className="paths-list">
                {unlaid.map((place) => {
                  const key = unlaidKey(place);
                  return (
                    <UnlaidCard
                      key={key}
                      report={report}
                      place={place}
                      open={key === chosen}
                      onToggle={() => setChosen(key === chosen ? null : key)}
                      onCheck={onBuilt}
                      t={t}
                    />
                  );
                })}
              </ul>
            </section>
          )}
          {folded(t.repairedHeading(groups.repaired.length), groups.repaired, null)}
          {folded(t.uncheckedHeading(groups.unchecked.length), groups.unchecked, null)}
          {folded(t.worksHeading(groups.works.length), groups.works, t.worksHint)}
        </nav>
        {shown !== null ? (
          <PathsStage
            key={shown.navmesh}
            report={report}
            location={shown.location}
            finding={shown.finding}
            lost={lostOf(shown)}
            check={check}
            decision={decisions.pathDecision(shown.navmesh)}
            navmesh={shown.navmesh}
            stack={null}
            drawn={null}
            t={t}
          />
        ) : shownStack !== null ? (
          <PathsStage
            key={stackKey(shownStack)}
            report={report}
            location={shownStack.location}
            finding={shownStack.finding}
            lost={[]}
            check={null}
            decision={undefined}
            navmesh={null}
            stack={shownStack}
            drawn={null}
            t={t}
          />
        ) : shownUnlaid !== null ? (
          <PathsStage
            key={unlaidKey(shownUnlaid)}
            report={report}
            location={shownUnlaid.location}
            finding={shownUnlaid.finding}
            lost={[]}
            check={null}
            decision={undefined}
            navmesh={null}
            stack={null}
            drawn={(() => {
              const check = built?.key === unlaidKey(shownUnlaid) ? built.check : null;
              const after = check !== null && check.refusal == null;
              return {
                overlay: unlaidOverlay(shownUnlaid, check),
                centre: unlaidMiddle(shownUnlaid),
                legend: after ? (
                  <>
                    <span data-colour="removed">{u.legendRemoved}</span>
                    <span data-colour="added">{u.legendAdded}</span>
                  </>
                ) : (
                  <span data-colour="removed">{u.legendBlocked(shownUnlaid.plugin)}</span>
                ),
              };
            })()}
            t={t}
          />
        ) : (
          <p className="aside paths-pick">{t.pick}</p>
        )}
      </div>
    </section>
  );
}

/**
 * One mesh in the list, as a card: the header stays as the tile (where, what
 * is lost, who causes it, where it stands) and opens the details below it.
 */
function ConflictCard({
  report,
  conflict,
  quiet,
  open,
  decision,
  checkedTitle,
  verdict,
  known,
  onToggle,
  onCheck,
  t,
}: {
  report: RenderedReport;
  conflict: PathConflict;
  quiet: boolean;
  open: boolean;
  decision: PathDecision | undefined;
  /** What says the repair was found fine in the game, if it was. */
  checkedTitle: string | null;
  /** Whether the full check, once it ran for this place, offers a repair. */
  verdict: boolean | undefined;
  /** The full check the background check made of this place, if it did. */
  known: PathFixCheck | undefined;
  onToggle: () => void;
  onCheck: (mesh: string, check: PathFixCheck | null) => void;
  t: PathsBetweenTexts;
}) {
  const place = readablePlace(report, conflict);
  const state = pathState(conflict);
  const loser = state.type === "broken" ? state.loser : (conflict.losers[0] ?? "");
  const lost = t.lostLine(lostCounts(lostOf(conflict)), conflict.doorsCutOff);
  const bodyId = useId();
  const card = useRef<HTMLLIElement>(null);
  // A card the user opens comes into sight; one that starts open does not move the list.
  const byClick = useRef(false);
  useEffect(() => {
    if (open && byClick.current) {
      card.current?.scrollIntoView({ block: "nearest" });
    }
    byClick.current = false;
  }, [open]);
  return (
    <li ref={card} className="paths-card" data-open={open || undefined}>
      <button
        type="button"
        className="paths-row"
        data-quiet={quiet || undefined}
        aria-expanded={open}
        aria-controls={open ? bodyId : undefined}
        onClick={() => {
          byClick.current = true;
          onToggle();
        }}
      >
        <span className="paths-row-place">
          {place.near ? t.near(place.name) : place.name}
          {place.aside !== null && <span className="paths-row-aside"> · {place.aside}</span>}
        </span>
        {!quiet && lost !== "" && <span className="paths-row-lost">{lost}</span>}
        <span className="paths-row-who">{t.over(conflict.winner, loser)}</span>
        {checkedTitle !== null && (
          <span className="work-checked" title={checkedTitle}>
            <Icon of={Check} />
          </span>
        )}
        {!quiet && (
          <span className="paths-row-chips">
            {decision?.type === "repair" ? (
              <Chip tone="ok" icon>
                {t.chosenRepair}
              </Chip>
            ) : decision?.type === "leave" ? (
              <Chip>{t.chosenLeave}</Chip>
            ) : verdict === true ? (
              <Chip tone="ok" title={t.chipSuggestedHint}>
                {t.chipSuggested}
              </Chip>
            ) : verdict === undefined && conflict.repairable ? (
              <Chip title={t.chipMaybeHint}>{t.chipMaybe}</Chip>
            ) : (
              <Chip tone="warning">{t.chipPatch}</Chip>
            )}
          </span>
        )}
        {state.type === "repaired" && (
          <span className="paths-row-chips">
            {state.checked && (state.lost ?? []).length === 0 ? (
              <Chip tone="ok" icon title={t.chipRepairedHint}>
                {t.chipRepaired}
              </Chip>
            ) : state.checked ? (
              <Chip tone="warning">{t.chipRepairedPart}</Chip>
            ) : (
              <Chip title={t.repairedUnchecked}>{t.chipRepairedUnproven}</Chip>
            )}
          </span>
        )}
        <span className="paths-row-chevron" aria-hidden="true" />
      </button>
      {open && (
        <div className="paths-card-body" id={bodyId}>
          <ConflictDetail conflict={conflict} known={known} onCheck={onCheck} t={t} />
        </div>
      )}
    </li>
  );
}

/** One lost place in words, with how many alike. */
interface LostLine {
  key: string;
  text: string;
}

/** The lost places in words, alike ones counted together. */
function lostLines(lost: LostPlace[], t: PathsBetweenTexts): LostLine[] {
  const lines = new Map<string, { how: LostPlace["how"]; what: string; count: number }>();
  for (const place of lost) {
    const sort: LostSort =
      place.destination.kind === "door"
        ? "door"
        : place.destination.kind === "furniture"
          ? "furniture"
          : "spot";
    const name = place.destination.name;
    const what = isSpokenName(name) ? t.quoted(name) : t.someThing[sort];
    const key = `${place.how}|${what}`;
    const known = lines.get(key);
    if (known === undefined) {
      lines.set(key, { how: place.how, what, count: 1 });
    } else {
      known.count += 1;
    }
  }
  return [...lines.entries()].map(([key, line]) => ({
    key,
    text: t.lostItem(line.how, line.what, line.count),
  }));
}

/** What is lost at one mesh, why, and what can be done: the body of its card. */
function ConflictDetail({
  conflict,
  known,
  onCheck,
  t,
}: {
  conflict: PathConflict;
  known: PathFixCheck | undefined;
  onCheck: (mesh: string, check: PathFixCheck | null) => void;
  t: PathsBetweenTexts;
}) {
  const state = pathState(conflict);
  const broken = isBroken(conflict);
  const lost = lostOf(conflict);
  const loser = state.type === "broken" ? state.loser : (conflict.losers.at(-1) ?? "");
  const mesh = conflict.navmesh;
  const checked = useCallback(
    (check: PathFixCheck | null) => onCheck(mesh, check),
    [onCheck, mesh],
  );
  const console =
    conflict.location.type === "exterior"
      ? `cow ${conflict.location.world} ${conflict.location.x} ${conflict.location.y}`
      : `coc ${conflict.location.cell}`;

  let body: ReactNode;
  if (state.type === "works") {
    body = (
      <p>
        {t.worksPanel(conflict.winner, loser)} {t.nothingToDo}
      </p>
    );
  } else if (state.type === "repaired") {
    const still = lostLines(state.lost ?? [], t);
    body = (
      <>
        <p>{t.repairedPanel(state.plugin, loser)}</p>
        {!state.checked ? (
          <p className="aside">{t.repairedUnchecked}</p>
        ) : still.length === 0 ? (
          <p>
            {t.repairedProven} {t.nothingToDo}
          </p>
        ) : (
          <>
            <p>{t.repairedStill}</p>
            <ul className="paths-lost">
              {still.map((line) => (
                <li key={line.key}>{line.text}</li>
              ))}
            </ul>
          </>
        )}
      </>
    );
  } else if (!broken) {
    body = <p>{t.uncheckedPanel}</p>;
  } else {
    const lines = lostLines(lost, t);
    body = (
      <>
        {lines.length > 0 ? (
          <ul className="paths-lost">
            {lines.map((line) => (
              <li key={line.key}>{line.text}</li>
            ))}
          </ul>
        ) : (
          <p className="paths-doors-now">{t.nowDoors(conflict.doorsCutOff, loser)}</p>
        )}
        <p>{t.cause(conflict.winner, loser)}</p>
        <WhatToDo
          conflict={conflict}
          known={known}
          loser={loser}
          lost={lost}
          onCheck={checked}
          t={t}
        />
      </>
    );
  }

  return (
    <div className="paths-info">
      {body}
      <div className="console">
        <span className="aside">{t.inGame}</span> <code className="command">{console}</code>
        <CopyButton text={console} />
      </div>
    </div>
  );
}

/**
 * What can be done about a broken mesh: the repair where the check says it
 * is safe, else the next step. No "Repair" where nothing can be repaired.
 */
function WhatToDo({
  conflict,
  known,
  loser,
  lost,
  onCheck,
  t,
}: {
  conflict: PathConflict;
  /** The full check the background check made, used instead of checking again. */
  known: PathFixCheck | undefined;
  loser: string;
  lost: LostPlace[];
  onCheck: (check: PathFixCheck | null) => void;
  t: PathsBetweenTexts;
}) {
  const [, setEditTarget] = useEditTarget();
  const { api } = useSession();
  const { decisions, setChoices } = useDecisions();
  const [check, setCheck] = useState<PathFixCheck | null | "working" | "none">(
    known ?? (conflict.repairable ? "working" : "none"),
  );
  useEffect(() => {
    if (known !== undefined) {
      setCheck(known);
      onCheck(known);
      return;
    }
    if (!conflict.repairable) {
      return;
    }
    let current = true;
    setCheck("working");
    api
      .pathFix(conflict.navmesh, conflict.location)
      .then((found) => {
        if (current) {
          setCheck(found);
          onCheck(found);
        }
      })
      .catch(() => {
        if (current) {
          setCheck(null);
        }
      });
    return () => {
      current = false;
    };
  }, [api, conflict.navmesh, conflict.location, conflict.repairable, known, onCheck]);

  const decision = decisions.pathDecision(conflict.navmesh);
  const decide = (next: PathDecision | null) =>
    setChoices(decisions.decidePath(conflict.navmesh, next));
  if (decision?.type === "repair") {
    return (
      <RepairChosen
        navmesh={conflict.navmesh}
        shown={typeof check === "object" && check !== null}
        onUndecide={() => decide(null)}
        t={t}
      />
    );
  }
  if (decision !== undefined) {
    return (
      <div className="paths-decide">
        <p className="aside">{t.decidedLeave}</p>
        <button type="button" className="small quiet" onClick={() => decide(null)}>
          {t.undecide}
        </button>
      </div>
    );
  }
  if (check === "working") {
    return <LoadingLine text={t.checking} />;
  }
  const found = typeof check === "object" ? check : null;
  const fix = found?.fix ?? null;
  if (found !== null && fix !== null && fix.type !== "refused") {
    return (
      <>
        <Notice tone="info">
          <p className="paths-suggested">{t.suggested}</p>
          <p>
            {fix.type === "take-back" && t.takeBack(fix.loser, found.winner)}
            {fix.type === "graft" && t.graft(fix.loser, found.winner)}
            {fix.type === "doors" && t.doors(fix.doors.length, fix.loser, found.winner)}
            {fix.type === "take-back" &&
              fix.doorsKeptOut.length > 0 &&
              ` ${t.keptOut(fix.doorsKeptOut.length, found.winner)}`}
          </p>
          {fix.type === "graft" && (
            <p>
              {t.graftDetails(fix.triangles, fix.restored, fix.doors.length)}
              {fix.leftOut > 0 && ` ${t.graftLeftOut(fix.leftOut, fix.loser)}`}
              {fix.neighbours > 0 && ` ${t.graftNeighbours(fix.neighbours)}`}
            </p>
          )}
          {fix.type === "doors" && (fix.moved ?? 0) > 0 && <p>{t.doorsMoved(fix.moved ?? 0)}</p>}
          {fix.type !== "graft" && (found.restores ?? []).length > 0 && (
            <p>{t.restoresLine((found.restores ?? []).length, lost.length)}</p>
          )}
          <Consequences check={found} loser={fix.loser} t={t} />
        </Notice>
        <div className="paths-decide">
          <button
            type="button"
            className="primary"
            onClick={() =>
              decide({
                type: "repair",
                choice: {
                  navmesh: conflict.navmesh,
                  location: conflict.location,
                  loser: fix.loser,
                },
              })
            }
          >
            {t.repair}
          </button>
          <button type="button" onClick={() => decide({ type: "leave" })}>
            {t.leave}
          </button>
        </div>
      </>
    );
  }
  // Mended by hand (ADR 0098): the view below picks pieces of path, and the
  // doors lost are offered to the tools that attach a door or lead to one.
  const fixByHand = () => {
    offerDoors(
      conflict.location,
      lost
        .filter((place) => place.destination.kind === "door")
        .map((place) => offeredDoor(place.destination)),
    );
    setEditTarget("paths");
    document.querySelector(".paths-stage")?.scrollIntoView({ block: "nearest" });
  };
  // Nothing Mod Mallet repairs safely: the next step, and no "Repair".
  const reason = fix !== null && fix.type === "refused" ? fix.reason : null;
  return (
    <>
      <ul className="paths-next">
        {reason !== null && (
          <li>
            {t.notRepaired} {t.reasons[reason.type]}{" "}
            {reason.type === "independent" && t.independent(reason.losers)}
            {reason.type === "links-would-break" && t.links(reason.count)}
            {reason.type === "would-lose" && t.lose(reason.count)}
          </li>
        )}
        {check === null && <li>{t.failed}</li>}
        <li>{t.nextPatch(conflict.winner, loser)}</li>
        <li className="aside">{t.nextLater}</li>
      </ul>
      <RelayPaths area={lostArea(conflict.location, lost)} />
      <div className="paths-decide">
        <button type="button" className="small primary" onClick={fixByHand}>
          {t.fixByHand}
        </button>
        <button type="button" className="small quiet" onClick={() => decide({ type: "leave" })}>
          {t.leave}
        </button>
      </div>
    </>
  );
}

/**
 * A repair chosen: where it is kept, that the game gets it only once the
 * patch is written and installed, and the way to the patch page.
 */
export function RepairChosen({
  navmesh,
  shown,
  onUndecide,
  t,
}: {
  navmesh: string;
  shown: boolean;
  onUndecide: () => void;
  t: PathsBetweenTexts;
}) {
  const { openPatch, lang } = useSession();
  const { decisions } = useDecisions();
  // The patch that holds the repair: of the patches that count, the last
  // one that chooses it, which is not always the one being edited.
  const patch = keptIn(decisions, navmesh);
  const name = patch?.name ?? null;
  const foreign = patch?.foreign ?? false;
  // What reading the written patch back showed, once it was written here.
  const proof = useProof(navmesh);
  return (
    <Notice
      tone="ok"
      className="paths-chosen"
      actions={
        <>
          {patch !== undefined && !foreign && (
            <button
              type="button"
              className="small primary"
              title={t.writePatchHint}
              onClick={() =>
                openPatch({
                  patch: patch.id,
                  entry: pathFixKey(navmesh),
                  label: patchTexts[lang].patchLabel(patch.name),
                })
              }
            >
              {t.writePatch}
            </button>
          )}
          <button type="button" className="small quiet" onClick={onUndecide}>
            {t.undecide}
          </button>
        </>
      }
    >
      <p>
        <strong>
          {foreign ? t.repairKeptForeign(name ?? "") : t.repairKept(name, patch?.edited !== false)}
        </strong>
      </p>
      <p>{foreign ? t.repairForeignNotYet : t.repairNotYet}</p>
      {proof !== undefined && (
        <p className={isProven(proof) ? undefined : "aside"}>{proofLine(proof, t)}</p>
      )}
      {shown && <p className="aside">{t.repairShown}</p>}
    </Notice>
  );
}

/**
 * The patch a repair of `navmesh` is kept in: of the patches that count,
 * the last one that chooses it, with whether somebody else made it.
 * Undefined without a book.
 */
function keptIn(decisions: Decisions, navmesh: string): PatchRef | undefined {
  return decisions.patchesOf(pathFixKey(navmesh)).at(-1);
}

/** What the repair changes for doors and the places characters walk to. */
function Consequences({
  check,
  loser,
  t,
}: {
  check: PathFixCheck;
  loser: string;
  t: PathsBetweenTexts;
}) {
  const { lang } = useSession();
  const r = reachTexts[lang];
  return (
    <ul className="paths-consequences">
      {check.doors.map((door) => {
        const name = door.name ? t.quoted(door.name) : t.aDoor;
        return (
          <li key={`${door.door.plugin}:${door.door.localId}`} data-good={door.through}>
            {door.through ? t.doorThrough(name) : t.doorStill(name)}
          </li>
        );
      })}
      {check.reach.map((change) => {
        const what = r.what(change.destination);
        const text =
          change.outcome === "gone"
            ? t.gone(what, loser)
            : change.outcome === "cut-off"
              ? r.cutOff(what)
              : r.longer(
                  what,
                  change.from === null || change.from === undefined ? "" : r.what(change.from),
                  change.before?.metres ?? 0,
                  change.after?.metres ?? null,
                );
        return (
          <li
            key={`${change.destination.object.plugin}:${change.destination.object.localId}`}
            data-good="false"
          >
            {text}
          </li>
        );
      })}
      {check.reach.length === 0 && <li data-good="true">{t.nothingElse}</li>}
    </ul>
  );
}

/** How long the word that a repair is kept stays beside the view, in milliseconds. */
const TOAST_MS = 6000;

/**
 * Whether to say briefly beside the view that the repair is kept: from the
 * moment `chosen` turns on, for {@link TOAST_MS}; not for a repair chosen
 * before the view opened.
 */
function useChosenToast(chosen: boolean): boolean {
  const [shown, setShown] = useState(false);
  const before = useRef(chosen);
  useEffect(() => {
    const was = before.current;
    before.current = chosen;
    if (chosen !== was) {
      setShown(chosen);
    }
  }, [chosen]);
  useEffect(() => {
    if (!shown) {
      return;
    }
    const timer = window.setTimeout(() => setShown(false), TOAST_MS);
    return () => window.clearTimeout(timer);
  }, [shown]);
  return shown;
}

/**
 * The place in 3D, in the paths mode, with the lost places lit up, ringed
 * and, outside, pinned, and the repair drawn over it once checked. Objects
 * are named only where they are lost, unless the names are switched on.
 */
function PathsStage({
  report,
  location,
  finding,
  lost,
  check,
  decision,
  navmesh,
  stack,
  drawn,
  t,
}: {
  report: RenderedReport;
  location: PathConflict["location"];
  finding: string;
  lost: LostPlace[];
  check: PathFixCheck | null;
  decision: PathDecision | undefined;
  /** The mesh whose repair is drawn; null for paths laid over each other. */
  navmesh: string | null;
  /** A place where paths lie over each other: both sides drawn instead of a repair. */
  stack: PathStack | null;
  /** Something else to draw instead of a repair (things placed without paths, ADR 0118). */
  drawn: {
    overlay: PathsOverlay;
    centre: [number, number, number] | null;
    legend: ReactNode;
  } | null;
  t: PathsBetweenTexts;
}) {
  const { lang } = useSession();
  const s = pathsStackedTexts[lang];
  const [area, setArea] = useState<AreaObjects | null>(null);
  const onArea = useCallback((next: AreaObjects | null) => setArea(next), []);
  const { decisions } = useDecisions();
  const chosen = decision?.type === "repair";
  const toast = useChosenToast(chosen);
  const interior = location.type === "interior";
  const pathsMode = usePathsMode({
    area,
    interior,
    hidden: decisions.hiddenObjects,
    spots: [],
    remember: PATHS_MODE,
    mesh: true,
  });
  const fix = check?.fix ?? null;
  const repair = useMemo<PathsOverlay | null>(
    () =>
      drawn !== null
        ? drawn.overlay
        : stack !== null
          ? stackOverlay(stack)
          : // Accepted as it is: the repair offered is no longer drawn.
            check === null || fix === null || fix.type === "refused" || decision?.type === "leave"
            ? null
            : { removed: check.removed, added: check.added },
    [check, fix, decision, stack, drawn],
  );
  const rings = useMemo<PathMarks | null>(
    () =>
      lost.length === 0
        ? null
        : {
            points: new Float32Array(lost.flatMap((place) => place.destination.position)),
            colour: LOST_RING,
            shape: "ring",
            size: 26,
          },
    [lost],
  );
  const paths = useMemo(() => {
    const drawn = withPaths(pathsMode.overlay, repair);
    if (rings === null) {
      return drawn;
    }
    return {
      removed: drawn?.removed ?? [],
      added: drawn?.added ?? [],
      groups: drawn?.groups,
      marks: [...(drawn?.marks ?? []), rings],
    };
  }, [pathsMode.overlay, repair, rings]);
  const focus = useMemo(
    () =>
      new Set(
        lost.map((place) =>
          objectKey(place.destination.object.plugin, place.destination.object.localId),
        ),
      ),
    [lost],
  );
  const centre = useMemo<[number, number, number] | null>(() => {
    const first = lost[0]?.destination.position;
    if (first !== undefined) {
      return [first[0], first[1], first[2]];
    }
    if (drawn !== null) {
      return drawn.centre;
    }
    return stack === null ? middleOf(check) : stackMiddle(stack);
  }, [lost, check, stack, drawn]);
  const worldName = location.type === "exterior" ? location.world : undefined;
  const world = report.map.worlds.find(
    (candidate) =>
      candidate.name === worldName ||
      (worldName !== undefined && (candidate.children ?? []).includes(worldName)),
  );
  const picture = useWorldPicture(world?.terrain ? world.name : undefined);
  const spotOf = useCallback(
    (position: [number, number, number] | null): MapSpot => ({
      console: "",
      finding,
      location:
        location.type === "exterior"
          ? { type: "exterior", world: location.world, x: location.x, y: location.y }
          : { type: "interior", cell: location.cell },
      objects: "",
      position,
    }),
    [finding, location],
  );
  const spot = useMemo(() => spotOf(centre), [spotOf, centre]);
  // A pin on every lost place outside, as the map pins collisions.
  const pins = useMemo(
    () =>
      lost.map((place) => {
        const [x, y, z] = place.destination.position;
        return spotOf([x, y, z]);
      }),
    [lost, spotOf],
  );
  const picked = useMemo<Picked>(() => ({ type: "spot", spot }), [spot]);
  const [hover, setHover] = useState<Picked | null>(null);
  const patchName = navmesh === null ? null : (keptIn(decisions, navmesh)?.name ?? null);
  const legendShown = (
    <>
      {toast && (
        <p className="paths-toast" role="status">
          {t.repairToast(patchName)}
        </p>
      )}
      {(repair !== null || rings !== null) && (
        <p className="paths-legend">
          {chosen && repair !== null && (
            <strong className="paths-legend-chosen">{t.legendChosen}</strong>
          )}
          {rings !== null && <span data-colour="lost">{t.legendLost}</span>}
          {drawn?.legend}
          {stack !== null && (
            <>
              <span data-colour="added">{s.legendFirst(stack.first)}</span>
              <span data-colour="removed">{s.legendSecond(stack.second, stack.game)}</span>
            </>
          )}
          {repair !== null && fix !== null && fix.type === "doors" && (
            <span data-colour="added">{t.legendDoors}</span>
          )}
          {repair !== null &&
            fix !== null &&
            (fix.type === "take-back" || fix.type === "graft") && (
              <>
                <span data-colour="removed">{t.legendRemoved(check?.winner ?? "")}</span>
                <span data-colour="added">{t.legendAdded(fix.loser)}</span>
              </>
            )}
        </p>
      )}
      {pathsMode.legend}
    </>
  );
  const tools = <>{pathsMode.tool}</>;

  if (location.type === "interior") {
    return (
      <div className="paths-stage">
        <ExtraViewTools
          tools={[pathsMode.spec]}
          paths={{ paths: pathsMode.paths, show: pathsMode.show }}
        >
          <InteriorView
            key={location.cell}
            cell={location.cell}
            centre={centre}
            focus={focus}
            hidden={NO_KEYS}
            plain={false}
            onArea={onArea}
            tools={pathsMode.tool}
            paths={paths}
          >
            {legendShown}
          </InteriorView>
        </ExtraViewTools>
      </div>
    );
  }
  if (world === undefined || !world.terrain) {
    return null;
  }
  return (
    <div className="paths-stage">
      <ExtraViewTools
        tools={[pathsMode.spec]}
        paths={{ paths: pathsMode.paths, show: pathsMode.show }}
      >
        <MapView3D
          key={world.name}
          world={world}
          terrain={world.terrain}
          picture={picture}
          owner={-1}
          showCells={false}
          markers={[]}
          spots={pins}
          picked={picked}
          hover={hover}
          onPick={() => undefined}
          onHover={setHover}
          spotDistance={CLOSE}
          plain={false}
          focus={focus}
          onArea={onArea}
          tools={tools}
          paths={paths}
        >
          {legendShown}
        </MapView3D>
      </ExtraViewTools>
    </div>
  );
}

/** The middle of what the repair changes, to look at; null before the check. */
function middleOf(check: PathFixCheck | null): [number, number, number] | null {
  const corners = [...(check?.removed ?? []), ...(check?.added ?? [])].flat();
  if (corners.length === 0) {
    return null;
  }
  const sum = corners.reduce(
    (total, corner) => [total[0] + corner[0], total[1] + corner[1], total[2] + corner[2]],
    [0, 0, 0],
  );
  return [sum[0] / corners.length, sum[1] / corners.length, sum[2] / corners.length];
}

/** What reading a written repair back showed, in one sentence. */
function proofLine(proof: PathProof, t: PathsBetweenTexts): string {
  if (isProven(proof)) {
    return t.proofProven(proof.restored.length, proof.stillLost.length);
  }
  const why = !proof.written
    ? "not-written"
    : !proof.asPlanned
      ? "not-as-planned"
      : proof.newlyLost > 0
        ? "loses"
        : "nothing";
  return t.proofFailed(why, proof.newlyLost);
}

/**
 * Repair all safe: the repairs the background check found safe, as a list
 * to tick (ticked in advance where nothing speaks against one), kept with
 * one click in the patch being edited. Places already decided are left
 * out; each row opens its place.
 */
function RepairAllSafe({
  report,
  checks,
  onOpen,
  onOpenBuild,
  t,
}: {
  report: RenderedReport;
  checks: PathChecks;
  onOpen: (navmesh: string) => void;
  /** Opens the card of a place to build paths for, by the key of its choice. */
  onOpenBuild: (key: string) => void;
  t: PathsBetweenTexts;
}) {
  const { decisions, setChoices } = useDecisions();
  const { book, openPatch, lang, ignored } = useSession();
  const u = pathsUnlaidTexts[lang];
  const [open, setOpen] = useState(false);
  // What the user changed against the ticks given in advance, by choice key.
  const [changed, setChanged] = useState<Map<string, boolean>>(new Map());
  const [kept, setKept] = useState<number | null>(null);
  const offers = openOffers(checks.result?.offers ?? [], decisions.choices);
  // Places to build paths for (ADR 0118, 0119): checked ahead in the
  // background and rated; ticked in advance only where the tier is good.
  const proposals = useNavmeshProposals(report);
  const generated = proposals.proposals.filter(
    (each) => each.kind === "build" || each.kind === "regenerate",
  );
  const builds = openOffers(
    proposals.status === "done" && generated.length > 0
      ? generated.map((each) => each.offer)
      : buildOffers(report.unlaidPaths ?? [], ignored),
    decisions.choices,
  );
  const generatedBy = new Map(generated.map((each) => [each.offer.decision.key, each]));
  const ticked = (offer: PathRepairOffer) =>
    changed.get(offer.decision.key) ?? tickedInAdvance(offer);
  const safe = [...offers, ...builds].filter(tickedInAdvance).length;
  const patch = book === null ? undefined : activePatch(book);
  const conflicts = report.pathConflicts ?? [];
  // A place to build paths for, by its name for people and its mod.
  const buildPlaceOf = (offer: PathRepairOffer): string => {
    const first = offer.places[0];
    const place = (report.unlaidPaths ?? []).find(
      (known) => pathBuildKey(buildOf(known)) === offer.decision.key,
    );
    if (first === undefined || place === undefined) {
      return first?.place ?? offer.decision.key;
    }
    const readable = readablePlace(report, place);
    return `${readable.near ? t.near(readable.name) : readable.name} · ${place.plugin}`;
  };
  const placeOf = (navmesh: string): string => {
    const conflict = conflicts.find((known) => known.navmesh === navmesh);
    if (conflict === undefined) {
      return navmesh;
    }
    const place = readablePlace(report, conflict);
    return place.near ? t.near(place.name) : place.name;
  };

  if (checks.status === "working" || checks.status === "idle") {
    return <LoadingLine text={t.allChecking} />;
  }
  if (kept !== null) {
    return (
      <Notice
        tone="ok"
        className="paths-all"
        actions={
          patch !== undefined && (
            <button
              type="button"
              className="small primary"
              onClick={() =>
                openPatch({
                  patch: patch.id,
                  entry: null,
                  label: patchTexts[lang].patchLabel(patch.name),
                })
              }
            >
              {t.writePatch}
            </button>
          )
        }
      >
        <p>{t.allKept(kept, patch?.name ?? null)}</p>
      </Notice>
    );
  }
  if ((checks.status === "failed" || offers.length === 0) && builds.length === 0) {
    return null;
  }
  if (!open) {
    return (
      <div className="paths-all-start">
        <button
          type="button"
          className="primary"
          title={t.allHint}
          onClick={() => {
            setChanged(new Map());
            setOpen(true);
          }}
        >
          {safe === 0 && builds.length > 0 ? t.allBuildButton(builds.length) : t.allButton(safe)}
        </button>
      </div>
    );
  }
  const chosen = [...offers, ...builds].filter(ticked);
  return (
    <section className="paths-all" aria-label={t.allHeading}>
      <h2 className="paths-group-head">
        {t.allHeading}
        {offers.length > 0 && <InfoTip text={t.allIntro} />}
      </h2>
      <ul className="paths-all-list">
        {offers.map((offer) => {
          const first = offer.places[0];
          const navmesh = first?.navmesh ?? offer.decision.key;
          const lost = offer.restores.length + offer.stillLost.length;
          return (
            <li key={offer.decision.key}>
              <label>
                <input
                  type="checkbox"
                  checked={ticked(offer)}
                  onChange={(event) => {
                    const next = new Map(changed);
                    next.set(offer.decision.key, event.target.checked);
                    setChanged(next);
                  }}
                />
                <span>
                  <strong>{placeOf(navmesh)}</strong> · {t.allKind[offer.kind]} ·{" "}
                  {t.allRestores(offer.restores.length, lost)}
                </span>
              </label>
              {offer.safety.type === "shares-mesh" && (
                <p className="aside">{t.allShares(placeOf(offer.safety.with))}</p>
              )}
              {offer.safety.type === "look-first" && <p className="aside">{t.allLookFirst}</p>}
              <button type="button" className="small quiet" onClick={() => onOpen(navmesh)}>
                {t.allLook}
              </button>
            </li>
          );
        })}
      </ul>
      {builds.length > 0 && (
        <Disclosure
          className="paths-all-builds"
          title={t.allBuildHeading(builds.length)}
          hint={t.allBuildHint}
          defaultOpen={offers.length === 0}
        >
          <ul className="paths-all-list">
            {builds.map((offer) => (
              <li key={offer.decision.key}>
                <label>
                  <input
                    type="checkbox"
                    checked={ticked(offer)}
                    onChange={(event) => {
                      const next = new Map(changed);
                      next.set(offer.decision.key, event.target.checked);
                      setChanged(next);
                    }}
                  />
                  <span>
                    <strong>{buildPlaceOf(offer)}</strong> · {t.allKind[offer.kind]}
                    {(() => {
                      const found = generatedBy.get(offer.decision.key);
                      const tier = found?.tier ?? null;
                      return found === undefined || tier === null ? null : (
                        <>
                          {" "}
                          <Chip tone={TIER_TONE[tier]} title={u.tierHint[tier]}>
                            {u.tier[tier]}
                          </Chip>
                          {found.newMeshes > 0 && <> · {u.newMeshes(found.newMeshes)}</>}
                        </>
                      );
                    })()}
                  </span>
                </label>
                <button
                  type="button"
                  className="small quiet"
                  onClick={() => onOpenBuild(offer.decision.key)}
                >
                  {t.allLook}
                </button>
              </li>
            ))}
          </ul>
        </Disclosure>
      )}
      <div className="paths-decide">
        <button
          type="button"
          className="primary"
          disabled={chosen.length === 0}
          onClick={() => {
            setChoices(withOffers(decisions.choices, chosen));
            setKept(chosen.length);
            setOpen(false);
          }}
        >
          {t.allKeep(chosen.length, patch?.name ?? null)}
        </button>
        <button type="button" className="quiet" onClick={() => setOpen(false)}>
          {t.allCancel}
        </button>
      </div>
    </section>
  );
}
