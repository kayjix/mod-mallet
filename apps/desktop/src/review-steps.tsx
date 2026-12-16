// The steps of "Step by step" before the collisions (ADR 0083): the
// installation with what the app is for, the assets' biggest duels in
// pictures, and a map of where the collisions are. Each shows what is at
// stake and leads to the page that has it all.

import { ArrowLeftRight, ArrowRight, ChevronRight, Swords } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { useSession } from "./Actions";
import { useCollisionStepTexts } from "./collision-step-texts";
import { isPictured } from "./compare-files";
import { duelNames, rankedSide } from "./Duels";
import type { FilePreview } from "./generated/file-preview";
import type {
  MapCell,
  MapSpot,
  RenderedDuel,
  RenderedFinding,
  RenderedReport,
} from "./generated/rendered-report";
import { Grid, type SpotLook, useWorldPicture } from "./MapView";
import {
  contentBounds,
  isShown,
  kindVariable,
  type Picked,
  startingFilter,
  type WorkKind,
} from "./map-places";
import { compareInside, KINDS_WORST_FIRST, pluginName, readableCell } from "./map-step";
import { type Cluster, openIn } from "./review-clusters";
import { useReviewStepTexts } from "./review-step-texts";
import { useReviewTexts } from "./review-texts";
import { FindingRow } from "./Tasks";
import { Icon } from "./ui/icon";
import { Chip, Notice, Tabs } from "./ui/kit";
import "./review-steps.css";

/** How many rows of a group the installation step shows before it leads to the tasks. */
const ROWS = 8;

/** The mod manager the setup is read from, by the source of its mods. */
export function managerOf(report: RenderedReport): string {
  return report.mods.some((info) => info.mod.source === "mo2") ? "Mod Organizer 2" : "Vortex";
}

/**
 * The installation (ADR 0083): who does what (Mod Mallet decides, the mod
 * manager carries out, the game shows), what this step checks and why,
 * the setup in a few numbers, and what to fix, mods and plugins apart.
 */
export function InstallStep({
  report,
  mods,
  plugins,
  onTasks,
  onMods,
}: {
  report: RenderedReport;
  /** What to fix about mods and their installers. */
  mods: RenderedFinding[];
  /** What to fix about plugins and their order. */
  plugins: RenderedFinding[];
  onTasks: () => void;
  onMods: () => void;
}) {
  const s = useReviewStepTexts();
  const manager = managerOf(report);
  const enabled = report.mods.filter((info) => info.enabled).length;
  const newer = report.mods.filter((info) => info.newerVersion != null).length;
  const loaded = report.loadOrder?.length ?? report.pluginsChecked;
  return (
    <div className="review-install">
      <ol className="review-roles">
        <li>
          <RoleIcon who="decides" />
          <strong>{s.decides}</strong>
          <span>{s.decidesNote}</span>
        </li>
        <li>
          <RoleIcon who="carries" />
          <strong>{s.carries(manager)}</strong>
          <span>{s.carriesNote}</span>
        </li>
        <li>
          <RoleIcon who="shows" />
          <strong>{s.shows}</strong>
          <span>{s.showsNote}</span>
        </li>
      </ol>
      <p className="review-purpose">{s.installPurpose}</p>
      <div className="review-tiles">
        <Tile
          value={s.modsOnValue(enabled, report.mods.length)}
          label={s.modsOn}
          onClick={onMods}
        />
        <Tile value={String(newer)} label={s.newer} onClick={onMods} />
        <Tile value={String(loaded)} label={s.plugins} />
        <Tile
          value={String(mods.length + plugins.length)}
          label={s.toFix}
          tone={mods.length + plugins.length > 0 ? "warning" : "ok"}
        />
      </div>
      {mods.length + plugins.length === 0 ? (
        <Notice tone="ok" row>
          <p>{s.nothingToFix}</p>
        </Notice>
      ) : (
        <>
          <FindingGroup title={s.groupMods} findings={mods} onMore={onTasks} />
          <FindingGroup
            title={s.groupPlugins}
            note={s.pluginsNote(manager)}
            findings={plugins}
            onMore={onTasks}
          />
        </>
      )}
    </div>
  );
}

/** A number and what it counts, as a tile; leads somewhere where it can. */
function Tile({
  value,
  label,
  tone,
  onClick,
}: {
  value: string;
  label: string;
  tone?: "ok" | "warning";
  onClick?: () => void;
}) {
  const body = (
    <>
      <strong className="review-tile-value">{value}</strong>
      <span className="review-tile-label">{label}</span>
    </>
  );
  return onClick === undefined ? (
    <div className="review-tile" data-tone={tone}>
      {body}
    </div>
  ) : (
    <button type="button" className="review-tile" data-tone={tone} onClick={onClick}>
      {body}
    </button>
  );
}

