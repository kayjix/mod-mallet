import { Minus } from "lucide-react";
import {
  type PointerEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { CopyButton, useDecisions, useSession } from "./Actions";
import type { AreaObjects } from "./generated/area-objects";
import type {
  MapCell,
  MapMarker,
  MapSpot,
  MapTerrain,
  MapWorld,
  WorldMap,
} from "./generated/rendered-report";
import type { PlaceKind, PlaceOrigin } from "./i18n";
import { MapView3D, roomBelow } from "./MapView3D";
import { type MapMode, rememberMapMode, startingMapMode } from "./map-mode";
import {
  CELL,
  type CellBounds,
  contentBounds,
  drawLabels,
  isMajor,
  isShown,
  kindOf,
  kindVariable,
  type Label,
  metres as metresBetween,
  nearest,
  ORIGINS,
  originVariable,
  type Picked,
  type Picture,
  type PlaceFilter,
  readLand,
  type Shape,
  SPOT_KINDS,
  samePick,
  shapeOf,
  spotPosition,
  spotsNear,
  startingFilter,
  tracePlace,
  type WorkKind,
} from "./map-places";
import { MapObjectActions } from "./object-actions";
import { ObjectReasonProvider } from "./object-reason";
import { pinsOf, spotKey } from "./patch";
import { usePathsMode, withPaths } from "./paths-mode";
import { drawPin, PIN_COLOUR } from "./pins";
import { type PlaceRef, placeOfMarker } from "./place-file";
import { placeFileTexts } from "./place-file-texts";
import { Select } from "./ui/controls";
import { Icon } from "./ui/icon";
import { EmptyState, PageHeader, Segmented, ToggleChip, Toolbar } from "./ui/kit";
import { ExtraViewTools } from "./view-tool-control";
import { type WorldTexts, worldTexts } from "./world-texts";

interface MapViewProps {
  map: WorldMap;
  /** The headline of each finding, to say what a spot is about. */
  headlines: Map<string, string>;
  /** A spot to show when the view opens. */
  focus: MapSpot | null;
}

/** How one collision is drawn on the map. */
export interface SpotLook {
  kind: WorkKind;
  decided: boolean;
}

/** The kinds of the worklist, the worst first. */
const WORST_FIRST: WorkKind[] = ["duplicate", "door", "overlap", "deep", "touch"];

const scanLook = (spot: MapSpot): SpotLook => ({ kind: kindOf(spot), decided: false });

/** How the grid is placed on the canvas: pixels per cell and the offset. */
interface View {
  size: number;
  x: number;
  y: number;
}

const MIN_SIZE = 1;
const MAX_SIZE = 160;

/** How close to a place or spot a click has to land, in pixels. */
const HIT = 9;

/** The key of a cell in lookups. */
const key = (x: number, y: number) => `${x},${y}`;

const cellOf = (coordinate: number) => Math.floor(coordinate / CELL);

/**
 * Where mods place objects in a worldspace, cell by cell, over the shape
 * of the land, with the places of the game's map: which are the game's,
 * which mods added, changed or removed, and where objects of two mods
 * collide. Drawn flat or as a relief in 3D.
 */
export function MapView({ map, headlines, focus }: MapViewProps) {
  const { t, lang, mapMod, decideSpot } = useSession();
  const own = worldTexts[lang];
  const focusWorld =
    focus?.location.type === "exterior"
      ? map.worlds.findIndex((world) =>
          showsWorld(world, (focus.location as { world: string }).world),
        )
      : -1;
  // The world of the spot the map was opened for, else the game's main
  // world, which comes first.
  const [worldIndex, setWorldIndex] = useState(Math.max(focusWorld, 0));
  // The mod the map was opened for, else all of them.
  const [owner, setOwner] = useState(() => (mapMod === null ? -1 : map.owners.indexOf(mapMod)));
  const [mode, setModeNow] = useState<MapMode>(startingMapMode);
  const setMode = (next: MapMode) => {
    setModeNow(next);
    rememberMapMode(next);
  };
  // The cells are a grid to pick from, not coloured by how much is in
  // them; only the cells of a mod picked above are marked.
  const showCells = owner >= 0;
  const world = map.worlds[worldIndex];
  const [filter, setFilter] = useState<PlaceFilter>(() => startingFilter(world));
  const [picked, setPicked] = useState<Picked | null>(
    focusWorld >= 0 && focus !== null ? { type: "spot", spot: focus } : null,
  );
  const [hover, setHover] = useState<Picked | null>(null);

  // A new worldspace starts with all its places shown and nothing picked.
  const chooseWorld = (index: number) => {
    setWorldIndex(index);
    setFilter(startingFilter(map.worlds[index]));
    setPicked(null);
    setHover(null);
  };

  const picture = useWorldPicture(world?.name);

  const markers = world?.markers ?? [];
  const shownMarkers = useMemo(
    () => markers.filter((marker) => isShown(marker, filter)),
    [markers, filter],
  );
  const worldSpots = useMemo(
    () =>
      map.spots.filter(
        (spot) =>
          spot.location.type === "exterior" &&
          world !== undefined &&
          showsWorld(world, spot.location.world),
      ),
    [map.spots, world],
  );
  const shownSpots = filter.collisions ? worldSpots : [];
  // The paths mode (ADR 0071), where the relief shows the objects up close.
  const [area, setArea] = useState<AreaObjects | null>(null);
  // What the patch hides, drawn as on every page (ADR 0081).
  const { decisions } = useDecisions();
  const pathsMode = usePathsMode({
    area,
    interior: false,
    hidden: decisions.hiddenObjects,
    spots: worldSpots,
    onOpen: decideSpot,
  });
  const shownPaths = useMemo(() => withPaths(pathsMode.overlay, null), [pathsMode.overlay]);

  if (world === undefined) {
    return (
      <>
        <PageHeader />
        <EmptyState>{t.mapEmpty}</EmptyState>
      </>
    );
  }
  const ownMap = picture?.meta.world === world.name ? picture : null;
  return (
    <section className="map-view">
      <PageHeader />
      <Toolbar className="controls">
        <label className="control">
          {t.mapWorld}
          <Select value={worldIndex} onChange={(event) => chooseWorld(Number(event.target.value))}>
            {worldGroups(map.worlds).map((group) => (
              <optgroup key={group.key} label={own.group[group.key](group.worlds.length)}>
                {group.worlds.map(({ world: candidate, index }) => (
                  <option key={candidate.name} value={index}>
                    {worldLabel(candidate, own)}
                  </option>
                ))}
              </optgroup>
            ))}
          </Select>
        </label>
        <label className="control">
          {t.mapMod}
          <Select value={owner} onChange={(event) => setOwner(Number(event.target.value))}>
            <option value={-1}>{t.mapAllMods}</option>
            {map.owners.map((name, index) => (
              <option key={name} value={index}>
                {name}
              </option>
            ))}
          </Select>
        </label>
        <Segmented
          label={t.mapRelief}
          items={[
            { id: "flat", label: t.mapFlat },
            { id: "relief", label: t.mapRelief },
          ]}
          value={mode}
          onChange={setMode}
        />
        <Legend />
      </Toolbar>
      <div className="map-body map-body-places">
        <PlacesPanel
          markers={markers}
          spots={worldSpots.length}
          filter={filter}
          onChange={setFilter}
        />
        {mode === "flat" ? (
          <Grid
            key={world.name}
            cells={world.cells}
            showCells={showCells}
            terrain={world.terrain ?? null}
            picture={ownMap}
            owner={owner}
            markers={shownMarkers}
            spots={shownSpots}
            picked={picked}
            hover={hover}
            onPick={setPicked}
            onHover={setHover}
            focus={focusWorld === worldIndex ? focus : null}
          />
        ) : world.terrain ? (
          <ExtraViewTools
            tools={[pathsMode.spec]}
            paths={{ paths: pathsMode.paths, show: pathsMode.show }}
          >
            <MapView3D
              key={world.name}
              world={world}
              terrain={world.terrain}
              picture={ownMap}
              owner={owner}
              showCells={showCells}
              markers={shownMarkers}
              spots={shownSpots}
              picked={picked}
              hover={hover}
              onPick={setPicked}
              onHover={setHover}
              hidden={decisions.hiddenKeys}
              objectExtra={(object, tools) => (
                // Passages named by their places in the object's reason (ADR 0102).
                <ObjectReasonProvider page={{ worlds: map.worlds }}>
                  <MapObjectActions object={object} tools={tools} place={world.name} />
                </ObjectReasonProvider>
              )}
              onArea={setArea}
              tools={pathsMode.tool}
              paths={shownPaths}
            >
              {pathsMode.legend}
            </MapView3D>
          </ExtraViewTools>
        ) : (
          <div className="map-frame map-missing">
            <p className="empty">{t.mapNoRelief}</p>
          </div>
        )}
        <Detail
          world={world}
          owners={map.owners}
          owner={owner}
          markers={markers}
          spots={worldSpots}
          headlines={headlines}
          shown={picked ?? hover}
          onPick={setPicked}
        />
      </div>
    </section>
  );
}

/** Whether the map of `world` shows `name`: the world itself or one drawn on it. */
function showsWorld(world: MapWorld, name: string): boolean {
  return world.name === name || (world.children ?? []).includes(name);
}

type WorldGroupKey = "game" | "creationClub" | "mods" | "small";

/** The worlds in the picker's groups, in order, each with its place in the list. */
function worldGroups(
  worlds: MapWorld[],
): { key: WorldGroupKey; worlds: { world: MapWorld; index: number }[] }[] {
  const order: WorldGroupKey[] = ["game", "creationClub", "mods", "small"];
  const keyOf = (world: MapWorld): WorldGroupKey =>
    world.small
      ? "small"
      : world.origin === "creationClub"
        ? "creationClub"
        : world.origin === "mod"
          ? "mods"
          : "game";
  return order
    .map((key) => ({
      key,
      worlds: worlds
        .map((world, index) => ({ world, index }))
        .filter(({ world }) => keyOf(world) === key),
    }))
    .filter((group) => group.worlds.length > 0);
}

/** A world as the picker names it: what the game calls it, and its internal name. */
function worldLabel(world: MapWorld, own: WorldTexts): string {
  const title = world.title || world.name;
  const internal =
    title.replace(/\s/g, "").toLowerCase() === world.name.toLowerCase() ? null : world.name;
  // The mod it comes with, unless the world bears the mod's name.
  const origin = world.originName ?? null;
  const mod =
    world.origin !== "game" &&
    origin !== null &&
    origin.replace(/\.es[mpl]$/i, "").toLowerCase() !== title.toLowerCase()
      ? own.from(origin)
      : null;
  return [title, internal, mod].filter((part) => part !== null).join(" · ");
}

function Legend() {
  const { t } = useSession();
  return (
    <div className="legend">
      {SPOT_KINDS.map((kind) => (
        <span key={kind} className="legend-item">
          <span className="swatch swatch-spot" data-kind={kind} /> {t.spotKinds[kind]}
        </span>
      ))}
    </div>
  );
}

/** The game's own picture of a worldspace's land, when its terrain textures are there. */
export function useWorldPicture(worldName: string | undefined): Picture | null {
  const { api } = useSession();
  const [picture, setPicture] = useState<Picture | null>(null);
  useEffect(() => {
    setPicture(null);
    if (worldName === undefined) {
      return;
    }
    let outdated = false;
    api
      .mapImage(worldName)
      .then((meta) => {
        if (meta === null || outdated) {
          return;
        }
        const image = new Image();
        image.onload = () => {
          if (!outdated) {
            setPicture({ meta, image });
          }
        };
        image.src = meta.image;
      })
      .catch(() => {});
    return () => {
      outdated = true;
    };
  }, [api, worldName]);
  return picture?.meta.world === worldName ? picture : null;
}

/** A place's outline as a small picture, for lists and the legend. */
export function PlaceIcon({
  shape,
  origin,
  kind = "overlap",
}: {
  shape: Shape;
  origin: PlaceOrigin | "spot";
  /** For a collision: its kind. */
  kind?: WorkKind;
}) {
  const fill = origin === "spot" ? `var(${kindVariable(kind)})` : `var(${originVariable(origin)})`;
  const hollow = origin === "removed";
  const common = {
    fill: hollow ? "none" : fill,
    stroke: hollow ? fill : "var(--place-edge)",
    strokeWidth: hollow ? 2 : 1.2,
  };
  return (
    <svg className="place-icon" viewBox="0 0 16 16" aria-hidden="true">
      {shape === "square" ? (
        <rect x="2.5" y="2.5" width="11" height="11" {...common} />
      ) : shape === "triangle" ? (
        <path d="M8 1.8 L14.5 13.5 L1.5 13.5 Z" {...common} />
      ) : (
        <circle cx="8" cy="8" r="6" {...common} />
      )}
    </svg>
  );
}

interface PlacesPanelProps {
  markers: MapMarker[];
  spots: number;
  filter: PlaceFilter;
  onChange: (filter: PlaceFilter) => void;
}

/** Which places are shown: by origin and by kind, with counts. */
function PlacesPanel({ markers, spots, filter, onChange }: PlacesPanelProps) {
  const { t } = useSession();
  const byOrigin = new Map<PlaceOrigin, number>();
  const byKind = new Map<PlaceKind, number>();
  for (const marker of markers) {
    byOrigin.set(marker.origin, (byOrigin.get(marker.origin) ?? 0) + 1);
    if (filter.origins.has(marker.origin)) {
      byKind.set(marker.kind, (byKind.get(marker.kind) ?? 0) + 1);
    }
  }
  const allKinds = [...new Set(markers.map((marker) => marker.kind))];
  const kinds = [...allKinds].sort(
    (a, b) =>
      (byKind.get(b) ?? 0) - (byKind.get(a) ?? 0) || t.placesKind[a].localeCompare(t.placesKind[b]),
  );
  const toggle = <T,>(set: Set<T>, value: T) => {
    const next = new Set(set);
    if (next.has(value)) {
      next.delete(value);
    } else {
      next.add(value);
    }
    return next;
  };

  return (
    <aside className="places-panel" aria-label={t.mapPlaces}>
      <h3>{t.mapPlaces}</h3>
      <ul className="places-list">
        {ORIGINS.map((origin) => (
          <li key={origin}>
            <ToggleChip
              on={filter.origins.has(origin)}
              onChange={() => onChange({ ...filter, origins: toggle(filter.origins, origin) })}
              icon={<PlaceIcon shape="circle" origin={origin} />}
              label={t.placesOrigin[origin]}
              count={byOrigin.get(origin) ?? 0}
              hint={t.placesOriginHint[origin]}
            />
          </li>
        ))}
        <li>
          <ToggleChip
            on={filter.collisions}
            onChange={() => onChange({ ...filter, collisions: !filter.collisions })}
            icon={<PlaceIcon shape="circle" origin="spot" />}
            label={t.placesCollisions}
            count={spots}
          />
        </li>
      </ul>
      {kinds.length > 0 && (
        <>
          <div className="places-all">
            <button
              type="button"
              className="link-button"
              onClick={() => onChange({ ...filter, kinds: new Set(allKinds) })}
            >
              {t.placesShowAll}
            </button>
            <button
              type="button"
              className="link-button"
              onClick={() => onChange({ ...filter, kinds: new Set() })}
            >
              {t.placesHideAll}
            </button>
          </div>
          <ul className="places-list places-kinds">
            {kinds.map((kind) => (
              <li key={kind}>
                <ToggleChip
                  on={filter.kinds.has(kind)}
                  onChange={() => onChange({ ...filter, kinds: toggle(filter.kinds, kind) })}
                  icon={<PlaceIcon shape={shapeOf(kind)} origin="game" />}
                  label={t.placesKind[kind]}
                  count={byKind.get(kind) ?? 0}
                />
              </li>
            ))}
          </ul>
        </>
      )}
    </aside>
  );
}

/** Colours read from the stylesheet, so that the map follows the theme. */
interface Palette {
  levels: string[];
  dim: string;
  spots: Record<WorkKind, string>;
  /** What is decided already. */
  decided: string;
  line: string;
  edge: string;
  places: Record<PlaceOrigin, string>;
  water: [number, number, number];
  low: [number, number, number];
  high: [number, number, number];
}

function rgb(value: string): [number, number, number] {
  const hex = value.trim().replace("#", "");
  const number = Number.parseInt(hex, 16);
  return [(number >> 16) & 255, (number >> 8) & 255, number & 255];
}

function palette(element: Element): Palette {
  const style = getComputedStyle(element);
  const colour = (name: string) => style.getPropertyValue(name).trim();
  return {
    levels: [colour("--heat-1"), colour("--heat-2"), colour("--heat-3"), colour("--heat-4")],
    dim: colour("--map-dim"),
    spots: {
      duplicate: colour(kindVariable("duplicate")),
      door: colour(kindVariable("door")),
      overlap: colour(kindVariable("overlap")),
      deep: colour(kindVariable("deep")),
      touch: colour(kindVariable("touch")),
    },
    decided: colour("--ok"),
    line: colour("--text"),
    edge: colour("--place-edge"),
    places: {
      game: colour("--place-game"),
      added: colour("--place-added"),
      changed: colour("--place-changed"),
      removed: colour("--place-removed"),
    },
    water: rgb(colour("--map-water")),
    low: rgb(colour("--map-low")),
    high: rgb(colour("--map-high")),
  };
}

/**
 * The land as an image with one pixel per height sample: water, and land
 * tinted by height and shaded as if lit from the north-west.
 */
function relief(terrain: MapTerrain, colours: Palette): HTMLCanvasElement | null {
  const land = readLand(terrain);
  if (land === null) {
    return null;
  }
  const { width, height, heights, kinds } = land;
  const at = (x: number, y: number) =>
    Math.min(height - 1, Math.max(0, y)) * width + Math.min(width - 1, Math.max(0, x));
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext("2d");
  if (context === null) {
    return null;
  }
  const image = context.createImageData(width, height);
  const span = Math.max(1, terrain.highest - terrain.lowest);
  // Game units between two samples, and both sides of a sample.
  const spacing = (CELL / terrain.samples) * 2;
  const mix = (share: number, channel: 0 | 1 | 2) =>
    colours.low[channel] + (colours.high[channel] - colours.low[channel]) * share;
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const index = y * width + x;
      const kind = kinds[index] ?? 0;
      if (kind === 0) {
        continue;
      }
      let colour: [number, number, number];
      if (kind === 1) {
        colour = colours.water;
      } else {
        const here = heights[index] ?? terrain.lowest;
        const share = (here - terrain.lowest) / span;
        // Light from the north-west: slopes facing it are brighter.
        const eastward =
          ((heights[at(x + 1, y)] ?? here) - (heights[at(x - 1, y)] ?? here)) / spacing;
        const southward =
          ((heights[at(x, y + 1)] ?? here) - (heights[at(x, y - 1)] ?? here)) / spacing;
        const shade = Math.min(1.35, Math.max(0.55, 1 - (eastward + southward) * 0.9));
        colour = [
          Math.min(255, mix(share, 0) * shade),
          Math.min(255, mix(share, 1) * shade),
          Math.min(255, mix(share, 2) * shade),
        ];
      }
      const pixel = index * 4;
      image.data[pixel] = colour[0];
      image.data[pixel + 1] = colour[1];
      image.data[pixel + 2] = colour[2];
      image.data[pixel + 3] = 255;
    }
  }
  context.putImageData(image, 0, 0);
  return canvas;
}

