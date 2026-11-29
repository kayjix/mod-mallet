import type { ReactNode } from "react";
import { useSession } from "./Actions";
import { useGameArt } from "./AllGames";
import type { Counts } from "./arrange";
import { catalogueTexts } from "./catalogue-texts";
import { EditingChip } from "./editing-chip";
import type { Games } from "./games";
import type { RenderedLink } from "./generated/rendered-link";
import type { RenderedReport } from "./generated/rendered-report";
import type { RenderedToolbox } from "./generated/rendered-toolbox";
import type { ScanProgress } from "./generated/scan-progress";
import type { Health } from "./health";
import type { Lang, Texts } from "./i18n";
import type { JourneyTexts } from "./journey-texts";
import { LoadingMallet } from "./LoadingMallet";
import { Mallet } from "./Mallet";
import { openFileDuels } from "./Overview";
import { openPathConflicts } from "./paths-between";
import { pathsBetweenTexts } from "./paths-between-texts";
import { useReviewTexts } from "./review-texts";
import { ScanProgressView } from "./scan-progress";
import { scanTexts } from "./scan-texts";
import { sidebarFootParts, type ViewName } from "./views";

interface NavEntry {
  name: ViewName;
  label: string;
  icon: ReactNode;
  /** A number, or a dot for something waiting without a count. */
  badge?: number | "dot" | null;
  /** What the badge means: said for a dot, shown on the pointer for a number. */
  badgeLabel?: string;
}

interface SidebarProps {
  view: ViewName;
  onView: (view: ViewName) => void;
  disabled: boolean;
  counts: Counts | null;
  health: Health | null;
  report: RenderedReport | null;
  link: RenderedLink | null;
  toolbox: RenderedToolbox | null;
  t: Texts;
  j: JourneyTexts;
  /** The game in use, with scanning. */
  gameCard: ReactNode;
  /** Back and forward (ADR 0070), above the toolbox. */
  steps: ReactNode;
}

/**
 * The way to every page (ADR 0048): back to all games, the game in use,
 * its pages, and the toolbox and settings beside them. Each badge counts
 * what its page lists first, so that the numbers agree.
 */
export function Sidebar({
  view,
  onView,
  disabled,
  counts,
  health,
  report,
  link,
  toolbox,
  t,
  j,
  gameCard,
  steps,
}: SidebarProps) {
  const reviewTexts = useReviewTexts();
  const { decisions, decided, ignored, lang } = useSession();
  const c = catalogueTexts[lang];
  const assets = report === null ? null : openFileDuels(report, decisions);
  // Two kinds of collisions side by side (ADR 0054): placed objects on the
  // map, and files of mods for the same thing.
  const game: NavEntry[] = [
    { name: "overview", label: j.navOverview, icon: <IconOverview /> },
    { name: "review", label: reviewTexts.nav, icon: <IconReview /> },
    { name: "tasks", label: t.viewTasks, icon: <IconTasks />, badge: counts?.tasks },
    {
      name: "collisions",
      label: c.navMapCollisions,
      icon: <IconCollisions />,
      badge: health?.spots.open,
      badgeLabel: health === null ? undefined : c.navMapCollisionsBadge(health.spots.open),
    },
    { name: "assets", label: c.navAssetCollisions, icon: <IconAssets />, badge: assets },
    ...(report !== null &&
    ((report.pathConflicts ?? []).length > 0 ||
      (report.pathStacks ?? []).length > 0 ||
      (report.unlaidPaths ?? []).length > 0)
      ? [
          {
            name: "paths" as const,
            label: pathsBetweenTexts[lang].nav,
            icon: <IconPaths />,
            badge: openPathConflicts(report, decided.choices, ignored).length,
          },
        ]
      : []),
    {
      name: "patch",
      label: t.viewPatch,
      icon: <IconPatch />,
      badge: (health?.spots.waiting ?? 0) > 0 ? "dot" : null,
      badgeLabel: health === null ? undefined : j.spotsWaiting(health.spots.waiting),
    },
    { name: "map", label: t.viewMap, icon: <IconMap /> },
    { name: "catalogue", label: c.nav, icon: <IconCatalogue /> },
    { name: "mods", label: t.viewMods, icon: <IconMods /> },
  ];
  const beside: NavEntry[] = [
    { name: "toolbox", label: t.viewToolbox, icon: <IconToolbox />, badge: toolbox?.attention },
    { name: "settings", label: t.viewSettings, icon: <IconSettings /> },
  ];
  const navButton = (item: NavEntry) => (
    <button
      type="button"
      key={item.name}
      className="nav-item"
      aria-current={view === item.name ? "page" : undefined}
      disabled={disabled}
      onClick={() => onView(item.name)}
    >
      {item.icon}
      <span className="nav-label">{item.label}</span>
      {item.badge === "dot" ? (
        <span
          className="badge-dot"
          role="img"
          aria-label={item.badgeLabel}
          title={item.badgeLabel}
        />
      ) : (
        item.badge != null &&
        item.badge > 0 && (
          <span className="badge" title={item.badgeLabel}>
            {item.badge}
          </span>
        )
      )}
    </button>
  );

  const foot = sidebarFootParts(view, disabled);
  return (
    <aside className="sidebar">
      <div className="brand">
        <Mallet />
        {/* The name leads to the start page with all games; the logo is only for fun. */}
        <button
          type="button"
          className="brand-name brand-home"
          aria-current={view === "games" ? "page" : undefined}
          title={j.brandHint}
          disabled={disabled}
          onClick={() => onView("games")}
        >
          Mod Mallet
        </button>
      </div>
      {gameCard}
      <nav>{game.map(navButton)}</nav>
      <div className="nav-bottom">
        {steps}
        <nav>{beside.map(navButton)}</nav>
      </div>
      {/* The foot is the shell's, the same on every page: the patch that decisions go to
          (ADR 0070) above the mod manager's line. Pages do not draw their own. */}
      <div className="sidebar-foot">
        {foot.includes("patch") && <EditingChip />}
        {foot.includes("manager") && (
          <ManagerStatus
            toolbox={toolbox}
            link={link}
            disabled={disabled}
            onOpen={() => onView("toolbox")}
            t={t}
          />
        )}
      </div>
    </aside>
  );
}

