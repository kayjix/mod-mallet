import {
  Bandage,
  ClipboardCheck,
  Combine,
  Image as ImageIcon,
  Layers,
  LayoutDashboard,
  Library,
  Map as MapIcon,
  MapPinned,
  Route,
  Settings,
  Toolbox,
} from "lucide-react";
import type { ReactNode } from "react";
import { useSession } from "./Actions";
import { useGameArt } from "./AllGames";
import type { Counts } from "./arrange";
import { catalogueTexts } from "./catalogue-texts";
import type { Games } from "./games";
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
import { usePinned } from "./pinned-list";
import { pinnedTexts } from "./pinned-texts";
import { PinIcon } from "./pins";
import { placeFileTexts } from "./place-file-texts";
import { useReviewTexts } from "./review-texts";
import { ScanProgressView } from "./scan-progress";
import { scanTexts } from "./scan-texts";
import { Count } from "./ui/controls";
import { Term } from "./ui/glossary";
import type { TermId } from "./ui/glossary-texts";
import { Icon } from "./ui/icon";
import type { ViewName } from "./views";

interface NavEntry {
  name: ViewName;
  label: string;
  icon: ReactNode;
  /** A number, or a dot for something waiting without a count. */
  badge?: number | "dot" | null;
  /** What the badge means: said for a dot, shown on the pointer for a number. */
  badgeLabel?: string;
  /** The word of the label that has an explanation. */
  term?: TermId;
}

interface SidebarProps {
  view: ViewName;
  onView: (view: ViewName) => void;
  disabled: boolean;
  counts: Counts | null;
  health: Health | null;
  report: RenderedReport | null;
  toolbox: RenderedToolbox | null;
  t: Texts;
  j: JourneyTexts;
  /** The game in use, with scanning. */
  gameCard: ReactNode;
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
  toolbox,
  t,
  j,
  gameCard,
}: SidebarProps) {
  const reviewTexts = useReviewTexts();
  const { decisions, decided, ignored, lang } = useSession();
  const c = catalogueTexts[lang];
  const assets = report === null ? null : openFileDuels(report, decisions);
  const pinned = usePinned().length;
  // Two kinds of collisions side by side (ADR 0054): placed objects on the
  // map, and files of mods for the same thing.
  const game: NavEntry[] = [
    { name: "overview", label: j.navOverview, icon: <IconOverview />, badge: counts?.tasks },
    { name: "review", label: reviewTexts.nav, icon: <IconReview /> },
    {
      name: "collisions",
      label: c.navMapCollisions,
      term: "spot",
      icon: <IconCollisions />,
      badge: health?.spots.open,
      badgeLabel: health === null ? undefined : c.navMapCollisionsBadge(health.spots.open),
    },
    {
      name: "assets",
      label: c.navAssetCollisions,
      term: "duel",
      icon: <IconAssets />,
      badge: assets,
    },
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
      term: "patch",
      icon: <IconPatch />,
      badge: (health?.spots.waiting ?? 0) > 0 ? "dot" : null,
      badgeLabel: health === null ? undefined : j.spotsWaiting(health.spots.waiting),
    },
    { name: "map", label: t.viewMap, icon: <IconMap /> },
    { name: "place", label: placeFileTexts[lang].nav, icon: <IconPlace /> },
    ...(pinned > 0
      ? [
          {
            name: "pinned" as const,
            label: pinnedTexts[lang].nav,
            icon: <PinIcon />,
            badge: pinned,
            badgeLabel: pinnedTexts[lang].button(pinned),
          },
        ]
      : []),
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
      <span className="nav-label">
        {item.term === undefined ? item.label : <Term id={item.term}>{item.label}</Term>}
      </span>
      {item.badge === "dot" ? (
        <span
          className="badge-dot"
          role="img"
          aria-label={item.badgeLabel}
          title={item.badgeLabel}
        />
      ) : (
        <Count value={item.badge} title={item.badgeLabel} />
      )}
    </button>
  );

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
        <nav>{beside.map(navButton)}</nav>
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
  scanning: boolean;
  /** Where the running scan stands, if it has said. */
  progress: ScanProgress | null;
  onScan: () => void;
  lang: Lang;
  t: Texts;
}

/** The scan button and where a running scan stands; the top bar says when the last one was. */
export function ScanBox({ scanning, progress, onScan, lang, t }: ScanBoxProps) {
  return (
    <div className="scan-box">
      <button type="button" className="primary scan-button" onClick={onScan} disabled={scanning}>
        {scanning && <LoadingMallet size={26} className="loading-inline" />}
        {scanning ? t.scanning : t.scan}
      </button>
      {scanning && progress !== null && <ScanProgressView progress={progress} lang={lang} />}
    </div>
  );
}

// Icons of the sidebar (ADR 0121): the app's one icon set.

function IconCollisions() {
  return <Icon of={Combine} className="icon" size={20} />;
}

function IconPatch() {
  return <Icon of={Bandage} className="icon" size={20} />;
}

function IconMap() {
  return <Icon of={MapIcon} className="icon" size={20} />;
}

function IconPlace() {
  return <Icon of={MapPinned} className="icon" size={20} />;
}

function IconAssets() {
  return <Icon of={ImageIcon} className="icon" size={20} />;
}

function IconPaths() {
  return <Icon of={Route} className="icon" size={20} />;
}

function IconCatalogue() {
  return <Icon of={Library} className="icon" size={20} />;
}

function IconMods() {
  return <Icon of={Layers} className="icon" size={20} />;
}

function IconReview() {
  return <Icon of={ClipboardCheck} className="icon" size={20} />;
}

function IconOverview() {
  return <Icon of={LayoutDashboard} className="icon" size={20} />;
}

function IconToolbox() {
  return <Icon of={Toolbox} className="icon" size={20} />;
}

function IconSettings() {
  return <Icon of={Settings} className="icon" size={20} />;
}