/**
 * The water as an image with one pixel per height sample, to lay over the
 * game's terrain picture: that shows the ground under the water.
 */
function waterOver(terrain: MapTerrain, colours: Palette): HTMLCanvasElement | null {
  const land = readLand(terrain);
  if (land === null) {
    return null;
  }
  const canvas = document.createElement("canvas");
  canvas.width = land.width;
  canvas.height = land.height;
  const context = canvas.getContext("2d");
  if (context === null) {
    return null;
  }
  const image = context.createImageData(land.width, land.height);
  for (let index = 0; index < land.kinds.length; index++) {
    if (land.kinds[index] === 1) {
      image.data.set([...colours.water, 150], index * 4);
    }
  }
  context.putImageData(image, 0, 0);
  return canvas;
}

/** The picture with the parts where the land is not known left out. */
function onLand(picture: Picture, terrain: MapTerrain): HTMLCanvasElement | null {
  const land = readLand(terrain);
  const { image, meta } = picture;
  if (land === null || image.naturalWidth === 0 || meta.columns === 0) {
    return null;
  }
  const canvas = document.createElement("canvas");
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  const context = canvas.getContext("2d");
  if (context === null) {
    return null;
  }
  context.drawImage(image, 0, 0);
  const pixels = context.getImageData(0, 0, canvas.width, canvas.height);
  const perCell = canvas.width / meta.columns;
  const north = terrain.south + terrain.rows;
  for (let row = 0; row < canvas.height; row++) {
    // Rows run from north to south, in the picture as in the land.
    const sampleRow = Math.floor(
      (north - (meta.south + meta.rows - (row + 0.5) / perCell)) * terrain.samples,
    );
    for (let column = 0; column < canvas.width; column++) {
      const sampleColumn = Math.floor(
        (meta.west + (column + 0.5) / perCell - terrain.west) * terrain.samples,
      );
      const inside =
        sampleRow >= 0 && sampleRow < land.height && sampleColumn >= 0 && sampleColumn < land.width;
      if (!inside || land.kinds[sampleRow * land.width + sampleColumn] === 0) {
        pixels.data[(row * canvas.width + column) * 4 + 3] = 0;
      }
    }
  }
  context.putImageData(pixels, 0, 0);
  return canvas;
}

