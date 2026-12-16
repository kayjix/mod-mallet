import { Hammer, Search } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { useSession } from "./Actions";
import { useGameArt } from "./AllGames";
import { isFileDuel } from "./arrange";
import type { Games } from "./games";
import type { RenderedReport } from "./generated/rendered-report";
import type { RenderedToolbox } from "./generated/rendered-toolbox";
import { type Health, reportSpots, type Target } from "./health";
import { InfoTip } from "./info-tip";
import { useJourneyTexts } from "./journey-texts";
import { useOverviewTexts } from "./overview-texts";
import { pinsOf, spotKey } from "./patch";
import { usePinTexts } from "./pins";
import { storedReview } from "./Review";
import { askForAutomatic } from "./review-start";
import { useReviewTexts } from "./review-texts";
import { NextUp, OpenWork, TaskAside } from "./Tasks";
import { Disclosure } from "./ui/disclosure";
import { Icon } from "./ui/icon";
import { Notice, PageHeader } from "./ui/kit";
import { useNextUpTexts, useOverviewHomeTexts } from "./use-home-texts";
import "./journey.css";
import "./overview.css";
import { LoadingScreen } from "./LoadingMallet";
import { ShareReport } from "./share-report";
import { VersionChanges } from "./version-changes";

/** The pages the overview leads to. */
export type OverviewTarget = Exclude<Target, "tasks"> | "map" | "assets" | "toolbox" | "review";

/** The duels about files (textures, meshes, faces), whose home is the assets page. */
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

/** The search field of the top bar, if the app has one, else nothing. */
function globalSearchInput(): HTMLInputElement | null {
  return document.querySelector<HTMLInputElement>('[data-slot="global-search"] input');
}