/** A group of findings with its count, the first few, and the way to all of them. */
function FindingGroup({
  title,
  note,
  findings,
  onMore,
}: {
  title: string;
  note?: string;
  findings: RenderedFinding[];
  onMore: () => void;
}) {
  const r = useReviewTexts();
  if (findings.length === 0) {
    return null;
  }
  return (
    <section className="review-group">
      <header className="review-group-head">
        <h4>{title}</h4>
        <Chip tone="warning">{findings.length}</Chip>
        {note !== undefined && <span className="aside">{note}</span>}
        <span className="spacer" />
        {findings.length > ROWS && (
          <button type="button" className="small quiet" onClick={onMore}>
            {r.toTasks} <Icon of={ArrowRight} />
          </button>
        )}
      </header>
      <ul className="review-findings">
        {findings.slice(0, ROWS).map((rendered) => (
          <FindingRow key={rendered.finding.id} rendered={rendered} />
        ))}
      </ul>
    </section>
  );
}

/** The sign of who does what: a mallet, a box, a screen. */
function RoleIcon({ who }: { who: "decides" | "carries" | "shows" }) {
  return (
    <svg className="review-role-icon" viewBox="0 0 24 24" aria-hidden="true">
      {who === "decides" && (
        <>
          <path d="M4 20l9-9" />
          <rect x="11" y="3" width="9" height="6" rx="1.5" transform="rotate(45 15.5 6)" />
        </>
      )}
      {who === "carries" && (
        <>
          <path d="M3 8l9-5 9 5v8l-9 5-9-5z" />
          <path d="M3 8l9 5 9-5M12 13v8" />
        </>
      )}
      {who === "shows" && (
        <>
          <rect x="3" y="4" width="18" height="13" rx="2" />
          <path d="M10 8.5l5 2.5-5 2.5zM8 21h8" />
        </>
      )}
    </svg>
  );
}

/** How many of the biggest open duels the assets step shows in pictures. */
const BIGGEST = 6;

/**
 * The assets (ADR 0083): what an asset collision is, how many are
 * decided, the biggest open ones with a picture of each side, and the
 * way to the page where they are decided.
 */
export function AssetsStep({
  duels,
  onOpen,
}: {
  /** Every duel of files, decided or not. */
  duels: RenderedDuel[];
  onOpen: () => void;
}) {
  const s = useReviewStepTexts();
  const { decisions } = useSession();
  const open = duels.filter((rendered) => decisions[rendered.duel.id] === undefined);
  const decided = duels.length - open.length;
  const size = (rendered: RenderedDuel) =>
    rendered.duel.topics.reduce((sum, topic) => sum + topic.count, 0);
  const biggest = [...open].sort((a, b) => size(b) - size(a)).slice(0, BIGGEST);
  return (
    <div className="review-assets">
      <p className="review-purpose">{s.assetsPurpose}</p>
      <div className="review-progress">
        <div
          className="review-progress-bar"
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={Math.max(1, duels.length)}
          aria-valuenow={decided}
        >
          <span style={{ width: `${(100 * decided) / Math.max(1, duels.length)}%` }} />
        </div>
        <span>{s.assetsDecided(decided, duels.length)}</span>
        <span className="spacer" />
        <button type="button" className="primary" onClick={onOpen}>
          {s.openAssets} <Icon of={ArrowRight} />
        </button>
      </div>
      {open.length === 0 ? (
        <Notice tone="ok" row>
          <p>{s.allAssetsDecided}</p>
        </Notice>
      ) : (
        <>
          <h4 className="review-subhead">{s.biggest}</h4>
          <div className="review-duels">
            {biggest.map((rendered) => (
              <DuelCard key={rendered.duel.id} rendered={rendered} />
            ))}
          </div>
        </>
      )}
    </div>
  );
}