interface GridProps {
  cells: MapCell[];
  /** Whether the cells with objects of mods are tinted. */
  showCells: boolean;
  terrain: MapTerrain | null;
  picture: Picture | null;
  owner: number;
  markers: MapMarker[];
  spots: MapSpot[];
  picked: Picked | null;
  hover: Picked | null;
  onPick: (picked: Picked | null) => void;
  onHover: (hover: Picked | null) => void;
  focus: MapSpot | null;
  /** The height in pixels, from the width; else as much as the window leaves. */
  height?: (width: number) => number;
  /** How a collision is drawn: its kind and whether it is decided; else by what the scan says. */
  look?: (spot: MapSpot) => SpotLook;
  /**
   * What the view is remembered by: a map opened again for the same thing
   * (a world of the report) opens on the view the user left it in.
   */
  memory?: object;
}

/** Where the view is, in cells: the cell at the middle of the canvas and the pixels a cell is. */
interface ViewState {
  size: number;
  cx: number;
  cy: number;
}

/** The views users left, by what {@link GridProps.memory} names. */
const rememberedViews = new WeakMap<object, ViewState>();

/** The view in pixels on a canvas of `width × height` over cells `bounds`. */
const pixelsOf = (state: ViewState, bounds: CellBounds, width: number, height: number): View => ({
  size: state.size,
  x: width / 2 - (state.cx - bounds.minX) * state.size,
  y: height / 2 - (bounds.maxY - state.cy) * state.size,
});