interface GameCardProps {
  games: Games;
  /** Whether the overview is the page shown. */
  current: boolean;
  disabled: boolean;
  onOpen: () => void;
  t: Texts;
  j: JourneyTexts;
  lang: Lang;
  /** Scanning, below the game's name. */
  children: ReactNode;
}

/** The game in use: its picture and name, which lead to its overview, and scanning. */
export function GameCard({
  games,
  current,
  disabled,
  onOpen,
  t,
  j,
  lang,
  children,
}: GameCardProps) {
  const activeId = games.choice?.active;
  const art = useGameArt(activeId === undefined ? [] : [activeId]);
  const picture = activeId === undefined ? undefined : art[activeId];
  const name = t.games.find((game) => game.id === activeId)?.name ?? "";
  const quip = activeId === undefined ? undefined : scanTexts[lang].quips[activeId];
  return (
    <div className="side-game">
      <button
        type="button"
        className="side-game-head"
        aria-current={current ? "page" : undefined}
        title={j.gameCardHint}
        disabled={disabled || activeId === undefined}
        onClick={onOpen}
      >
        <span
          className="side-game-art"
          style={picture === undefined ? undefined : { backgroundImage: `url(${picture})` }}
          aria-hidden="true"
        >
          {picture === undefined && name.slice(0, 1)}
        </span>
        <span className="side-game-words">
          <span className="brand-tagline">{scanTexts[lang].hammeringOn}</span>
          <span className="side-game-name">{name}</span>
          {quip !== undefined && <span className="side-game-quip">{quip}</span>}
        </span>
      </button>
      {children}
    </div>
  );
}

interface ScanBoxProps {
  scannedAt: number | null;
  live: boolean;
  scanning: boolean;
  /** Where the running scan stands, if it has said. */
  progress: ScanProgress | null;
  onScan: () => void;
  lang: Lang;
  t: Texts;
}