/** One duel as a card: a picture of each side's file, what they disagree about, and the way to compare. */
function DuelCard({ rendered }: { rendered: RenderedDuel }) {
  const s = useReviewStepTexts();
  const { api, mods, ranking, openCompare } = useSession();
  const { duel } = rendered;
  const names = duelNames(duel, mods);
  const suggested = rankedSide(duel, ranking) ?? duel.suggestion?.side ?? null;
  const path = (duel.files ?? []).map((file) => file.path).find(isPictured) ?? null;
  const [preview, setPreview] = useState<FilePreview | null>(null);
  useEffect(() => {
    setPreview(null);
    if (path === null) {
      return;
    }
    let outdated = false;
    api
      .filePreview(path)
      .then((found) => {
        if (!outdated) {
          setPreview(found);
        }
      })
      .catch(() => {});
    return () => {
      outdated = true;
    };
  }, [api, path]);
  // The last two versions: the one the game shows now last.
  const versions = (preview?.versions ?? []).slice(-2);
  return (
    <article className="review-duel">
      <div className="review-duel-pictures">
        {versions.length === 0 ? (
          // Files without a picture: their names, the first few.
          <ul className="review-duel-files">
            {(duel.files ?? []).slice(0, 3).map((file) => (
              <li key={file.path}>
                <code>{file.path.split("/").pop()}</code>
              </li>
            ))}
            {(duel.files ?? []).length === 0 && <li className="aside">{s.noPicture}</li>}
          </ul>
        ) : (
          versions.map((version, index) => (
            <figure key={version.archive ?? version.provider?.id ?? index}>
              {version.image == null ? (
                <div className="review-duel-empty">{s.noPicture}</div>
              ) : (
                <img src={version.image} alt={version.provider?.name ?? version.archive ?? ""} />
              )}
              {index === versions.length - 1 && (
                <span className="review-duel-badge">{s.inGame}</span>
              )}
              <figcaption>{version.provider?.name ?? version.archive ?? s.loose}</figcaption>
            </figure>
          ))
        )}
      </div>
      <strong className="review-duel-names">
        {names[0]} <Icon of={Swords} /> {names[1]}
      </strong>
      <span className="aside">{rendered.topicLabels.join(" · ")}</span>
      <div className="review-duel-foot">
        {suggested === 0 || suggested === 1 ? (
          <Chip tone="info">{s.suggested(names[suggested])}</Chip>
        ) : (
          <span />
        )}
        <button type="button" className="small" onClick={() => openCompare(duel.id)}>
          {s.compare} <Icon of={ChevronRight} />
        </button>
      </div>
    </article>
  );
}

/** One place of the review that has a spot on the map. */
interface StepPlace {
  key: string;
  spot: MapSpot;
  kind: WorkKind;
  decided: boolean;
  /** The two mods, plugin names without their ending. */
  mods: [string, string];
  /** The world's name where it lies in one the map has, else null. */
  world: string | null;
  /** What to call it: the interior's name to read, else the world's. */
  name: string;
}

/** The map shows no cells of mods, only the places. */
const NO_CELLS: MapCell[] = [];

/** How many interiors the list shows before "show all". */
const INSIDE_ROWS = 6;

/** The room the map leaves around the land, in pixels. */
const MAP_PADDING = 24;

/** How high the map may be, in pixels. */
const MAP_HEIGHTS = { least: 320, most: 560 };

/**
 * The world map (ADR 0083): the Map page's own map of a world, with a
 * point for each place of the review, coloured by its kind, open ones
 * large and decided ones small. The main world comes first, the others
 * are a click away; the places inside are a short list. A point leads to
 * its place.
 */