/**
 * How the game in use stands, and the way to each of its pages (ADR 0048).
 * Nothing is decided here; every tile is the button to its page.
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
  const { t, ignored, decisions, ranking, patchChoices, decideSpot } = useSession();
  const j = useJourneyTexts();
  const r = useReviewTexts();
  const h = useOverviewHomeTexts();
  const n = useNextUpTexts();
  const p = usePinTexts();
  const activeId = games.choice?.active;
  const review = activeId === undefined ? null : storedReview(activeId);
  const art = useGameArt(activeId === undefined ? [] : [activeId]);
  const name = t.games.find((game) => game.id === activeId)?.name ?? games.active?.id ?? "";
  const picture = activeId === undefined ? undefined : art[activeId];
  // "Next up" is where the old Tasks page went; links that said "tasks" land here.
  const [everything, setEverything] = useState(false);
  const nextUp = useRef<HTMLElement>(null);
  const [scrollTo, setScrollTo] = useState(0);
  useEffect(() => {
    if (scrollTo > 0) {
      nextUp.current?.scrollIntoView({ behavior: "smooth", block: "start" });
    }
  }, [scrollTo]);
  const showOpen = () => {
    setEverything(true);
    setScrollTo((before) => before + 1);
  };
  const open = (view: OverviewTarget | Target) => (view === "tasks" ? showOpen() : onOpen(view));

  const fixMine = () => {
    askForAutomatic();
    onOpen("review");
  };
  const fixOne = () => {
    const field = globalSearchInput();
    if (field === null) {
      onOpen("map");
    } else {
      field.focus();
    }
  };

  const banner = (
    <section
      className="panel overview-banner"
      style={picture === undefined ? undefined : { backgroundImage: `url(${picture})` }}
    >
      <div className="overview-banner-text">
        <h2>{name}</h2>
        {report !== null && (
          <span>
            {report.game.version ?? t.versionUnknown}
            {report.game.extenderVersion != null &&
              ` · ${games.active?.scriptExtender ?? t.scriptExtender} ${report.game.extenderVersion}`}
          </span>
        )}
        {report !== null && (
          <div className="overview-banner-actions">
            <button type="button" className="primary big" title={h.fixMineHint} onClick={fixMine}>
              <Icon of={Hammer} size={20} /> {h.fixMine}
            </button>
            <button type="button" className="big" title={h.fixOneHint} onClick={fixOne}>
              <Icon of={Search} size={20} /> {h.fixOne}
            </button>
            {review !== null && (
              <button type="button" className="quiet" onClick={() => onOpen("review")}>
                {h.continueAt(r.step[review.step].title)}
              </button>
            )}
          </div>
        )}
      </div>
    </section>
  );

  if (report === null || health === null) {
    return (
      <div className="stack">
        <PageHeader />
        {banner}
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

  const installed = report.installedPatch?.objects.length;
  const enabled = report.mods.filter((info) => info.enabled).length;
  const newer = report.mods.filter((info) => info.newerVersion != null).length;
  const attention = toolbox?.attention ?? 0;
  const duels = fileDuels(report).length;
  const openDuels = openFileDuels(report, decisions);
  const spotsTotal =
    health.spots.open + health.spots.kept + health.spots.waiting + health.spots.patched;
  // Spots pinned to solve by hand and still open: the way back to them.
  const pins = pinsOf(patchChoices);
  const pinned =
    pins.size === 0
      ? []
      : reportSpots(report, ignored, patchChoices).filter((each) => {
          const key = spotKey(each.spot);
          return each.state === "open" && key !== null && pins.has(key);
        });

  // Four tiles: each states what it counts in words, and the number once.
  const tiles: {
    target: OverviewTarget;
    title: string;
    value: string;
    lines: ReactNode[];
    tone?: string;
  }[] = [
    {
      target: "collisions",
      title: t.viewCollisions,
      value: String(health.spots.open),
      lines: [
        spotsTotal === 0 ? j.spotsNone : health.spots.open === 0 ? j.spotsAllDecided : j.startSpots,
      ],
      tone: health.spots.open > 0 ? "warning" : "ok",
    },
    {
      target: "assets",
      title: j.navAssets,
      value: String(openDuels),
      lines: [
        duels === 0 ? j.assetsNone : openDuels === 0 ? j.assetsAllDecided : j.startAssets,
        ranking.length > 0 ? j.assetsRanked(ranking.length) : null,
      ],
      tone: openDuels > 0 ? "warning" : duels > 0 ? "ok" : undefined,
    },
    {
      target: "patch",
      title: t.viewPatch,
      value: installed === undefined ? "–" : String(installed),
      lines: [
        installed === undefined ? j.patchNone : j.startPatch,
        health.spots.waiting > 0
          ? j.spotsWaiting(health.spots.waiting)
          : installed === undefined
            ? null
            : j.patchCurrent,
      ],
      tone: health.spots.waiting > 0 ? "warning" : undefined,
    },
    {
      target: "mods",
      title: t.viewMods,
      value: `${enabled}/${report.mods.length}`,
      lines: [newer > 0 ? j.modsNewer(newer) : null],
    },
  ];

  return (
    <div className="stack">
      <PageHeader />
      {banner}
      <VersionChanges report={report} onTasks={showOpen} />
      <HealthPanel health={health} onOpen={open} />
      <TaskAside>
        <section className="panel overview-next" ref={nextUp} aria-label={n.title}>
          <h2>{n.title}</h2>
          {pinned.length > 0 && (
            <Notice
              row
              actions={
                <button
                  type="button"
                  onClick={() => {
                    const first = pinned[0];
                    if (first !== undefined) {
                      decideSpot(first.spot);
                    }
                  }}
                >
                  {h.pinnedOpen}
                </button>
              }
            >
              {p.reportPinned(pinned.length)}
            </Notice>
          )}
          <NextUp report={report} toolboxAttention={attention} onAll={showOpen} />
          <Disclosure
            className="overview-everything"
            title={n.allTitle}
            open={everything}
            onToggle={setEverything}
          >
            <OpenWork report={report} />
          </Disclosure>
        </section>
      </TaskAside>
      <div className="overview-tiles">
        {tiles.map((tile) => (
          <button
            type="button"
            className="panel overview-tile"
            key={tile.target}
            data-tone={tile.tone}
            onClick={() => onOpen(tile.target)}
          >
            <span className="overview-tile-title">{tile.title}</span>
            <strong className="overview-tile-value">{tile.value}</strong>
            {tile.lines
              .filter((line) => line !== null)
              .map((line, index) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: the lines of a tile never move.
                <span className="overview-tile-line" key={index}>
                  {line}
                </span>
              ))}
          </button>
        ))}
      </div>
      <section className="panel overview-sources">
        <p className="meta">
          {t.scanStats({
            plugins: report.pluginsChecked,
            archives: report.archivesChecked,
            installers: report.installersChecked,
            meshes: report.meshesChecked,
          })}
        </p>
        <Disclosure className="sources" title={t.whatWasRead}>
          <dl>
            {report.locations.map(({ location, roleLabel, originLabel }) => (
              <div key={location.role}>
                <dt>{roleLabel}</dt>
                <dd>
                  <code>{location.path}</code>
                  <span className="origin">{location.found ? originLabel : t.notFound}</span>
                </dd>
              </div>
            ))}
          </dl>
        </Disclosure>
      </section>
      <ShareReport />
    </div>
  );
}

/** How many reasons the overview names. */
const REASON_LIMIT = 4;

