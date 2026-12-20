// The page of paths between mods (ADR 0093, 0097): a diagnosis. Most
// navigation meshes that one mod replaces for another still work; only the
// places where characters demonstrably lose a door, a bed or a place are
// listed on top, each with what is lost, the mod that causes it and what can
// be done: "Repair" where the check of ADR 0093 says it is safe, else the
// next step. Changed paths that still work and those Mod Mallet repaired
// are folded away below.

import { Check, Hammer } from "lucide-react";
import {
  Fragment,
  type ReactNode,
  useCallback,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
} from "react";
import { useDecisions, useSession } from "./Actions";
import { objectKey } from "./area-layer";
import { pathsPageTools } from "./bar-tools";
import { activePatch } from "./book";
import {
  useCheckedInGame,
  useCheckedPlaces,
  useNotFineInGame,
  useNotFinePlaces,
} from "./checked-marks";
import type { Decisions, PatchRef } from "./decisions";
import { useEditTarget } from "./edit-target";
import type { NotFineMark } from "./game-check-tests";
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
import type { SpotsReach } from "./generated/spots-reach";
import type { WorldCheck } from "./generated/world-check";
import type { WorldPlace } from "./generated/world-module";
import type { PathProof } from "./generated/written-patch";
import { InteriorView } from "./InteriorView";
import { InfoTip } from "./info-tip";
import { lostAsk, lostAskKey, lostNow } from "./lost-now";
import { useWorldPicture } from "./MapView";
import { MapView3D } from "./MapView3D";
import type { Picked } from "./map-places";
import { useNavmeshProposals } from "./navmesh-automation";
import { NotFineSign } from "./not-fine-mark";
import { patchTexts } from "./patch-texts";
import { buildOffers, pathBuildKey } from "./path-builds";
import { offerDoors, offeredDoor } from "./path-edit-tools";
import {
  checkOf,
  isProven,
  openOffers,
  type PathChecks,
  reachChecked,
  tickedInAdvance,
  usePathChecks,
  useProof,
  withOffers,
} from "./path-repairs";
import {
  findingsOf,
  isBroken,
  isLaidAnew,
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
import { CardHead, CardLine, consoleOf, type FilterChip, FilterChips, ShowAll } from "./paths-card";
import { filterGroups, pathsDisplay } from "./paths-display";
import { PathsDisplayMenu } from "./paths-display-tools";
import { sceneProps, stillMoves } from "./paths-game-view";
import type { PathMarks, PathsOverlay } from "./paths-layer";
import { LegendBox } from "./paths-legend-box";
import { MalProposal } from "./paths-mal";
import { usePathsMode, withPaths } from "./paths-mode";
import { pathsModeTexts } from "./paths-mode-texts";
import { jointsNote, leanTitle, lostArea } from "./paths-relay";
import { pathsRelayTexts } from "./paths-relay-texts";
import { type ChosenSeen, newlyChosen, type RepairLook, useRepairGlow } from "./paths-repair-draw";
import {
  RepairEntries,
  type RepairEntry,
  type RepairEntryKind,
  RepairSwitch,
} from "./paths-repair-legend";
import { drawnGroups, repairView, repairVisible, showsGame } from "./paths-repair-view";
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
import { WorldModule } from "./paths-world";
import { pathsWorldTexts } from "./paths-world-texts";
import { reachTexts } from "./reach-texts";
import { relayDrawn } from "./relay-drawn";
import { RelayPaths } from "./relay-paths";
import {
  laterDay,
  laterMark,
  reportChecked,
  reportMark,
  spotPlaceKey,
} from "./review-report-marks";
import { Disclosure } from "./ui/disclosure";
import { Icon } from "./ui/icon";
import { Chip, EmptyState, LoadingLine, Notice } from "./ui/kit";
import { useShared } from "./use-shared";
import { ExtraViewTools } from "./view-tool-control";
import { ReplaceMarkings } from "./view-tools";
import { keptWorldChoice } from "./world-choice";
import { mergeDrawn, type WorldDrawn, worldDrawn } from "./world-drawn";
import "./paths-between.css";

/** The groups of places the list can show, in the order of its chips. */
type Section = "broken" | "stacked" | "unlaid" | "repaired" | "unchecked" | "works";
const SECTIONS: Section[] = ["broken", "stacked", "unlaid", "repaired", "unchecked", "works"];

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
  const checkedPlaceDays = useCheckedPlaces(report);
  const notFineMarks = useNotFineInGame(report);
  const notFinePlaces = useNotFinePlaces(report);
  // The tick and the sign of a mesh: by the key of its repair, and by the
  // place it lies at, as a decision of the whole collision is kept under
  // another key. Only where the patch repairs it.
  const checkedTitle = (conflict: PathConflict): string | null => {
    const key = pathFixKey(conflict.navmesh);
    const day = laterDay(
      checkedDays.get(key) ?? null,
      reportChecked(
        checkedPlaceDays,
        [spotPlaceKey(conflict.location)],
        decisions.patchesOf(key).length > 0,
      ),
    );
    return day === null ? null : gameCheckTexts[lang].checkedBadge(dayOf(day, lang));
  };
  const notFineOf = (conflict: PathConflict): NotFineMark | null => {
    const key = pathFixKey(conflict.navmesh);
    const byPlace = reportMark(
      notFinePlaces,
      [spotPlaceKey(conflict.location)],
      decisions.patchesOf(key).length > 0,
    );
    return laterMark(byPlace, notFineMarks.get(key) ?? null);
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
  // Mallet your world, under this page: its place open in the view, and what Mal tries on a card.
  const [worldOpen, setWorldOpen] = useState(false);
  const [worldPlace, setWorldPlace] = useState<{
    place: WorldPlace;
    check: WorldCheck | null;
  } | null>(null);
  const [malDrawn, setMalDrawn] = useState<{ key: string; drawn: WorldDrawn } | null>(null);
  const onMal = useCallback((key: string, drawn: WorldDrawn | null) => {
    setMalDrawn((before) =>
      drawn === null ? (before?.key === key ? null : before) : { key, drawn },
    );
  }, []);
  const { api: worldApi, patchChoices: keptChoices } = useSession();
  const worldTexts = pathsWorldTexts[lang];
  const worldKey = worldPlace?.place.key ?? "";
  const worldPreview = useCallback(
    (drawn: WorldDrawn | null) => onMal(worldKey, drawn),
    [onMal, worldKey],
  );
  const openWorldPlace = useCallback(
    (place: WorldPlace | null) => {
      setMalDrawn(null);
      if (place === null) {
        setWorldPlace(null);
        return;
      }
      setWorldPlace({ place, check: null });
      void worldApi
        .worldPlace(place.key)
        .then((found) =>
          setWorldPlace((now) => (now?.place.key === place.key ? { place, check: found } : now)),
        )
        .catch(() => {});
    },
    [worldApi],
  );

  // Which group of places the list shows: the counts are its filter chips.
  const sectionOf = (key: string | null): Section | null => {
    if (key === null) {
      return null;
    }
    const conflict = conflicts.find((known) => known.navmesh === key);
    if (conflict !== undefined) {
      return isBroken(conflict)
        ? "broken"
        : groups.repaired.includes(conflict)
          ? "repaired"
          : groups.works.includes(conflict)
            ? "works"
            : "unchecked";
    }
    return stacks.some((stack) => stackKey(stack) === key)
      ? "stacked"
      : unlaid.some((place) => unlaidKey(place) === key)
        ? "unlaid"
        : null;
  };
  const counts: Record<Section, number> = {
    broken: groups.broken.length,
    stacked: stacks.length,
    unlaid: unlaid.length,
    repaired: groups.repaired.length,
    unchecked: groups.unchecked.length,
    works: groups.works.length,
  };
  const [filter, setFilter] = useState<Section | null>(null);
  const chosenSection = sectionOf(chosen);
  // Opening a place of another group (from the list of safe repairs, or from a finding) shows that group.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only when the open place changes
  useEffect(() => {
    if (chosenSection !== null) {
      setFilter(chosenSection);
    }
  }, [chosen]);
  const active: Section | null =
    filter !== null && counts[filter] > 0
      ? filter
      : (SECTIONS.find((section) => counts[section] > 0) ?? null);
  const chips: FilterChip<Section>[] = SECTIONS.filter((section) => counts[section] > 0).map(
    (section) => ({
      id: section,
      label: t.filters[section],
      count: counts[section],
      hint:
        section === "stacked"
          ? s.hint
          : section === "unlaid"
            ? u.hint
            : section === "works"
              ? t.worksHint
              : undefined,
    }),
  );

  // With nothing reported the module can still be started: it finds places the scan did not report.
  const nothing = conflicts.length === 0 && stacks.length === 0 && unlaid.length === 0;
  const row = (conflict: PathConflict, quiet: boolean) => (
    <ConflictCard
      key={conflict.navmesh}
      report={report}
      conflict={conflict}
      quiet={quiet}
      open={conflict.navmesh === chosen}
      decision={decisions.pathDecision(conflict.navmesh)}
      checkedTitle={checkedTitle(conflict)}
      notFine={notFineOf(conflict)}
      verdict={verdictOf(conflict.navmesh)}
      known={checkOf(background, conflict.navmesh)}
      onToggle={() => setChosen(conflict.navmesh === chosen ? null : conflict.navmesh)}
      onCheck={onCheck}
      onRelay={onBuilt}
      onMal={onMal}
      t={t}
    />
  );
  const conflictList = (list: PathConflict[], quiet: boolean) => (
    <ul className="paths-list">{list.map((conflict) => row(conflict, quiet))}</ul>
  );

  return (
    <section className="paths-page">
      <div className="paths-columns">
        <nav className="paths-lists" aria-label={t.listLabel}>
          {worldOpen && (
            <WorldModule
              report={report}
              around={shown?.location ?? shownStack?.location ?? shownUnlaid?.location ?? null}
              chosen={worldPlace?.place.key ?? null}
              check={worldPlace?.check ?? null}
              onChoose={openWorldPlace}
              onPreview={worldPreview}
              onClose={() => {
                setWorldOpen(false);
                setWorldPlace(null);
                setMalDrawn(null);
              }}
            />
          )}
          {!worldOpen && (
            <button
              type="button"
              className="small world-open"
              title={worldTexts.openHint}
              onClick={() => setWorldOpen(true)}
            >
              <Icon of={Hammer} />
              {worldTexts.open}
            </button>
          )}
          {!worldOpen && (groups.broken.length > 0 || unlaid.length > 0) && (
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
          {!worldOpen && active !== null && (
            <FilterChips chips={chips} value={active} onChange={setFilter} t={t} />
          )}
          {!worldOpen && active === "broken" && conflictList(groups.broken, false)}
          {!worldOpen && active === "repaired" && conflictList(groups.repaired, true)}
          {!worldOpen && active === "unchecked" && conflictList(groups.unchecked, true)}
          {!worldOpen && active === "works" && conflictList(groups.works, true)}
          {!worldOpen && active === "stacked" && (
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
                    onRelay={(found) => onBuilt(key, found)}
                    onMal={onMal}
                    t={t}
                  />
                );
              })}
            </ul>
          )}
          {!worldOpen && active === "unlaid" && (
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
          )}
        </nav>
        {worldOpen ? (
          worldPlace !== null ? (
            <PathsStage
              key={`world:${worldPlace.place.key}`}
              report={report}
              location={worldPlace.place.location}
              finding={`world:${worldPlace.place.key}`}
              lost={[]}
              check={null}
              decision={undefined}
              stack={null}
              drawn={
                malDrawn?.key === worldPlace.place.key
                  ? malDrawn.drawn
                  : worldDrawn(
                      worldPlace.check,
                      keptWorldChoice(keptChoices, worldPlace.place.location)?.steps ??
                        worldPlace.check?.choice?.steps ??
                        null,
                      worldTexts,
                    )
              }
              t={t}
            />
          ) : (
            <p className="aside paths-pick">{t.pick}</p>
          )
        ) : shown !== null ? (
          <PathsStage
            key={shown.navmesh}
            report={report}
            location={shown.location}
            finding={shown.finding}
            lost={lostOf(shown)}
            check={check}
            decision={decisions.pathDecision(shown.navmesh)}
            stack={null}
            drawn={withMal(
              malDrawn?.key === shown.navmesh ? malDrawn.drawn : null,
              relayDrawn(built?.key === shown.navmesh ? built.check : null, u),
            )}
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
            stack={shownStack}
            drawn={withMal(
              malDrawn?.key === stackKey(shownStack) ? malDrawn.drawn : null,
              relayDrawn(built?.key === stackKey(shownStack) ? built.check : null, u),
            )}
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
            stack={null}
            drawn={(() => {
              const check = built?.key === unlaidKey(shownUnlaid) ? built.check : null;
              const after = check !== null && check.refusal == null;
              return {
                overlay: unlaidOverlay(shownUnlaid, check),
                centre: unlaidMiddle(shownUnlaid),
                entries: (after
                  ? [
                      { kind: "removed", label: u.legendRemoved },
                      { kind: "added", label: u.legendAdded },
                    ]
                  : [
                      { kind: "removed", label: u.legendBlocked(shownUnlaid.plugin) },
                    ]) satisfies RepairEntry[],
              };
            })()}
            t={t}
          />
        ) : nothing ? (
          <EmptyState>{t.empty}</EmptyState>
        ) : (
          <p className="aside paths-pick">{t.pick}</p>
        )}
      </div>
    </section>
  );
}