/** The view in cells; it does not change when the canvas or the bounds do. */
const stateOf = (view: View, bounds: CellBounds, width: number, height: number): ViewState => ({
  size: view.size,
  cx: bounds.minX + (width / 2 - view.x) / view.size,
  cy: bounds.maxY - (height / 2 - view.y) / view.size,
});

/**
 * The flat map of a worldspace: its land, the game's places, the collisions,
 * panned and zoomed. The Map page and the review's world map draw it.
 */
export function Grid({
  cells,
  showCells,
  terrain,
  picture,
  owner,
  markers,
  spots,
  picked,
  hover,
  onPick,
  onHover,
  focus,
  height: fixedHeight,
  look = scanLook,
  memory,
}: GridProps) {
  const { t, patchChoices } = useSession();
  // Spots pinned to solve later get a pushpin (ADR 0050).
  const pins = useMemo(() => pinsOf(patchChoices), [patchChoices]);
  const canvas = useRef<HTMLCanvasElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ width: 800, height: 600 });
  const { width, height } = size;

  const spotsByCell = useMemo(() => {
    const found = new Map<string, MapSpot[]>();
    for (const spot of spots) {
      if (spot.location.type === "exterior") {
        const at = key(spot.location.x, spot.location.y);
        found.set(at, [...(found.get(at) ?? []), spot]);
      }
    }
    return found;
  }, [spots]);
  // Every cell of the land is on the map, not only those with objects of mods.
  const bounds = useMemo(() => {
    const xs = cells.map((cell) => cell.x);
    const ys = cells.map((cell) => cell.y);
    for (const marker of markers) {
      xs.push(cellOf(marker.position[0]));
      ys.push(cellOf(marker.position[1]));
    }
    if (picture !== null) {
      xs.push(picture.meta.west, picture.meta.west + picture.meta.columns - 1);
      ys.push(picture.meta.south, picture.meta.south + picture.meta.rows - 1);
    } else if (terrain !== null) {
      xs.push(terrain.west, terrain.west + terrain.columns - 1);
      ys.push(terrain.south, terrain.south + terrain.rows - 1);
    }
    if (xs.length === 0) {
      xs.push(0);
      ys.push(0);
    }
    return {
      minX: Math.min(...xs),
      maxX: Math.max(...xs),
      minY: Math.min(...ys),
      maxY: Math.max(...ys),
    };
  }, [cells, markers, picture, terrain]);

  // The land is drawn once per worldspace and then scaled with the view.
  const [land, setLand] = useState<HTMLCanvasElement | null>(null);
  const [water, setWater] = useState<HTMLCanvasElement | null>(null);
  useEffect(() => {
    if (terrain === null || canvas.current === null) {
      setLand(null);
      setWater(null);
      return;
    }
    const colours = palette(canvas.current);
    setLand(relief(terrain, colours));
    setWater(waterOver(terrain, colours));
  }, [terrain]);
  // The game's picture only where there is land: some worlds' pictures are
  // filled with a flat colour around it, as Blackreach's with green.
  const [pictureOnLand, setPictureOnLand] = useState<HTMLCanvasElement | null>(null);
  useEffect(() => {
    setPictureOnLand(picture === null || terrain === null ? null : onLand(picture, terrain));
  }, [picture, terrain]);

  // The view opens on where the places and mods' cells are, which can be a
  // small part of the world's grid.
  const fit = useCallback((): View => {
    const area = contentBounds({ cells, markers }) ?? bounds;
    const columns = area.maxX - area.minX + 1;
    const rows = area.maxY - area.minY + 1;
    const fitted = Math.max(
      MIN_SIZE,
      Math.min(MAX_SIZE, (width - 24) / columns, (height - 24) / rows),
    );
    return {
      size: fitted,
      x: (width - columns * fitted) / 2 - (area.minX - bounds.minX) * fitted,
      y: (height - rows * fitted) / 2 - (bounds.maxY - area.maxY) * fitted,
    };
  }, [bounds, cells, markers, width, height]);

  // The view is kept in cells, so that it stays where the user put it when
  // the bounds change (the picture arrives) or the window is resized. Until
  // the user pans or zooms it follows the fit.
  const restored = memory === undefined ? undefined : rememberedViews.get(memory);
  const touched = useRef(restored !== undefined);
  const [state, setState] = useState<ViewState>(
    () => restored ?? stateOf(fit(), bounds, width, height),
  );
  const view = useMemo(
    () => pixelsOf(state, bounds, width, height),
    [state, bounds, width, height],
  );
  const setView = useCallback(
    (next: View | ((current: View) => View)) =>
      setState((current) =>
        stateOf(
          typeof next === "function" ? next(pixelsOf(current, bounds, width, height)) : next,
          bounds,
          width,
          height,
        ),
      ),
    [bounds, width, height],
  );
  /** A change the user made: from now on the view stays. */
  const changeView = useCallback(
    (next: View | ((current: View) => View)) => {
      touched.current = true;
      setView(next);
    },
    [setView],
  );
  useEffect(() => {
    if (memory !== undefined && touched.current) {
      rememberedViews.set(memory, state);
    }
  }, [memory, state]);
  const drag = useRef<{ x: number; y: number; view: View; moved: boolean } | null>(null);

  // The canvas fills the space the window leaves it.
  useEffect(() => {
    const element = frame.current;
    if (element === null) {
      return;
    }
    const measure = () => {
      const width = Math.max(320, Math.floor(element.clientWidth));
      setSize({
        width,
        height: fixedHeight?.(width) ?? Math.max(240, roomBelow(element)),
      });
    };
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    window.addEventListener("resize", measure);
    measure();
    return () => {
      observer.disconnect();
      window.removeEventListener("resize", measure);
    };
  }, [fixedHeight]);

  // Start with everything in view, or close to the spot to show, and go on
  // to the next spot when there is one; the user's own view is left alone.
  const shownFocus = useRef<MapSpot | null | undefined>(undefined);
  useEffect(() => {
    const changed = shownFocus.current !== focus;
    shownFocus.current = focus;
    if (focus?.location.type === "exterior" && changed) {
      touched.current = true;
      setState({
        size: Math.max(fit().size, 22),
        cx: focus.location.x + 0.5,
        cy: focus.location.y + 0.5,
      });
    } else if (!touched.current) {
      setState(stateOf(fit(), bounds, width, height));
    }
  }, [fit, focus, bounds, width, height]);

  // Where a position of the world lies on the canvas.
  const toScreen = useCallback(
    (position: readonly number[]) => ({
      x: view.x + ((position[0] ?? 0) / CELL - bounds.minX) * view.size,
      y: view.y + (bounds.maxY + 1 - (position[1] ?? 0) / CELL) * view.size,
    }),
    [view, bounds],
  );

  /** The place, spot or cell under the pointer. */
  const pickAt = (clientX: number, clientY: number): Picked | null => {
    const rect = canvas.current?.getBoundingClientRect();
    if (rect === undefined) {
      return null;
    }
    const px = clientX - rect.left;
    const py = clientY - rect.top;
    let best: { picked: Picked; distance: number } | null = null;
    const consider = (picked: Picked, position: readonly number[]) => {
      const at = toScreen(position);
      const distance = Math.hypot(at.x - px, at.y - py);
      if (distance <= HIT && (best === null || distance < best.distance)) {
        best = { picked, distance };
      }
    };
    for (const spot of spots) {
      const at = spotPosition(spot);
      if (at !== null) {
        consider({ type: "spot", spot }, at);
      }
    }
    for (const marker of markers) {
      consider({ type: "place", marker }, marker.position);
    }
    if (best !== null) {
      return (best as { picked: Picked }).picked;
    }
    const column = Math.floor((px - view.x) / view.size);
    const row = Math.floor((py - view.y) / view.size);
    const x = bounds.minX + column;
    const y = bounds.maxY - row;
    const inside = x >= bounds.minX && x <= bounds.maxX && y >= bounds.minY && y <= bounds.maxY;
    return inside ? { type: "cell", x, y } : null;
  };

  // Drawing.
  useEffect(() => {
    const element = canvas.current;
    const context = element?.getContext("2d");
    if (element == null || context == null) {
      return;
    }
    const ratio = window.devicePixelRatio || 1;
    element.width = width * ratio;
    element.height = height * ratio;
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    const colours = palette(element);

    context.clearRect(0, 0, width, height);
    const ground = picture !== null || land !== null;
    // The relief lies under the game's picture, so that where the picture
    // has no tiles (Blackreach has few) the land is shown, not a gap.
    if (land !== null && terrain !== null) {
      context.imageSmoothingEnabled = true;
      context.drawImage(
        land,
        view.x + (terrain.west - bounds.minX) * view.size,
        view.y + (bounds.maxY - (terrain.south + terrain.rows - 1)) * view.size,
        terrain.columns * view.size,
        terrain.rows * view.size,
      );
    }
    if (picture !== null) {
      context.imageSmoothingEnabled = view.size < 8;
      context.drawImage(
        pictureOnLand ?? picture.image,
        view.x + (picture.meta.west - bounds.minX) * view.size,
        view.y + (bounds.maxY - (picture.meta.south + picture.meta.rows - 1)) * view.size,
        picture.meta.columns * view.size,
        picture.meta.rows * view.size,
      );
      if (water !== null && terrain !== null) {
        context.imageSmoothingEnabled = true;
        context.drawImage(
          water,
          view.x + (terrain.west - bounds.minX) * view.size,
          view.y + (bounds.maxY - (terrain.south + terrain.rows - 1)) * view.size,
          terrain.columns * view.size,
          terrain.rows * view.size,
        );
      }
    }
    // The grid of cells, once they are large enough to tell apart.
    if (view.size >= 6) {
      context.strokeStyle = "rgb(255 255 255 / 14%)";
      context.lineWidth = 1;
      context.beginPath();
      for (let x = bounds.minX; x <= bounds.maxX + 1; x++) {
        const px = Math.round(view.x + (x - bounds.minX) * view.size) + 0.5;
        if (px >= 0 && px <= width) {
          context.moveTo(px, Math.max(0, view.y));
          context.lineTo(
            px,
            Math.min(height, view.y + (bounds.maxY - bounds.minY + 1) * view.size),
          );
        }
      }
      for (let y = bounds.minY; y <= bounds.maxY + 1; y++) {
        const py = Math.round(view.y + (bounds.maxY + 1 - y) * view.size) + 0.5;
        if (py >= 0 && py <= height) {
          context.moveTo(Math.max(0, view.x), py);
          context.lineTo(Math.min(width, view.x + (bounds.maxX - bounds.minX + 1) * view.size), py);
        }
      }
      context.stroke();
    }
    const gap = view.size >= 8 ? 1 : 0;
    context.globalAlpha = ground ? 0.55 : 1;
    for (const cell of showCells ? cells : []) {
      const px = view.x + (cell.x - bounds.minX) * view.size;
      const py = view.y + (bounds.maxY - cell.y) * view.size;
      if (px + view.size < 0 || py + view.size < 0 || px > width || py > height) {
        continue;
      }
      const relevant = owner < 0 || cell.owners.includes(owner);
      if (!relevant && ground) {
        continue;
      }
      const level = Math.min(cell.owners.length, 4) - 1;
      context.fillStyle = relevant ? (colours.levels[level] ?? colours.dim) : colours.dim;
      context.fillRect(px, py, view.size - gap, view.size - gap);
    }
    context.globalAlpha = 1;

    // Collisions: one mark per cell from afar, each at its point up close.
    const exact = view.size >= 24;
    context.lineWidth = 1;
    if (exact) {
      // What is decided lies under what is open.
      const looks = spots
        .map((spot) => ({ spot, ...look(spot) }))
        .sort((a, b) => Number(b.decided) - Number(a.decided));
      for (const { spot, kind, decided } of looks) {
        const at = spotPosition(spot);
        if (at === null) {
          continue;
        }
        const { x, y } = toScreen(at);
        context.beginPath();
        context.arc(x, y, decided ? 3.5 : kind === "touch" ? 3.5 : 5, 0, Math.PI * 2);
        context.fillStyle = decided ? colours.decided : colours.spots[kind];
        context.fill();
        context.strokeStyle = colours.line;
        context.stroke();
        if (pins.has(spotKey(spot) ?? "")) {
          drawPin(context, x, y, PIN_COLOUR);
        }
      }
    } else {
      for (const [at, found] of spotsByCell) {
        const [x, y] = at.split(",").map(Number) as [number, number];
        if (found.length === 0) {
          continue;
        }
        const px = view.x + (x - bounds.minX + 0.5) * view.size;
        const py = view.y + (bounds.maxY - y + 0.5) * view.size;
        context.beginPath();
        const looks = found.map(look);
        const open = looks.filter((one) => !one.decided);
        const kind = WORST_FIRST.find((one) => open.some((found) => found.kind === one)) ?? "touch";
        const decided = open.length === 0;
        const scale = decided || kind === "touch" ? 0.2 : 0.3;
        context.arc(
          px,
          py,
          Math.max(decided || kind === "touch" ? 2 : 3, view.size * scale),
          0,
          Math.PI * 2,
        );
        context.fillStyle = decided ? colours.decided : colours.spots[kind];
        context.fill();
        context.strokeStyle = colours.line;
        context.stroke();
        if (found.some((spot) => pins.has(spotKey(spot) ?? ""))) {
          drawPin(context, px, py, PIN_COLOUR);
        }
      }
    }

    // The places, the game's first so that those of mods lie on top.
    const radius = Math.max(3.5, Math.min(7, view.size * 0.35));
    const order = (marker: MapMarker) => (marker.origin === "game" ? 0 : 1);
    const sorted = [...markers].sort((a, b) => order(a) - order(b));
    const labels: Label[] = [];
    for (const marker of sorted) {
      const { x, y } = toScreen(marker.position);
      if (x < -20 || y < -20 || x > width + 20 || y > height + 20) {
        continue;
      }
      // Where the game has a place a mod moved: a thin line from there.
      if (marker.movedFrom) {
        const from = toScreen(marker.movedFrom);
        context.setLineDash([3, 3]);
        context.strokeStyle = colours.places.changed;
        context.lineWidth = 1.5;
        context.beginPath();
        context.moveTo(from.x, from.y);
        context.lineTo(x, y);
        context.stroke();
        context.setLineDash([]);
      }
      tracePlace(context, shapeOf(marker.kind), x, y, radius);
      if (marker.origin === "removed") {
        context.setLineDash([2, 2]);
        context.strokeStyle = colours.places.removed;
        context.lineWidth = 2;
        context.stroke();
        context.setLineDash([]);
      } else {
        context.fillStyle = colours.places[marker.origin];
        context.fill();
        context.strokeStyle = colours.edge;
        context.lineWidth = 1.2;
        context.stroke();
      }
      const named = view.size >= 18 || (view.size >= 5 && isMajor(marker.kind));
      if (named && marker.name !== "") {
        labels.push({ x, y: y - radius - 4, text: marker.name, strong: isMajor(marker.kind) });
      }
    }
    drawLabels(context, labels);

    // What is picked and what the pointer is on.
    for (const [shown, lineWidth] of [
      [hover, 1.5],
      [picked, 3],
    ] as const) {
      if (shown === null) {
        continue;
      }
      context.strokeStyle = ground ? "#ffffff" : colours.line;
      context.lineWidth = lineWidth;
      if (shown.type === "cell") {
        context.strokeRect(
          view.x + (shown.x - bounds.minX) * view.size,
          view.y + (bounds.maxY - shown.y) * view.size,
          view.size,
          view.size,
        );
        continue;
      }
      const position = shown.type === "place" ? shown.marker.position : spotPosition(shown.spot);
      if (position === null) {
        continue;
      }
      const { x, y } = toScreen(position);
      context.beginPath();
      context.arc(x, y, radius + 5, 0, Math.PI * 2);
      context.stroke();
    }
  }, [
    cells,
    showCells,
    terrain,
    land,
    water,
    picture,
    owner,
    view,
    width,
    height,
    bounds,
    spots,
    spotsByCell,
    pins,
    markers,
    hover,
    picked,
    toScreen,
    pictureOnLand,
    look,
  ]);

  const zoom = (factor: number, aroundX = width / 2, aroundY = height / 2) => {
    changeView((current) => {
      const next = Math.max(MIN_SIZE, Math.min(MAX_SIZE, current.size * factor));
      const scale = next / current.size;
      return {
        size: next,
        x: aroundX - (aroundX - current.x) * scale,
        y: aroundY - (aroundY - current.y) * scale,
      };
    });
  };

  // Something picked elsewhere (in the details) is brought into view.
  useEffect(() => {
    if (picked === null || picked.type === "cell") {
      return;
    }
    const position = picked.type === "place" ? picked.marker.position : spotPosition(picked.spot);
    if (position === null) {
      return;
    }
    changeView((current) => {
      const { x, y } = {
        x: current.x + (position[0] / CELL - bounds.minX) * current.size,
        y: current.y + (bounds.maxY + 1 - position[1] / CELL) * current.size,
      };
      if (x > 40 && y > 40 && x < width - 40 && y < height - 40) {
        return current;
      }
      return { ...current, x: current.x + width / 2 - x, y: current.y + height / 2 - y };
    });
  }, [picked, bounds, width, height, changeView]);

  const onPointerDown = (event: PointerEvent<HTMLCanvasElement>) => {
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { x: event.clientX, y: event.clientY, view, moved: false };
  };
  const onPointerMove = (event: PointerEvent<HTMLCanvasElement>) => {
    const start = drag.current;
    if (start !== null) {
      const dx = event.clientX - start.x;
      const dy = event.clientY - start.y;
      if (Math.abs(dx) + Math.abs(dy) > 3) {
        start.moved = true;
        changeView({ ...start.view, x: start.view.x + dx, y: start.view.y + dy });
      }
      return;
    }
    const found = pickAt(event.clientX, event.clientY);
    if (!samePick(found, hover)) {
      onHover(found);
    }
  };
  const onPointerUp = (event: PointerEvent<HTMLCanvasElement>) => {
    const start = drag.current;
    drag.current = null;
    if (start !== null && !start.moved) {
      onPick(pickAt(event.clientX, event.clientY));
    }
  };

  // The wheel zooms around the pointer. React's own wheel handler cannot
  // stop the page from scrolling, so it is attached directly.
  useEffect(() => {
    const element = canvas.current;
    if (element === null) {
      return;
    }
    const onWheel = (event: WheelEvent) => {
      event.preventDefault();
      const rect = element.getBoundingClientRect();
      zoom(event.deltaY < 0 ? 1.25 : 0.8, event.clientX - rect.left, event.clientY - rect.top);
    };
    element.addEventListener("wheel", onWheel, { passive: false });
    return () => element.removeEventListener("wheel", onWheel);
  });

  return (
    <div className="map-frame" ref={frame}>
      <canvas
        className="map-canvas"
        ref={canvas}
        style={{ width, height }}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerLeave={() => onHover(null)}
      />
      <div className="map-zoom">
        <button
          type="button"
          className="map-zoom-button"
          onClick={() => zoom(1.5)}
          aria-label={t.mapZoomIn}
          title={t.mapZoomIn}
        >
          +
        </button>
        <button
          type="button"
          className="map-zoom-button"
          onClick={() => zoom(1 / 1.5)}
          aria-label={t.mapZoomOut}
          title={t.mapZoomOut}
        >
          <Icon of={Minus} />
        </button>
        <button
          type="button"
          className="map-zoom-button"
          onClick={() => {
            touched.current = false;
            setView(fit());
          }}
        >
          {t.mapFit}
        </button>
      </div>
    </div>
  );
}

