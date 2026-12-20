import { useMemo, useRef, useState } from "react";
import { useSession } from "./Actions";
import { useGameArt } from "./AllGames";
import { isFileDuel } from "./arrange";
import { activePatch } from "./book";
import { askForCheckList } from "./check-list-intent";
import { useActiveChecks, useNotFinePlaces } from "./checked-marks";
import { type ForecastInput, forecastOf } from "./forecast";
import { summaryOf } from "./game-check";
import { GameChecksLine } from "./game-checks-line";
import type { Games } from "./games";
import type { RenderedReport } from "./generated/rendered-report";
import type { RenderedToolbox } from "./generated/rendered-toolbox";
import { openGlobalSearch } from "./global-search";
import { type Health, reportSpots, type Target } from "./health";
import { HomeSheet } from "./home-sheet";
import { useJourneyTexts } from "./journey-texts";
import { LoadingScreen } from "./LoadingMallet";
import { greetingOf } from "./overview-greeting";
import { OverviewHead } from "./overview-head";
import { OverviewHealth } from "./overview-health";
import { PromiseCards, type Wait, WaitTiles } from "./overview-promise";
import { usePromiseTexts } from "./overview-promise-texts";
import { TileRunSheet } from "./overview-tile-run";
import type { Tile } from "./overview-tiles";
import { usePathChecks } from "./path-repairs";
import { openPathConflicts } from "./paths-between";
import { PinnedSection } from "./pinned-list";
import { storedReview } from "./Review";
import { collisionClusters } from "./review-clusters";
import { askForAutomatic } from "./review-start";
import { useReviewTexts } from "./review-texts";
import { tileClickAction } from "./run-lifecycle";
import { runPanel, useRunPanel } from "./run-panel";
import { NextUp, OpenWork, TaskAside } from "./Tasks";
import { useNextUpTexts } from "./use-home-texts";
import { VersionChanges } from "./version-changes";
import { VersionChangesNames } from "./version-changes-names";
import "./journey.css";
import "./overview.css";
import "./overview-home.css";

export { ScoreRing } from "./score-ring";

/** The pages the overview leads to. */
export type OverviewTarget =
  Exclude<Target, "tasks"> | "map" | "assets" | "toolbox" | "review" | "paths";

/** The duels about files, whose home is the assets page. */
export function fileDuels(report: RenderedReport): RenderedReport["duels"] {
  return report.duels.filter(isFileDuel);
}

/** How many duels about files have no side picked yet. */
export function openFileDuels(report: RenderedReport, decisions: Record<string, number>): number {
  return fileDuels(report).filter((rendered) => decisions[rendered.duel.id] === undefined).length;
}

interface OverviewProps {
  games: Games;
  report: RenderedReport | null;
  health: Health | null;
  toolbox: RenderedToolbox | null;
  scanning: boolean;
  onScan: () => void;
  onOpen: (view: OverviewTarget) => void;
}

/**
 * The overview as a greeting with a promise: the game's picture and Mal's
 * word, the health with a forecast of how far one click and your own help
 * get, the two ways to start, and what waits for you in player words. The
 * lists with names are one step further, under "Everything that is open".
 * Nothing is decided here (ADR 0048).
 */