/**
 * What the view of a card draws: the place's own repair and what Mal shows
 * or keeps there. What Mal only shows ("Show me") is drawn alone, so that
 * it is plain what Mal would change; what the patch keeps of it is drawn
 * with the repair, the repair deciding where the view looks.
 */
function withMal(mal: WorldDrawn | null, repair: WorldDrawn | null): WorldDrawn | null {
  if (mal === null) {
    return repair;
  }
  return mal.kept === true ? mergeDrawn(repair, mal) : mal;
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
  notFine,
  verdict,
  known,
  onToggle,
  onCheck,
  onRelay,
  onMal,
  t,
}: {
  report: RenderedReport;
  conflict: PathConflict;
  quiet: boolean;
  open: boolean;
  decision: PathDecision | undefined;
  /** What says the repair was found fine in the game, if it was. */
  checkedTitle: string | null;
  /** What says the repair was not fine in the game, if it was not. */
  notFine: NotFineMark | null;
  /** Whether the full check, once it ran for this place, offers a repair. */
  verdict: boolean | undefined;
  /** The full check the background check made of this place, if it did. */
  known: PathFixCheck | undefined;
  onToggle: () => void;
  onCheck: (mesh: string, check: PathFixCheck | null) => void;
  /** The paths of the place laid anew, for the view to draw; null to draw it as it is. */
  onRelay: (mesh: string, check: PathBuildCheck | null) => void;
  /** What Mal tries at the place, for the view to draw; null to draw it as it is. */
  onMal: (key: string, drawn: WorldDrawn | null) => void;
  t: PathsBetweenTexts;
}) {
  const place = readablePlace(report, conflict);
  const state = pathState(conflict);
  const loser = state.type === "broken" ? state.loser : (conflict.losers[0] ?? "");
  const lost = t.lostLine(lostCounts(lostOf(conflict)), conflict.doorsCutOff);
  // A region laid anew and kept in the patch repairs the place as well as a
  // decision on the place itself does.
  const { decisions } = useDecisions();
  const laidAnew = decision === undefined && isLaidAnew(conflict, decisions.choices);
  const malHere = useCallback(
    (drawn: WorldDrawn | null) => onMal(conflict.navmesh, drawn),
    [onMal, conflict.navmesh],
  );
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
        {quiet ? (
          <>
            <span className="paths-row-who">{t.over(conflict.winner, loser)}</span>
            {checkedTitle !== null && (
              <span className="paths-row-chips">
                <span className="work-checked" title={checkedTitle}>
                  <Icon of={Check} />
                </span>
              </span>
            )}
          </>
        ) : (
          lost !== "" && <span className="paths-row-lost">{lost}</span>
        )}
        {!quiet && (
          <span className="paths-row-chips">
            {decision?.type === "repair" ? (
              <Chip tone="ok" icon>
                {t.chosenRepair}
              </Chip>
            ) : decision?.type === "leave" ? (
              <Chip>{t.chosenLeave}</Chip>
            ) : laidAnew ? (
              <Chip tone="ok" icon>
                {t.chosenLaid}
              </Chip>
            ) : verdict === true ? (
              <Chip tone="ok" title={t.chipSuggestedHint}>
                {t.chipSuggested}
              </Chip>
            ) : verdict === undefined && conflict.repairable ? (
              <Chip title={t.chipMaybeHint}>{t.chipMaybe}</Chip>
            ) : (
              <Chip tone="warning">{t.chipPatch}</Chip>
            )}
            {notFine !== null && <NotFineSign mark={notFine} />}
            {checkedTitle !== null && (
              <span className="work-checked" title={checkedTitle}>
                <Icon of={Check} />
              </span>
            )}
          </span>
        )}
        {state.type === "repaired" && (
          <span className="paths-row-chips">
            {notFine !== null && <NotFineSign mark={notFine} />}
            {checkedTitle !== null && (
              <span className="work-checked" title={checkedTitle}>
                <Icon of={Check} />
              </span>
            )}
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
          <ConflictDetail
            conflict={conflict}
            known={known}
            onCheck={onCheck}
            onRelay={onRelay}
            t={t}
          />
          <MalProposal
            scope={report}
            location={conflict.location}
            stacks={report.pathStacks ?? []}
            onPreview={malHere}
          />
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
  onRelay,
  t,
}: {
  conflict: PathConflict;
  known: PathFixCheck | undefined;
  onCheck: (mesh: string, check: PathFixCheck | null) => void;
  onRelay: (mesh: string, check: PathBuildCheck | null) => void;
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
  const relayed = useCallback(
    (check: PathBuildCheck | null) => onRelay(mesh, check),
    [onRelay, mesh],
  );

  let body: ReactNode;
  // The same short form for every state: the problem in one line, what can be
  // done in one, the rest in the tooltips and the full list folded below.
  const problem = (more: string) => (
    <CardLine kind="problem" text={t.replaced(conflict.winner, loser)} more={more} />
  );
  if (state.type === "works") {
    body = (
      <>
        {problem(t.worksPanel(conflict.winner, loser))}
        <CardLine kind="suggestion" text={t.nothingToDo} />
      </>
    );
  } else if (state.type === "repaired") {
    const still = lostLines(state.lost ?? [], t);
    const result = !state.checked
      ? t.repairedUnchecked
      : still.length === 0
        ? t.repairedProven
        : t.repairedStill;
    body = (
      <>
        {problem(t.cause(conflict.winner, loser))}
        <CardLine
          kind="suggestion"
          text={t.repairedShort(loser)}
          more={`${t.repairedPanel(state.plugin, loser)} ${result}`}
        />
        {still.length > 0 && (
          <ShowAll title={t.allProblems((state.lost ?? []).length)} lines={still} />
        )}
      </>
    );
  } else if (!broken) {
    body = <CardLine kind="problem" text={t.uncheckedPanel} />;
  } else {
    const lines = lostLines(lost, t);
    const doorLines =
      lines.length === 0 && conflict.doorsCutOff > 0
        ? [{ key: "doors", text: t.nowDoors(conflict.doorsCutOff, loser) }]
        : lines;
    body = (
      <>
        {problem(t.cause(conflict.winner, loser))}
        <WhatToDo
          conflict={conflict}
          known={known}
          loser={loser}
          lost={lost}
          onCheck={checked}
          onRelay={relayed}
          t={t}
        />
        {doorLines.length > 0 && (
          <ShowAll
            title={t.allProblems(lines.length > 0 ? lost.length : conflict.doorsCutOff)}
            lines={doorLines}
          />
        )}
      </>
    );
  }

  return (
    <div className="paths-info">
      <CardHead command={consoleOf(conflict.location)} t={t} />
      {body}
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
  onRelay,
  t,
}: {
  conflict: PathConflict;
  /** The full check the background check made, used instead of checking again. */
  known: PathFixCheck | undefined;
  loser: string;
  lost: LostPlace[];
  onCheck: (check: PathFixCheck | null) => void;
  /** The paths of the place laid anew, for the view to draw. */
  onRelay: (check: PathBuildCheck | null) => void;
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
    return <RepairChosen navmesh={conflict.navmesh} onUndecide={() => decide(null)} t={t} />;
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
        <CardLine
          kind="suggestion"
          text={
            fix.type === "take-back"
              ? t.takeBackShort(fix.loser)
              : fix.type === "graft"
                ? t.graftShort(fix.loser)
                : t.doorsShort(fix.doors.length)
          }
          more={
            fix.type === "take-back"
              ? t.takeBack(fix.loser, found.winner)
              : fix.type === "graft"
                ? t.graft(fix.loser, found.winner)
                : t.doors(fix.doors.length, fix.loser, found.winner)
          }
        />
        <Disclosure className="paths-details-fold" title={t.repairDetails} hint={t.suggested}>
          <div className="paths-info">
            {fix.type === "take-back" && fix.doorsKeptOut.length > 0 && (
              <p>{t.keptOut(fix.doorsKeptOut.length, found.winner)}</p>
            )}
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
          </div>
        </Disclosure>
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
  // Nothing Mod Mallet repairs safely: the paths of the place laid anew
  // first, the path tools second, and no "Repair". Why and what next are
  // the sentence's tooltip.
  const reason = fix !== null && fix.type === "refused" ? fix.reason : null;
  const why = [
    reason === null
      ? null
      : `${t.notRepaired} ${t.reasons[reason.type]}${
          reason.type === "independent"
            ? ` ${t.independent(reason.losers)}`
            : reason.type === "links-would-break"
              ? ` ${t.links(reason.count)}`
              : reason.type === "would-lose"
                ? ` ${t.lose(reason.count)}`
                : ""
        }`,
    check === null ? t.failed : null,
    t.nextPatch(conflict.winner, loser),
    t.nextLater,
  ]
    .filter((line) => line !== null)
    .join(" ");
  return (
    <>
      <CardLine kind="suggestion" text={t.cannotRepair} more={why} />
      <RelayPaths area={lostArea(conflict.location, lost)} onCheck={onRelay} />
      <div className="paths-decide">
        <button type="button" className="small" onClick={fixByHand}>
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
 * A repair chosen: that it is repaired and comes into the game with the
 * patch (where it is kept, and that nothing changes before the patch is
 * installed, are the sentence's tooltip), and a way back. A quiet link leads
 * to the patch; nothing sends the user there.
 */
export function RepairChosen({
  navmesh,
  onUndecide,
  t,
}: {
  navmesh: string;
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
          <button type="button" className="small quiet" onClick={onUndecide}>
            {t.undecide}
          </button>
          {patch !== undefined && !foreign && (
            <button
              type="button"
              className="small quiet"
              title={t.writePatchHint}
              onClick={() =>
                openPatch({
                  patch: patch.id,
                  entry: pathFixKey(navmesh),
                  label: patchTexts[lang].patchLabel(patch.name),
                })
              }
            >
              {t.seePatch}
            </button>
          )}
        </>
      }
    >
      <p>
        <strong>{t.repairedHead(foreign ? name : null)}</strong>
        <InfoTip
          text={`${
            foreign ? t.repairKeptForeign(name ?? "") : t.repairKept(name, patch?.edited !== false)
          } ${foreign ? t.repairForeignNotYet : t.repairNotYet}`}
        />
      </p>
      {proof !== undefined && (
        <p className={isProven(proof) ? undefined : "aside"}>{proofLine(proof, t)}</p>
      )}
    </Notice>
  );
}

/**
 * The patch a repair of `navmesh` is kept in: of the patches that count,
 * the last one that chooses it, with whether somebody else made it.
 * Undefined where no patch chooses it.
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
            {door.through && door.swimming && (
              <>
                {" "}
                <Chip title={t.swimmingHint}>{t.swimmingMark}</Chip>
              </>
            )}
          </li>
        );
      })}
      {check.reach.map((change) => {
        const what = r.what(change.destination);
        const text =
          change.outcome === "gone"
            ? t.gone(what, loser)
            : change.outcome === "cut-off"
              ? change.swimming
                ? r.notOnFoot(what)
                : r.cutOff(what)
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
            {change.swimming && (
              <>
                {" "}
                <Chip title={t.swimmingHint}>{t.swimmingMark}</Chip>
              </>
            )}
          </li>
        );
      })}
      {check.reach.length === 0 && <li data-good="true">{t.nothingElse}</li>}
    </ul>
  );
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
  /** A place where paths lie over each other: both sides drawn instead of a repair. */
  stack: PathStack | null;
  /**
   * Something else to draw instead of a repair (things placed without paths,
   * ADR 0118); what is marked as kept is drawn with the repair.
   */
  drawn: WorldDrawn | null;
  t: PathsBetweenTexts;
}) {
  const { api, lang, patchChoices } = useSession();
  const s = pathsStackedTexts[lang];
  const [area, setArea] = useState<AreaObjects | null>(null);
  const onArea = useCallback((next: AreaObjects | null) => setArea(next), []);
  const { decisions } = useDecisions();
  const chosen = decision?.type === "repair";
  const interior = location.type === "interior";
  // What the view shows: the game as it is now, or with the repair; and
  // which part of the legend is lit.
  // One value for every card: the eye of the bar and the legend switch it.
  const [view, setView] = useShared(repairView);
  // The many nets over each other: all, only the repair's, only the game's; and what a repair takes out.
  const [display] = useShared(pathsDisplay);
  // A card opens with the repair drawn; the eye is for looking at the place without it.
  // biome-ignore lint/correctness/useExhaustiveDependencies: once per place opened
  useEffect(() => setView("repair"), [finding]);
  const [pointedEntry, setPointedEntry] = useState<RepairEntryKind | null>(null);
  const [pinnedEntry, setPinnedEntry] = useState<RepairEntryKind | null>(null);
  const lit = pointedEntry ?? pinnedEntry;
  const fix = check?.fix ?? null;
  // What the patch keeps of Mal's (a cut of buried paths) is drawn with the
  // card's own repair, not instead of it; what Mal only shows replaces it.
  const along = drawn?.kept === true ? drawn : null;
  const instead = drawn?.kept === true ? null : drawn;
  const repair = useMemo<PathsOverlay | null>(() => {
    const own =
      instead !== null
        ? instead.overlay
        : stack !== null
          ? stackOverlay(stack)
          : // Left as it is, refused or missing: there is no repair to draw.
            check === null || fix === null || fix.type === "refused" || decision?.type === "leave"
            ? null
            : { removed: check.removed, added: check.added };
    if (along === null) {
      return own;
    }
    return own === null
      ? along.overlay
      : {
          ...own,
          removed: [...own.removed, ...along.overlay.removed],
          added: [...own.added, ...along.overlay.added],
          marks: [...(own.marks ?? []), ...(along.overlay.marks ?? [])],
        };
  }, [check, fix, decision, stack, instead, along]);
  // A repair pops up when it is chosen or shown again, then settles.
  // (only when it is newly chosen here, not when an old choice is opened).
  const [fresh, setFresh] = useState(false);
  const seen = useRef<ChosenSeen | null>(null);
  useEffect(() => {
    const before = seen.current;
    const now = { place: finding, chosen };
    setFresh((still) => newlyChosen(before, now) || (still && before?.place === finding && chosen));
    seen.current = now;
  }, [finding, chosen]);
  const glow = useRepairGlow(`${finding}|${view}`, fresh && repair !== null && repairVisible(view));
  // As the game has it today whatever card is open: the eye works at every place.
  const asInGame = showsGame(view);
  // A lost place that a move takes along is drawn where it then stands, and
  // not at all where characters reach it there (the engine says); as the
  // game has it today every place stands where the scan found it.
  const lostAsked = useMemo(
    () => (asInGame ? null : lostAsk(location, lost, patchChoices)),
    [asInGame, location, lost, patchChoices],
  );
  const hiddenNow = decisions.hiddenObjects;
  // What is asked, hidden objects included: hiding one asks again.
  const lostKey = `${lostAskKey(lostAsked)}|${JSON.stringify(hiddenNow)}`;
  // The question is read through a ref: it is compared by `lostKey`, which holds all of it.
  const lostQuestion = useRef({ asked: lostAsked, hidden: hiddenNow });
  lostQuestion.current = { asked: lostAsked, hidden: hiddenNow };
  const [lostAfter, setLostAfter] = useState<{ key: string; answer: SpotsReach | null } | null>(
    null,
  );
  useEffect(() => {
    const { asked: lostAsked, hidden: hiddenNow } = lostQuestion.current;
    if (lostAsked === null) {
      return;
    }
    let outdated = false;
    api
      .spotsReachAfter(
        lostAsked.place,
        lostAsked.centre?.[0] ?? null,
        lostAsked.centre?.[1] ?? null,
        lostAsked.spots,
        hiddenNow,
        lostAsked.moves,
        lostAsked.builds,
      )
      .then((answer) => {
        if (!outdated) {
          setLostAfter({ key: lostKey, answer });
        }
      })
      .catch(() => {
        if (!outdated) {
          setLostAfter({ key: lostKey, answer: null });
        }
      });
    return () => {
      outdated = true;
    };
  }, [api, lostKey]);
  const lostHere = useMemo(
    () =>
      lostAsked !== null && lostAfter?.key === lostKey ? lostNow(lost, lostAfter.answer) : lost,
    [lost, lostAsked, lostAfter, lostKey],
  );
  const reachedMoved = lost.length - lostHere.length;
  const rings = useMemo<PathMarks | null>(
    () =>
      lostHere.length === 0
        ? null
        : {
            points: new Float32Array(lostHere.flatMap((place) => place.destination.position)),
            colour: LOST_RING,
            shape: "ring",
            size: lit === "lost" ? 40 : 26,
          },
    [lostHere, lit],
  );
  // The one legend: what the card draws, each entry to light.
  const entries = useMemo<RepairEntry[]>(() => {
    const list: RepairEntry[] = [];
    if (rings !== null || reachedMoved > 0) {
      list.push({
        kind: "lost",
        label: reachedMoved > 0 ? t.legendLostMoved(reachedMoved) : t.legendLost,
      });
    }
    if (instead !== null) {
      list.push(...instead.entries);
    } else if (stack !== null) {
      list.push(
        { kind: "added", label: s.legendFirst(stack.first) },
        { kind: "removed", label: s.legendSecond(stack.second, stack.game) },
      );
    } else if (repair !== null && fix !== null) {
      if (fix.type === "doors") {
        list.push({ kind: "added", label: t.legendDoors });
      } else if (fix.type === "take-back" || fix.type === "graft") {
        list.push(
          { kind: "removed", label: t.legendRemoved(check?.winner ?? "") },
          { kind: "added", label: t.legendAdded(fix.loser) },
        );
      }
    }
    for (const entry of along?.entries ?? []) {
      if (!list.some((known) => known.kind === entry.kind && known.label === entry.label)) {
        list.push(entry);
      }
    }
    return list;
  }, [rings, reachedMoved, instead, along, stack, repair, fix, check, t, s]);
  const switchable = repair !== null;
  const previewMoves = useMemo(
    () => (asInGame ? stillMoves(patchChoices) : null),
    [asInGame, patchChoices],
  );
  // The switch stays in sight; the entries are the legend's, shown with the repair.
  const switcher = switchable ? <RepairSwitch view={view} onView={setView} t={t} /> : null;
  const extra =
    entries.length > 0 && (repairVisible(view) || !switchable) ? (
      <RepairEntries
        entries={entries}
        pinned={pinnedEntry}
        onPoint={setPointedEntry}
        onPin={setPinnedEntry}
        t={t}
      />
    ) : null;
  const pathsMode = usePathsMode({
    area,
    interior,
    hidden: asInGame ? [] : decisions.hiddenObjects,
    asInGame,
    spots: [],
    remember: PATHS_MODE,
    mesh: true,
    extra,
    switcher,
  });
  const paths = useMemo<PathsOverlay | null>(() => {
    const base = withPaths(pathsMode.overlay, null);
    // A lit road hole steps the paths around back, but lights nothing of the
    // repair itself.
    const look: RepairLook = { glow, proposed: !chosen, lit: lit === "open" ? null : lit };
    const groups = filterGroups(
      drawnGroups(base?.groups ?? [], repair, view, look, lit !== null),
      display,
    );
    const marks = [
      ...(base?.marks ?? []),
      ...(rings === null ? [] : [rings]),
      ...(repair !== null && repairVisible(view) ? (repair.marks ?? []) : []),
    ];
    if (base === null && groups.length === 0 && marks.length === 0) {
      return null;
    }
    return { removed: [], added: [], groups, marks, routes: base?.routes };
  }, [pathsMode.overlay, repair, view, glow, chosen, lit, rings, display]);
  const focus = useMemo(
    () =>
      new Set(
        lostHere.map((place) =>
          objectKey(place.destination.object.plugin, place.destination.object.localId),
        ),
      ),
    [lostHere],
  );
  const centre = useMemo<[number, number, number] | null>(() => {
    const first = lost[0]?.destination.position;
    if (first !== undefined) {
      return [first[0], first[1], first[2]];
    }
    if (instead !== null) {
      return instead.centre;
    }
    return (stack === null ? middleOf(check) : stackMiddle(stack)) ?? along?.centre ?? null;
  }, [lost, check, stack, instead, along]);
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
      lostHere.map((place) => {
        const [x, y, z] = place.destination.position;
        return spotOf([x, y, z]);
      }),
    [lostHere, spotOf],
  );
  const picked = useMemo<Picked>(() => ({ type: "spot", spot }), [spot]);
  const [hover, setHover] = useState<Picked | null>(null);
  // Where the paths mode is off, the repair's part stands in a box of its own.
  const legendShown =
    pathsMode.legend ??
    (extra === null && switcher === null ? null : (
      <LegendBox
        className="paths-mode-legend"
        title={pathsModeTexts[lang].title}
        show={pathsModeTexts[lang].legendShow}
        hide={pathsModeTexts[lang].legendHide}
        switcher={switcher}
      >
        {extra}
      </LegendBox>
    ));
  // With the mode on, the nets have a menu in the bar. The height cut and the
  // switch of the places where characters sit are the view's own buttons, never in it (rules T2, T3).
  const tools = (
    <>
      {pathsPageTools(pathsMode.on).map((id) =>
        id === "paths-mode" ? (
          <Fragment key={id}>{pathsMode.tool}</Fragment>
        ) : (
          <PathsDisplayMenu key={id} />
        ),
      )}
    </>
  );
  // Every net of the place, whatever the display shows: the floors of a room are counted from these.
  const floorPaths = useMemo<PathsOverlay | null>(() => {
    const base = withPaths(pathsMode.overlay, null);
    const look: RepairLook = { glow: 0, proposed: !chosen, lit: null };
    const every = (shown: typeof view) =>
      drawnGroups(base?.groups ?? [], repair, shown, look, false);
    return {
      removed: [],
      added: [],
      groups: [...every("repair"), ...every("game")],
      marks: base?.marks ?? [],
    };
  }, [pathsMode.overlay, repair, chosen]);
  // The eye at the right of the bar: the repair drawn, or the place as the game has it today.
  const eye = useMemo(
    () => ({
      on: repairVisible(view),
      onChange: (on: boolean) => setView(on ? "repair" : "game"),
      label: repairVisible(view) ? t.eyeHide : t.eyeShow,
    }),
    [view, setView, t],
  );

  if (location.type === "interior") {
    return (
      <div className="paths-stage">
        <ReplaceMarkings value={eye}>
          <ExtraViewTools
            tools={[pathsMode.spec]}
            paths={{ paths: pathsMode.paths, show: pathsMode.show }}
          >
            <InteriorView
              key={location.cell}
              cell={location.cell}
              centre={centre}
              focus={focus}
              {...sceneProps(asInGame, decisions.hiddenKeys)}
              plain={false}
              onArea={onArea}
              tools={tools}
              paths={paths}
              floorPaths={floorPaths}
              previewMoves={previewMoves}
            >
              {legendShown}
            </InteriorView>
          </ExtraViewTools>
        </ReplaceMarkings>
      </div>
    );
  }
  if (world === undefined || !world.terrain) {
    return null;
  }
  return (
    <div className="paths-stage">
      <ReplaceMarkings value={eye}>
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
            {...sceneProps(asInGame, decisions.hiddenKeys)}
            onArea={onArea}
            tools={tools}
            paths={paths}
            previewMoves={previewMoves}
          >
            {legendShown}
          </MapView3D>
        </ExtraViewTools>
      </ReplaceMarkings>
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
      : !reachChecked(proof)
        ? "not-checked"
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
                          <Chip
                            tone={TIER_TONE[tier]}
                            title={leanTitle(
                              u.tierHint[tier],
                              u.leansOnOld,
                              found.leansOnOld,
                              jointsNote(found.joints, pathsRelayTexts[lang].joints),
                            )}
                          >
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