/** The scan button, where a running scan stands, when the last scan was, and whether Mod Mallet scans by itself. */
export function ScanBox({ scannedAt, live, scanning, progress, onScan, lang, t }: ScanBoxProps) {
  return (
    <div className="scan-box">
      <button type="button" className="primary scan-button" onClick={onScan} disabled={scanning}>
        {scanning && <LoadingMallet size={26} className="loading-inline" />}
        {scanning ? t.scanning : t.scan}
      </button>
      {scanning && progress !== null && <ScanProgressView progress={progress} lang={lang} />}
      {scannedAt !== null && !(scanning && progress !== null) && (
        <span className="scan-when" title={new Date(scannedAt * 1000).toLocaleString(lang)}>
          {t.lastScan}:{" "}
          {new Date(scannedAt * 1000).toLocaleString(lang, {
            dateStyle: "short",
            timeStyle: "short",
          })}
        </span>
      )}
      {live && (
        <span className="live-dot" title={t.liveNote}>
          {t.liveShort}
        </span>
      )}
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
function ManagerStatus({ toolbox, link, disabled, onOpen, t }: ManagerStatusProps) {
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
      className="manager-status side-card"
      data-tone={tone}
      title={link?.message}
      disabled={disabled}
      onClick={onOpen}
    >
      <span className="manager-dot" aria-hidden="true" />
      <span className="manager-text">
        <span>
          <strong>{manager.name}</strong> · {state}
        </span>
        {linkLine !== null && <span className="manager-link">{linkLine}</span>}
      </span>
    </button>
  );
}

// Icons of the sidebar: simple strokes in the text colour.

function Icon({ children }: { children: ReactNode }) {
  return (
    <svg
      className="icon"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

function IconTasks() {
  return (
    <Icon>
      <path d="M9 6h11M9 12h11M9 18h11" />
      <path d="M4 6l1 1 2-2M4 12l1 1 2-2M4 18l1 1 2-2" />
    </Icon>
  );
}

function IconCollisions() {
  return (
    <Icon>
      <rect x="3" y="7" width="10" height="10" rx="1" />
      <rect x="11" y="4" width="10" height="10" rx="1" />
    </Icon>
  );
}

function IconPatch() {
  return (
    <Icon>
      <path d="M14 4l6 6-10 10H4v-6z" />
      <path d="M12 6l6 6" />
    </Icon>
  );
}

function IconMap() {
  return (
    <Icon>
      <path d="M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2z" />
      <path d="M9 4v14M15 6v14" />
    </Icon>
  );
}

function IconAssets() {
  return (
    <Icon>
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <circle cx="9" cy="10" r="2" />
      <path d="M21 16l-5-5-9 9" />
    </Icon>
  );
}

function IconPaths() {
  return (
    <Icon>
      <circle cx="6" cy="18" r="2" />
      <circle cx="18" cy="6" r="2" />
      <path d="M8 18h4a3 3 0 0 0 3-3v-1a3 3 0 0 1 3-3" />
      <path d="M6 16V9a3 3 0 0 1 3-3h7" />
    </Icon>
  );
}

function IconCatalogue() {
  return (
    <Icon>
      <path d="M5 4h4v16H5zM10 4h4v16h-4z" />
      <path d="M15.5 5l3.8-1 3 15.5-3.8 1z" />
    </Icon>
  );
}

function IconMods() {
  return (
    <Icon>
      <path d="M12 3l8 4-8 4-8-4z" />
      <path d="M4 12l8 4 8-4M4 17l8 4 8-4" />
    </Icon>
  );
}

function IconReview() {
  return (
    <Icon>
      <path d="M4 6h9M4 12h7M4 18h9" />
      <path d="M16 9l4 3-4 3" />
    </Icon>
  );
}

function IconOverview() {
  return (
    <Icon>
      <rect x="3" y="3" width="8" height="8" rx="1.5" />
      <rect x="13" y="3" width="8" height="5" rx="1.5" />
      <rect x="13" y="10" width="8" height="11" rx="1.5" />
      <rect x="3" y="13" width="8" height="8" rx="1.5" />
    </Icon>
  );
}

function IconToolbox() {
  return (
    <Icon>
      <rect x="3" y="8" width="18" height="12" rx="1.5" />
      <path d="M9 8V5h6v3M3 13h18M10 13v2h4v-2" />
    </Icon>
  );
}

function IconSettings() {
  return (
    <Icon>
      <circle cx="12" cy="12" r="3" />
      <path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M5.6 18.4L7 17M17 7l1.4-1.4" />
    </Icon>
  );
}