/**
 * The health of the setup: a verdict in words, a score, and the few
 * reasons that lower it most, each with the way to where it is dealt with.
 */
function HealthPanel({ health, onOpen }: { health: Health; onOpen: (view: Target) => void }) {
  const o = useOverviewTexts();
  const reasons = health.reasons.slice(0, REASON_LIMIT);
  const notes = [
    health.incomplete ? o.incomplete : null,
    health.setAside > 0 ? o.setAside(health.setAside) : null,
    health.advice > 0 ? o.adviceNotCounted(health.advice) : null,
  ].filter((note): note is string => note !== null);

  return (
    <section className="panel health" data-verdict={health.verdict}>
      <div className="health-verdict">
        <ScoreRing score={health.score} />
        <div className="health-words">
          <h2>
            {o.verdict[health.verdict]} <InfoTip text={[o.howCountedText, ...notes].join(" ")} />
          </h2>
          <p>{o.verdictNote[health.verdict]}</p>
        </div>
      </div>
      <div className="health-reasons">
        <h3>{o.reasonsTitle}</h3>
        {reasons.length === 0 ? (
          <p className="aside">{o.nothingLowers}</p>
        ) : (
          <ul>
            {reasons.map((reason) => (
              <li key={reason.key} className="health-reason" data-impact={reason.impact}>
                <span className="impact-chip" data-impact={reason.impact}>
                  {o.impact[reason.impact]}
                </span>
                <span className="health-reason-text">
                  {reason.kind === "open-spots"
                    ? o.reasonOpenSpots
                    : reason.kind === "waiting-spots"
                      ? o.reasonWaitingSpots
                      : o.reasonFindings(reason.title, reason.count)}
                </span>
                <span className="health-points">{o.points(Math.round(reason.points))}</span>
                <button type="button" className="small" onClick={() => onOpen(reason.target)}>
                  {o.go[reason.target]}
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  );
}

/** The score as a ring that fills up to it. */
export function ScoreRing({ score }: { score: number }) {
  const o = useOverviewTexts();
  const radius = 42;
  const length = 2 * Math.PI * radius;
  return (
    <div className="score-ring" role="img" aria-label={`${score} ${o.scoreOf}`}>
      <svg viewBox="0 0 100 100" aria-hidden="true">
        <circle className="score-track" cx="50" cy="50" r={radius} />
        <circle
          className="score-fill"
          cx="50"
          cy="50"
          r={radius}
          strokeDasharray={`${(length * score) / 100} ${length}`}
          transform="rotate(-90 50 50)"
        />
      </svg>
      <span className="score-value">
        <strong>{score}</strong>
        <span>{o.scoreOf}</span>
      </span>
    </div>
  );
}