export function MapStep({
  report,
  clusters,
  onPlace,
  onMap,
}: {
  report: RenderedReport;
  clusters: Cluster[];
  onPlace: (key: string) => void;
  onMap: () => void;
}) {
  const s = useReviewStepTexts();
  const c = useCollisionStepTexts();
  const worlds = report.map.worlds;
  const places = useMemo(() => {
    const found: StepPlace[] = [];
    for (const cluster of clusters) {
      const spot = cluster.spots[0]?.item.spot;
      if (spot === undefined) {
        continue;
      }
      const { location } = spot;
      const named =
        location.type === "interior"
          ? null
          : (worlds.find((candidate) => (candidate.children ?? []).includes(location.world))
              ?.name ?? location.world);
      found.push({
        key: cluster.key,
        spot,
        kind: cluster.kind,
        decided: openIn(cluster) === 0,
        mods: [pluginName(cluster.plugins[0]), pluginName(cluster.plugins[1])],
        world: worlds.some((candidate) => candidate.name === named) ? named : null,
        name: readableCell(location.type === "interior" ? location.cell : location.world),
      });
    }
    return found;
  }, [clusters, worlds]);

  // The worlds with places, the game's main world first as the report has them.
  const choices = useMemo(
    () =>
      worlds
        .map((world) => ({
          world,
          places: places.filter((place) => place.world === world.name),
        }))
        .filter((choice) => choice.places.length > 0),
    [worlds, places],
  );
  const [chosen, setChosen] = useState<string | null>(null);
  const current = choices.find((choice) => choice.world.name === chosen) ?? choices[0];
  const inside = useMemo(
    () =>
      places
        .filter((place) => place.world === null)
        .map((place) => ({ ...place, place: place.name }))
        .sort(compareInside),
    [places],
  );

  const [hover, setHover] = useState<Picked | null>(null);
  const bySpot = useMemo(
    () => new Map(places.map((place) => [place.spot, place] as const)),
    [places],
  );
  const look = useCallback(
    (spot: MapSpot): SpotLook => {
      const place = bySpot.get(spot);
      return { kind: place?.kind ?? "overlap", decided: place?.decided ?? false };
    },
    [bySpot],
  );
  const world = current?.world;
  const spots = useMemo(() => (current?.places ?? []).map((place) => place.spot), [current]);
  const markers = useMemo(() => {
    const filter = startingFilter(world);
    return (world?.markers ?? []).filter((marker) => isShown(marker, filter));
  }, [world]);
  const picture = useWorldPicture(world?.name);
  // The map is as wide and high as the land is, so that no empty bands are left at its sides.
  const shape = useMemo(() => {
    const area = contentBounds({ cells: NO_CELLS, markers });
    if (area !== null) {
      return (area.maxX - area.minX + 1) / (area.maxY - area.minY + 1);
    }
    return world?.terrain == null ? 1.4 : world.terrain.columns / world.terrain.rows;
  }, [markers, world]);
  const heightFor = useCallback(
    (width: number) =>
      Math.round(
        Math.min(
          MAP_HEIGHTS.most,
          Math.max(MAP_HEIGHTS.least, (width - MAP_PADDING) / shape + MAP_PADDING),
        ),
      ),
    [shape],
  );
  const seen = hover?.type === "spot" ? bySpot.get(hover.spot) : undefined;

  const [all, setAll] = useState(false);
  const listed = all ? inside : inside.slice(0, INSIDE_ROWS);
  const openInside = inside.filter((place) => !place.decided).length;

  return (
    <div className="review-map">
      <div className="review-progress">
        <span>{s.mapPurpose}</span>
        {KINDS_WORST_FIRST.filter((kind) => clusters.some((cluster) => cluster.kind === kind)).map(
          (kind) => (
            <span key={kind} className="review-map-legend">
              <span className="review-map-key" data-kind={kind} /> {c.spotKind[kind]}
            </span>
          ),
        )}
        <span className="review-map-legend">
          <span className="review-map-key" data-decided="" /> {s.legendDecided}
        </span>
        <span className="spacer" />
        <button type="button" className="small quiet" onClick={onMap}>
          {s.toMap} <Icon of={ArrowRight} />
        </button>
      </div>
      {current === undefined && inside.length === 0 && <p className="aside">{s.noPlaces}</p>}
      {current !== undefined && world !== undefined && (
        <section className="review-map-world">
          {choices.length > 1 && (
            <Tabs
              label={s.worlds}
              value={current.world.name}
              items={choices.map((choice) => ({
                id: choice.world.name,
                label: choice.world.title || choice.world.name,
                count: choice.places.filter((place) => !place.decided).length,
              }))}
              onChange={setChosen}
            />
          )}
          <div
            className="review-map-stage"
            style={{ maxWidth: Math.round((MAP_HEIGHTS.most - MAP_PADDING) * shape + MAP_PADDING) }}
          >
            <Grid
              key={world.name}
              cells={NO_CELLS}
              memory={world}
              showCells={false}
              terrain={world.terrain ?? null}
              picture={picture}
              owner={-1}
              markers={markers}
              spots={spots}
              picked={null}
              hover={hover}
              onPick={(point) => {
                const place = point?.type === "spot" ? bySpot.get(point.spot) : undefined;
                if (place !== undefined) {
                  onPlace(place.key);
                }
              }}
              onHover={setHover}
              focus={null}
              height={heightFor}
              look={look}
            />
          </div>
          <p className="review-map-seen" aria-live="polite">
            {seen !== undefined
              ? s.placeTitle(
                  `${seen.name} · ${seen.mods[0]} ⟷ ${seen.mods[1]}`,
                  c.spotKind[seen.kind],
                  seen.decided,
                )
              : hover?.type === "place"
                ? hover.marker.name
                : ""}
          </p>
        </section>
      )}
      {inside.length > 0 && (
        <section className="review-map-world">
          <h4>
            {s.interiors} <span className="count">{openInside}</span>
          </h4>
          <ul className="review-inside">
            {listed.map((place) => (
              <li key={place.key}>
                <button
                  type="button"
                  className="review-inside-row"
                  data-decided={place.decided ? "" : undefined}
                  title={s.goThere}
                  onClick={() => onPlace(place.key)}
                >
                  <span className="review-inside-place">{place.name}</span>
                  <span className="review-inside-mods">
                    <span>{place.mods[0]}</span> <Icon of={ArrowLeftRight} />{" "}
                    <span>{place.mods[1]}</span>
                  </span>
                  <Chip colour={`var(${kindVariable(place.kind)})`}>{c.spotKind[place.kind]}</Chip>
                  {place.decided && <Chip tone="ok">{s.legendDecided}</Chip>}
                </button>
              </li>
            ))}
          </ul>
          {inside.length > INSIDE_ROWS && (
            <button
              type="button"
              className="small quiet review-inside-more"
              aria-expanded={all}
              onClick={() => setAll(!all)}
            >
              {all ? s.showFewer : s.showAll(inside.length)}
            </button>
          )}
        </section>
      )}
    </div>
  );
}
