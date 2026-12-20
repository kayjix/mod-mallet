// The shell's top bar (ADR 0121): a slim bar above the page, not in the
// logo's corner. At its left Back and Forward as in a browser and the
// breadcrumb (page, place, spot); in its middle the global search; at its right the patch the decisions go to, the mod
// manager and where the scan stands. The sidebar keeps only the pages and
// the game's card.

import { ChevronRight } from "lucide-react";
import { Fragment, type ReactNode } from "react";
import { type PatchAt, useSession } from "./Actions";
import { type CrumbPlace, crumbsOf } from "./breadcrumb";
import { catalogueTexts } from "./catalogue-texts";
import { EditingChip } from "./editing-chip";
import type { RenderedLink } from "./generated/rendered-link";
import type { RenderedToolbox } from "./generated/rendered-toolbox";
import { GlobalSearch } from "./global-search";
import type { Texts } from "./i18n";
import { journeyTexts } from "./journey-texts";
import { LoadingMallet } from "./LoadingMallet";
import { NavSteps } from "./nav-bar";
import { pathsBetweenTexts } from "./paths-between-texts";
import { PinnedButton } from "./pinned-list";
import { pinnedTexts } from "./pinned-texts";
import { placeFileTexts } from "./place-file-texts";
import { useReviewTexts } from "./review-texts";
import { showsRunningSign } from "./run-lifecycle";
import { useRunPanel } from "./run-panel";
import { topBarTexts } from "./topbar-texts";
import { Icon } from "./ui/icon";
import { registerPageActionsSlot } from "./ui/page-actions";
import { useRunFeedbackTexts } from "./use-run-feedback-texts";
import type { ViewName } from "./views";
import "./topbar.css";

/** The names of the pages, as the sidebar and the top bar say them. */
export function usePageLabels(): Record<ViewName, string> {
  const { lang, t } = useSession();
  const review = useReviewTexts();
  const c = catalogueTexts[lang];
  return {
    games: journeyTexts[lang].navGames,
    overview: journeyTexts[lang].navOverview,
    review: review.nav,
    collisions: c.navMapCollisions,
    patch: t.viewPatch,
    map: t.viewMap,
    assets: c.navAssetCollisions,
    paths: pathsBetweenTexts[lang].nav,
    catalogue: c.nav,
    mods: t.viewMods,
    toolbox: t.viewToolbox,
    settings: t.viewSettings,
    places: t.viewSettings,
    place: placeFileTexts[lang].nav,
    pinned: pinnedTexts[lang].nav,
  };
}

/** The way to where the user is: the page, the place, the spot. */
export function Breadcrumb({ crumbs }: { crumbs: string[] }) {
  const { lang } = useSession();
  return (
    <nav className="breadcrumb" aria-label={topBarTexts[lang].youAreHere}>
      <ol>
        {crumbs.map((crumb, index) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: the crumbs are a path; their place is their identity
          <Fragment key={index}>
            {index > 0 && <Icon of={ChevronRight} className="breadcrumb-sep" size={14} />}
            <li aria-current={index === crumbs.length - 1 ? "page" : undefined}>{crumb}</li>
          </Fragment>
        ))}
      </ol>
    </nav>
  );
}

/** Where the global search sits; the slot keeps the room, the search fills it. */
export function GlobalSearchSlot({ children }: { children?: ReactNode }) {
  return (
    <div className="topbar-search" data-slot="global-search">
      {children}
    </div>
  );
}

interface ManagerStatusProps {
  toolbox: RenderedToolbox | null;
  link: RenderedLink | null;
  disabled: boolean;
  onOpen: () => void;
  t: Texts;
}

/**
 * The mod manager at a glance: whether it runs, and how Mod Mallet's link
 * into it stands. Whichever tool of the toolbox is a mod manager is shown,
 * so another manager needs no change here.
 */
export function ManagerStatus({ toolbox, link, disabled, onOpen, t }: ManagerStatusProps) {
  const manager = toolbox?.tools.find((tool) => tool.tool.group === "mod-manager");
  if (manager === undefined) {
    return null;
  }
  const bridge = toolbox?.tools.find((tool) => tool.tool.group === "manager-link");
  const running = manager.tool.state === "ready";
  const state =
    manager.tool.state === "missing"
      ? t.managerMissing
      : running
        ? t.managerRunning
        : t.managerOffline;
  let linkLine: string | null = null;
  let tone: "ok" | "warning" | "muted" = running ? "ok" : "warning";
  if (bridge !== undefined && manager.tool.state !== "missing") {
    if (bridge.tool.state === "missing") {
      linkLine = t.managerLinkMissing;
      tone = "warning";
    } else if (link?.restartNeeded) {
      linkLine = t.managerLinkRestart;
      tone = "warning";
    } else if (bridge.tool.state === "outdated") {
      linkLine = t.managerLinkOutdated;
      tone = "warning";
    } else if (running) {
      linkLine = t.managerLinkReady(bridge.tool.version ?? null);
    }
  }
  if (manager.tool.state === "missing") {
    tone = "muted";
  }
  return (
    <button
      type="button"
      className="manager-status"
      data-tone={tone}
      title={[`${manager.name}: ${state}`, link?.message, linkLine]
        .filter((line) => line != null && line !== "")
        .join("\n")}
      disabled={disabled}
      onClick={onOpen}
    >
      <span className="manager-dot" aria-hidden="true" />
      <span className="manager-text">
        <strong>{manager.name}</strong>
      </span>
    </button>
  );
}