export function Overview({
  games,
  report,
  health,
  toolbox,
  scanning,
  onScan,
  onOpen,
}: OverviewProps) {
  const { t, decisions, ignored, patchChoices, showPatch, book } = useSession();
  const j = useJourneyTexts();
  const r = useReviewTexts();
  const n = useNextUpTexts();
  const p = usePromiseTexts();
  const activeId = games.choice?.active;
  const review = activeId === undefined ? null : storedReview(activeId);
  const art = useGameArt(activeId === undefined ? [] : [activeId]);
  const name = t.games.find((game) => game.id === activeId)?.name ?? games.active?.id ?? "";
  const picture = activeId === undefined ? undefined : art[activeId];
  const [everything, setEverything] = useState(false);
  // The run of a tile and its panel live outside this page, so that the panel
  // can be closed and found again (overview-and-tasks R2 and R3).
  const run = useRunPanel();
  const fixing = run.open ? run.tile : null;
  const fixNow = (tile: Tile) => {
    if (tileClickAction(run.phase, run.tile !== null) === "show") {
      // The run that is there: its panel, or Step by step where it was started.
      if (run.tile === null) {
        onOpen("review");
      } else {
        runPanel.dispatch({ type: "open" });
      }
    } else {
      runPanel.ask(tile);
    }
  };
  const openList = useRef<HTMLDivElement>(null);
  const pathChecks = usePathChecks(report);
  const checks = useActiveChecks(report, "installed");
  const notFinePlaces = useNotFinePlaces(report);
  const pathOffers = pathChecks.result?.offers;

  // What the forecast is made from; a tile's run makes its own from it.
  const forecastInput = useMemo<ForecastInput | null>(
    () =>
      report === null
        ? null
        : {
            report,
            ignored,
            choices: patchChoices,
            decisions,
            pathOffers,
            clusters: collisionClusters(
              reportSpots(report, ignored, patchChoices),
              report.map.passages ?? [],
            ),
          },
    [report, ignored, patchChoices, decisions, pathOffers],
  );
  const forecast = useMemo(
    () => (forecastInput === null ? null : forecastOf(forecastInput)),
    [forecastInput],
  );

  const fixMine = () => {
    askForAutomatic();
    onOpen("review");
  };
  const fixOne = () => {
    if (!openGlobalSearch()) {
      onOpen("map");
    }
  };
  const open = () => setEverything(true);
  const fixYourself = (tile: Tile) => {
    if (tile.target === "everything") {
      open();
    } else {
      onOpen(tile.target);
    }
  };

  if (report === null || health === null || forecast === null || forecastInput === null) {
    return (
      <div className="overview home">
        <OverviewHead
          name={name}
          picture={picture}
          report={null}
          extender={games.active?.scriptExtender ?? t.scriptExtender}
          greeting={p.greetScan(name)}
        />
        {scanning ? (
          <LoadingScreen title={t.scanning} note={t.scanningNote} />
        ) : (
          <section className="panel welcome">
            <p>{j.scanFirst}</p>
            <button type="button" className="primary" onClick={onScan}>
              {t.scan}
            </button>
          </section>
        )}
      </div>
    );
  }

  const openDuels = openFileDuels(report, decisions);
  // The same list as the sidebar's badge and the open items: set-aside meshes do not wait.
  const openPaths = openPathConflicts(report, patchChoices, ignored).length;
  const toCheck = checks === null ? 0 : summaryOf(checks.rows, checks.patch).open;
  const waits: Wait[] = [
    { id: "spots", count: health.spots.open, onOpen: () => onOpen("collisions") },
    { id: "files", count: openDuels, onOpen: () => onOpen("assets") },
    { id: "paths", count: openPaths, onOpen: () => onOpen("paths") },
    {
      id: "checks",
      count: toCheck,
      onOpen: () => {
        askForCheckList();
        showPatch();
      },
    },
    {
      id: "notFine",
      count: notFinePlaces.length,
      onOpen: () => {
        askForCheckList();
        showPatch();
      },
    },
  ];
  const waiting = waits.reduce((sum, wait) => sum + wait.count, 0);
  const greeting = greetingOf({
    scanned: true,
    verdict: health.verdict,
    score: health.score,
    waiting,
    promises: forecast.oneClick - forecast.now >= 5,
  });
  const words =
    greeting.kind === "crash"
      ? p.greetCrash(name)
      : greeting.kind === "done"
        ? p.greetDone(name)
        : greeting.kind === "almost"
          ? p.greetAlmost(greeting.left)
          : p.greet(name);
  const attention = toolbox?.attention ?? 0;

  return (
    <div className="overview home">
      <OverviewHead
        name={name}
        picture={picture}
        report={report}
        extender={games.active?.scriptExtender ?? t.scriptExtender}
        greeting={words}
      />
      <VersionChanges report={report} onTasks={open} />
      <div className="home-main">
        <OverviewHealth
          health={health}
          forecast={forecast}
          canFixNow={book !== null && activePatch(book) !== undefined}
          onFixNow={fixNow}
          onFixYourself={fixYourself}
        />
        <div className="home-right">
          <PromiseCards
            forecast={forecast}
            continueAt={review === null ? null : r.step[review.step].title}
            onFixMine={fixMine}
            onFixOne={fixOne}
            onContinue={() => onOpen("review")}
          />
          <WaitTiles waits={waits} onEverything={open} />
        </div>
      </div>
      {fixing !== null && (
        <TileRunSheet
          tile={fixing}
          report={report}
          input={forecastInput}
          onClose={() => runPanel.dispatch({ type: "close" })}
        />
      )}
      {everything && (
        <HomeSheet wide title={n.allTitle} onClose={() => setEverything(false)}>
          <TaskAside>
            <VersionChangesNames report={report} />
            <PinnedSection />
            <GameChecksLine report={report} />
            <NextUp
              report={report}
              toolboxAttention={attention}
              onAll={() => openList.current?.scrollIntoView({ behavior: "smooth", block: "start" })}
            />
            <div ref={openList}>
              <OpenWork report={report} />
            </div>
          </TaskAside>
        </HomeSheet>
      )}
    </div>
  );
}