interface DetailProps {
  world: MapWorld;
  owners: string[];
  owner: number;
  markers: MapMarker[];
  spots: MapSpot[];
  headlines: Map<string, string>;
  shown: Picked | null;
  onPick: (picked: Picked) => void;
}

/** What is known about the picked place, collision or cell. */
function Detail({ world, owners, owner, markers, spots, headlines, shown, onPick }: DetailProps) {
  const { t, decideSpot } = useSession();
  const placeName = (marker: MapMarker) => marker.name || t.placesKind[marker.kind];
  const nearby = (position: readonly number[], except?: MapMarker) =>
    nearest(markers, position, 3, except);
  const nearList = (position: readonly number[], except?: MapMarker): ReactNode => {
    const found = nearby(position, except);
    if (found.length === 0) {
      return <p className="aside">{t.placesNone}</p>;
    }
    return (
      <ul className="map-here">
        {found.map(({ marker, metres }) => (
          <li key={`${marker.name}/${marker.position.join(",")}`}>
            <button
              type="button"
              className="place-link"
              onClick={() => onPick({ type: "place", marker })}
            >
              <PlaceIcon shape={shapeOf(marker.kind)} origin={marker.origin} />
              <span>{placeName(marker)}</span>
              <span className="aside">{t.placesDistance(metres)}</span>
            </button>
          </li>
        ))}
      </ul>
    );
  };
  const console = (command: string): ReactNode => (
    <div className="console">
      <code className="command" title={t.consoleHint}>
        {command}
      </code>
      <CopyButton text={command} />
    </div>
  );

  if (shown === null) {
    const counts = new Map<PlaceOrigin, number>();
    for (const marker of markers) {
      counts.set(marker.origin, (counts.get(marker.origin) ?? 0) + 1);
    }
    return (
      <aside className="map-detail">
        <h3>{world.title || world.name}</h3>
        <dl className="facts">
          <dt>{t.mapCells}</dt>
          <dd>{world.cells.length}</dd>
          <dt>{t.mapShared}</dt>
          <dd>{world.cells.filter((candidate) => candidate.owners.length > 1).length}</dd>
          <dt>{t.mapLegendSpot}</dt>
          <dd>{spots.length}</dd>
          {ORIGINS.filter((origin) => (counts.get(origin) ?? 0) > 0).map((origin) => (
            <PlaceCount key={origin} origin={origin} count={counts.get(origin) ?? 0} />
          ))}
        </dl>
        <p className="aside">{t.placesPick}</p>
      </aside>
    );
  }

  if (shown.type === "place") {
    const marker = shown.marker;
    const close = spotsNear(spots, world, marker.position, 400);
    return (
      <aside className="map-detail">
        <h3 className="place-title">
          <PlaceIcon shape={shapeOf(marker.kind)} origin={marker.origin} />
          {placeName(marker)}
        </h3>
        <p className="aside">
          {t.placesKind[marker.kind]} · {t.placesOrigin[marker.origin]}
          {marker.owner != null && ` ${t.placesBy(owners[marker.owner] ?? "?")}`}
        </p>
        {marker.movedFrom && (
          <p>{t.placesMoved(t.placesDistance(metresBetween(marker.movedFrom, marker.position)))}</p>
        )}
        {marker.renamedFrom && <p>{t.placesRenamed(marker.renamedFrom)}</p>}
        {console(marker.console)}
        <OpenFile at={placeOfMarker(world.name, marker)} />
        {close.length > 0 && (
          <>
            <h3>{t.placesCollisionsNear}</h3>
            <ul className="map-here">
              {close.slice(0, 8).map(({ spot, metres }) => (
                <li key={`${spot.finding}/${spot.objects}/${spot.position?.join(",")}`}>
                  <button
                    type="button"
                    className="place-link"
                    onClick={() => onPick({ type: "spot", spot })}
                  >
                    <PlaceIcon shape="circle" origin="spot" kind={kindOf(spot)} />
                    <span>{spot.objects}</span>
                    <span className="aside">{t.placesDistance(metres)}</span>
                  </button>
                </li>
              ))}
            </ul>
          </>
        )}
        <h3>{t.placesNearby}</h3>
        {nearList(marker.position, marker)}
      </aside>
    );
  }

  if (shown.type === "spot") {
    const spot = shown.spot;
    const position = spotPosition(spot);
    const where = position === null ? [] : nearby(position);
    return (
      <aside className="map-detail">
        <h3 className="place-title">
          <PlaceIcon shape="circle" origin="spot" kind={kindOf(spot)} />
          {spot.objects}
        </h3>
        <p className="aside">{headlines.get(spot.finding) ?? spot.finding}</p>
        {where[0] !== undefined && (
          <p>
            {t.placesNear}{" "}
            <button
              type="button"
              className="link-button"
              onClick={() => where[0] && onPick({ type: "place", marker: where[0].marker })}
            >
              {placeName(where[0].marker)}
            </button>{" "}
            <span className="aside">({t.placesDistance(where[0].metres)})</span>
          </p>
        )}
        <ul className="map-list">
          {(spot.parts ?? []).map((part) => (
            <li key={`${part.object.plugin}/${part.object.localId}`}>
              {part.name} <span className="aside">· {part.plugin}</span>
            </li>
          ))}
        </ul>
        {console(spot.console)}
        <OpenFile at={spot.location} />
        {(spot.parts ?? []).length > 0 && (
          <button type="button" className="primary" onClick={() => decideSpot(spot)}>
            {t.workDecideHere}
          </button>
        )}
      </aside>
    );
  }

  const cell = world.cells.find((candidate) => candidate.x === shown.x && candidate.y === shown.y);
  const centre = [(shown.x + 0.5) * CELL, (shown.y + 0.5) * CELL];
  const here = spots.filter(
    (spot) =>
      spot.location.type === "exterior" &&
      spot.location.x === shown.x &&
      spot.location.y === shown.y,
  );
  return (
    <aside className="map-detail">
      <h3>{t.mapCell(shown.x, shown.y)}</h3>
      {cell === undefined ? (
        <p className="aside">{t.mapNoMods}</p>
      ) : (
        <>
          <p className="aside">{t.mapObjects(cell.objects)}</p>
          <ul className="map-list">
            {cell.owners.map((index) => (
              <li className="map-list-item" key={index} data-picked={index === owner}>
                {owners[index]}
              </li>
            ))}
          </ul>
        </>
      )}
      {console(`cow ${world.name} ${shown.x} ${shown.y}`)}
      <OpenFile at={{ type: "exterior", world: world.name, x: shown.x, y: shown.y }} />
      {here.length > 0 && (
        <>
          <h3>{t.mapCollisions}</h3>
          <ul className="map-here">
            {here.map((spot) => (
              <li key={`${spot.finding}/${spot.objects}/${spot.position?.join(",")}`}>
                <button
                  type="button"
                  className="place-link place-link-block"
                  onClick={() => onPick({ type: "spot", spot })}
                >
                  <strong>{spot.objects}</strong>
                  <span className="aside">{headlines.get(spot.finding) ?? spot.finding}</span>
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
      <h3>{t.placesNearby}</h3>
      {nearList(centre)}
    </aside>
  );
}

/** The button that opens the place file of a place. */
function OpenFile({ at }: { at: PlaceRef }) {
  const { lang, openPlace } = useSession();
  return (
    <button type="button" className="small" onClick={() => openPlace?.(at)}>
      {placeFileTexts[lang].openFile}
    </button>
  );
}

function PlaceCount({ origin, count }: { origin: PlaceOrigin; count: number }) {
  const { t } = useSession();
  return (
    <>
      <dt className="place-title">
        <PlaceIcon shape="circle" origin={origin} />
        {t.placesOrigin[origin]}
      </dt>
      <dd>{count}</dd>
    </>
  );
}