/** How long ago, in the user's language: "5 min ago"; the exact time is in a tooltip. */
function relativeTime(at: number, lang: string): string {
  const minutes = Math.round((at - Date.now()) / 60_000);
  const format = new Intl.RelativeTimeFormat(lang, { numeric: "auto", style: "short" });
  if (Math.abs(minutes) < 60) {
    return format.format(Math.min(minutes, 0), "minute");
  }
  const hours = Math.round(minutes / 60);
  if (Math.abs(hours) < 48) {
    return format.format(hours, "hour");
  }
  return format.format(Math.round(hours / 24), "day");
}

/** Where the scan stands: running, or when the last one was, and whether Mod Mallet scans by itself. */
export function ScanStatus({
  scannedAt,
  scanning,
  live,
}: {
  scannedAt: number | null;
  scanning: boolean;
  live: boolean;
}) {
  const { lang, t } = useSession();
  const w = topBarTexts[lang];
  return (
    <span className="scan-status" role="status">
      {scanning ? (
        <>
          <LoadingMallet size={18} className="loading-inline" />
          {w.scanning}
        </>
      ) : scannedAt === null ? (
        w.neverScanned
      ) : (
        <span
          title={`${w.lastScan}: ${new Date(scannedAt * 1000).toLocaleString(lang, {
            dateStyle: "short",
            timeStyle: "short",
          })}`}
        >
          {relativeTime(scannedAt * 1000, lang)}
        </span>
      )}
      {live && (
        <span
          className="live-dot"
          role="img"
          title={`${t.liveShort}. ${t.liveNote}`}
          aria-label={t.liveShort}
        />
      )}
    </span>
  );
}

interface TopBarProps {
  place: CrumbPlace;
  canBack: boolean;
  canForward: boolean;
  onBack: () => void;
  onForward: () => void;
  from: PatchAt | null;
  onReturn: (at: PatchAt) => void;
  toolbox: RenderedToolbox | null;
  link: RenderedLink | null;
  onOpenToolbox: () => void;
  scannedAt: number | null;
  scanning: boolean;
  live: boolean;
  /** Opens the run that goes on, where it is shown. */
  onOpenRun: () => void;
}

/** The small sign that a run goes on in the background; it opens the run again. */
function RunningSign({ view, onOpen }: { view: ViewName; onOpen: () => void }) {
  const panel = useRunPanel();
  const words = useRunFeedbackTexts();
  if (!showsRunningSign(panel, { fromTile: panel.tile !== null }, view)) {
    return null;
  }
  return (
    <button
      type="button"
      className="running-sign quiet small"
      title={words.runningSign}
      aria-label={words.runningSign}
      onClick={onOpen}
    >
      <span className="running-sign-dot" aria-hidden="true" />
      {words.runningSignShort}
    </button>
  );
}

/** The slim bar above the page. */
export function TopBar(props: TopBarProps) {
  const { lang, t } = useSession();
  const labels = usePageLabels();
  return (
    <header className="topbar">
      <NavSteps
        lang={lang}
        canBack={props.canBack}
        canForward={props.canForward}
        onBack={props.onBack}
        onForward={props.onForward}
        from={props.from}
        onReturn={props.onReturn}
      />
      <Breadcrumb crumbs={crumbsOf(props.place, labels[props.place.view])} />
      <div className="topbar-actions" data-slot="page-actions" ref={registerPageActionsSlot} />
      <GlobalSearchSlot>
        <GlobalSearch />
      </GlobalSearchSlot>
      <div className="topbar-end">
        <PinnedButton />
        <EditingChip />
        <RunningSign view={props.place.view} onOpen={props.onOpenRun} />
        <ManagerStatus
          toolbox={props.toolbox}
          link={props.link}
          disabled={false}
          onOpen={props.onOpenToolbox}
          t={t}
        />
        <ScanStatus scannedAt={props.scannedAt} scanning={props.scanning} live={props.live} />
      </div>
    </header>
  );
}
