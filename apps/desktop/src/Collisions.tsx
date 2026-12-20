// The collisions as a worklist (ADR 0040): every spot where objects of two
// mods collide, grouped by the place it is near or by the pair of mods,
// worst first. A spot picked in the list is flown to in 3D, with its two
// objects lit up; the user looks at it with one side or the other left
// out, decides which of them the patch hides (spot by spot, for a passage
// of spots close together, or for a pair of mods at once) and goes on.

import { Check, MapPin, Minus, Plus, Sparkles, WandSparkles, X } from "lucide-react";
import {
  type ComponentProps,
  type ReactNode,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { IconButton, Select } from "./ui/controls";
import { Icon } from "./ui/icon";
import "./work-panel.css";
import { CopyButton, useDecisions, useSession } from "./Actions";
import { ActionFailure } from "./action-failure";
import { ActionPlaceInfo } from "./action-places";
import { actionTexts } from "./action-texts";
import { MoveApartChoice, MoveApartPanel, useMoveApart } from "./apart-panel";
import { type AreaLayer, objectKey, type PartTools } from "./area-layer";
import { isCollision } from "./arrange";
import {
  useCheckedInGame,
  useCheckedPlaces,
  useNotFineInGame,
  useNotFinePlaces,
} from "./checked-marks";
import { useCollisionStepTexts } from "./collision-step-texts";
import { collisionsBarTexts } from "./collisions-bar-texts";
import { collisionsTexts } from "./collisions-texts";
import { modPairOf } from "./conflicts";
import { DecisionBar, type DecisionChoice } from "./decision-bar";
import { type HiddenWithNotes, mergeDoors as mergeDoorChoices } from "./decisions";
import { doorTexts } from "./door-texts";
import { DoorPanel, doorChoices, keptLabel, mergedInto } from "./doors";
import { latestCheck } from "./game-check";
import { latestMark, type NotFineMark } from "./game-check-tests";
import { dayOf, gameCheckTexts } from "./game-check-texts";
import { GameIcon } from "./game-icon";
import type { AreaObject, AreaObjects } from "./generated/area-objects";
import type { ObjectAnchors } from "./generated/object-anchors";
import type {
  DoorGroup,
  DoorMerge,
  MapPassage,
  MapSpot,
  ObjectRef,
  RenderedDuel,
  RenderedReport,
  SpotPart,
} from "./generated/rendered-report";
import { reportSpots } from "./health";
import { InteriorView } from "./InteriorView";
import type { Texts } from "./i18n";
import type { KeyAction } from "./key-bindings";
import { pageKeyOf } from "./key-bindings";
import { currentBindings, firstKey, spotKeysHint, useKeyBindings } from "./key-settings";
import { useKeyTexts } from "./key-texts";
import { LocateButton, locate } from "./locate";
import { framing } from "./locate-frame";
import { LookupUnknown } from "./lookup-unknown";
import { PlaceIcon, useWorldPicture } from "./MapView";
import { MapView3D } from "./MapView3D";
import {
  CELL,
  kindOf,
  nearest,
  type Picked,
  spotPosition,
  type WorkKind,
  worldShowing,
} from "./map-places";
import { MoveButtons, MovedNote, SpotMoves } from "./move-controls";
import { NotFineSign } from "./not-fine-mark";
import { FreeObjectActions, NeededPart, PartsTogether, spotOf } from "./object-actions";
import {
  type ConflictTarget,
  ObjectReason,
  type ObjectReasonPage,
  ObjectReasonProvider,
  whereaboutsOf,
} from "./object-reason";
import { useObjectReasonTexts } from "./object-reason-texts";
import { chooseOriginalGame, isOriginalGame, releaseOriginalGame } from "./original-game";
import {
  fateOf,
  type KeptVersion,
  keptVersion,
  type PassageSide,
  passageFacts,
  sideParts,
  staying,
  unnamedParts,
} from "./passage-choices";
import { usePassageTexts } from "./passage-texts";
import {
  PassageHead,
  type PassageOutcome,
  type PassageVersion,
  tiedIn,
  usePassageSegments,
} from "./passage-view";
import { passagePlace, usePassageTitle } from "./passages";
import {
  chooseFinding,
  chooseObject,
  chooseSpot,
  decisionAt,
  forgetObjects,
  goesWithSide,
  isChangedGameObject,
  matchKey,
  type Pair,
  type PatchChoices,
  pairsOf,
  pinsOf,
  spotKey,
  undecideSpot,
} from "./patch";
import type { PathsOverlay } from "./paths-layer";
import { usePathsMode, withPaths } from "./paths-mode";
import { PinIcon, PinIconButton, usePinTexts } from "./pins";
import { PreferenceMark } from "./preferences-ui";
import { aroundNotes, hiddenWithoutConflict } from "./provenance";
import { ReachNote, usePaintReach, useReach } from "./reach";
import { RepairPaths } from "./repair-paths";
import {
  passageRestores,
  restoresOf,
  takesBack,
  withoutPassageRestores,
  withRestores,
} from "./restores";
import { type Cluster, collisionClusters, passageKey, spotsInPassages } from "./review-clusters";
import {
  laterDay,
  laterMark,
  reportChecked,
  reportMark,
  spotPlaceKey,
} from "./review-report-marks";
import { spotNotesTexts } from "./spot-notes-texts";
import { DisablePluginsButton, ShowFilesButton, STILL_LOADED, stillFiles } from "./still-loaded";
import { switchedOffTexts } from "./switched-off-texts";
import { TaskList } from "./Tasks";
import { sameChoices, type TakeResult, withBatch } from "./take-suggestions";
import {
  measuredPlaces,
  suggestedPlaces,
  TakenNote,
  takeEverySuggestion,
} from "./take-suggestions-run";
import { gradeRank, pluginMods, troubleById } from "./trouble";
import { TroubleWays } from "./trouble-panel";
import { useTroubleTexts } from "./trouble-texts";
import { Disclosure } from "./ui/disclosure";
import { FilterMenu } from "./ui/filter-menu";
import { IconBadge, SignButton } from "./ui/icon-badge";
import { Chip, EmptyState, SearchSort, Toolbar } from "./ui/kit";
import { NotesInFull, Notice, NoticeRow } from "./ui/notice";
import { OverflowMenu } from "./ui/overflow-menu";
import { useGuarded } from "./use-guarded";
import { ExtraViewTools, type ViewToolSpec } from "./view-tool-control";
import { Eye, useMarkings } from "./view-tools";
import { PathIcon, useWalkedState, useWalkTexts, type WalkQuery, walkedOn } from "./walkways";
import { useLayerArrivals, useWandLevel, useWandTexts, wandLevelSay } from "./wand";
import { WAND_TOP } from "./wand-chain";
import { paintGlowBox } from "./wand-glow";
import { objectsWithWand } from "./wand-objects";
import { WideAdvice, wideFindings } from "./wide-advice";
import { ListFooter, ListProgress } from "./work-list-bits";
import { isListed, type Listing, rowsOf } from "./work-rows";

/** One plugin's objects at a spot. */
interface Side {
  plugin: string;
  parts: SpotPart[];
  hideable: boolean;
  suggested: boolean;
}

/** One spot of the worklist. */
interface Item {
  /** Its identity among the patch's choices (see {@link spotKey}). */
  key: string;
  spot: MapSpot;
  kind: WorkKind;
  /** The collision findings of its two mods: one per kind of collision. */
  pairs: Pair[];
  sides: Side[];
  /** The group it is in, by region, by pair of mods, and by passage (ADR 0072). */
  region: Group;
  mods: Group;
  /** Its passage the scan found, as a group; its region where it lies in none. */
  passageGroup: Group;
  /** The passage it belongs to: its spots of the same two mods close by. */
  passage: string;
  /** What a search finds it by, in lower case. */
  text: string;
}

/**
 * Where the camera of the view stays while a place larger than a spot is
 * looked at, such as a passage (ADR 0072): its middle, how far away, and
 * the spot it was framed from. Its spots are then picked without moving.
 */
interface StageFrame {
  centre: [number, number, number];
  distance: number;
  spot: MapSpot;
}

interface Group {
  key: string;
  label: string;
  aside: string | null;
  /** A passage the scan found (ADR 0072): picked by its name, it is decided as a whole. */
  passage?: string;
}

type Grouping = "region" | "mods" | "passage";

/** The group of an item in a grouping. */
function groupOf(item: Item, by: Grouping): Group {
  return by === "region" ? item.region : by === "mods" ? item.mods : item.passageGroup;
}

/** How the groups are ordered: by their spots, or by those still open. */
/** How the groups are ordered: by their open spots or all their spots, most or fewest first. */
type Sorting = "open-down" | "open-up" | "spots-down" | "spots-up";

const SORTINGS: Sorting[] = ["open-down", "open-up", "spots-down", "spots-up"];

/** The two mods of some findings, with what each could hide in all of them together. */
function sidesOfMods(pairs: Pair[]): { plugin: string; objects: number }[] {
  const sides = new Map<string, { plugin: string; objects: number }>();
  for (const side of pairs.flatMap((pair) => pair.sides)) {
    const key = side.plugin.toLowerCase();
    const entry = sides.get(key) ?? { plugin: side.plugin, objects: 0 };
    entry.objects += side.objects.length;
    sides.set(key, entry);
  }
  return [...sides.values()];
}

/** How many spots some findings have together. */
const spotsOf = (pairs: Pair[]) => pairs.reduce((sum, pair) => sum + pair.spots.length, 0);

/** The kinds of the worklist, the worst first. */
const WORK_KINDS: WorkKind[] = ["duplicate", "door", "overlap", "deep", "touch"];

const RANK: Record<WorkKind, number> = { duplicate: 0, door: 1, overlap: 2, deep: 3, touch: 4 };

/** Game units in a metre, for the depth of a collision. */
const UNITS_PER_METRE = 70;

/** From this crossing on, in game units (2 m), a touch counts as deep. */
const DEEP = 140;

/**
 * Spots of the same finding this close (about 8.6 m) belong to one small
 * passage of the window, for "Hide it in this passage". On a real setup
 * of about 400 plugins almost every spot had a neighbour within 300 units,
 * and 14 m (ADR 0040) joined structures that are apart.
 */
const PASSAGE = 600;

/** How far from a spot the camera comes, in cells: the two objects fill the view. */
const CLOSE = 0.9;

/** From this many spots on, a pair of mods is better decided as a whole. */
const MANY = 20;

/** Reads a remembered setting; only a convenience. */
function remembered<T>(name: string, fallback: T, read: (value: string) => T | null): T {
  try {
    const value = localStorage.getItem(name);
    return value === null ? fallback : (read(value) ?? fallback);
  } catch {
    return fallback;
  }
}

function remember(name: string, value: string) {
  try {
    localStorage.setItem(name, value);
  } catch {
    // Only a convenience.
  }
}

/** A spot's kind in the worklist: a touch that crosses far counts as deep. */
function workKind(spot: MapSpot): WorkKind {
  const kind = kindOf(spot);
  return kind === "touch" && (spot.depth ?? 0) >= DEEP ? "deep" : kind;
}

/** The plugins of a spot with their objects there, in the order the spot names them. */
function sidesOf(parts: SpotPart[]): Side[] {
  const sides = new Map<string, Side>();
  for (const part of parts) {
    const { plugin } = part;
    const side = sides.get(plugin) ?? { plugin, parts: [], hideable: false, suggested: false };
    side.parts.push(part);
    side.hideable ||= goesWithSide(part);
    side.suggested ||= part.suggested;
    sides.set(plugin, side);
  }
  return [...sides.values()];
}

/** Where a spot is, to join it with its neighbours; interiors by their cell. */
function placeOf(spot: MapSpot): string {
  return spot.location.type === "interior"
    ? `interior:${spot.location.cell}`
    : `world:${spot.location.world}`;
}

/**
 * The passages of `spots`: spots of the same finding (two mods) in the same
 * place, each within {@link PASSAGE} of another, joined; the key of each
 * spot's passage.
 */
function passagesOf(spots: { key: string; spot: MapSpot }[]): Map<string, string> {
  const parent = new Map<string, string>();
  const root = (key: string): string => {
    let at = key;
    for (let next = parent.get(at); next !== undefined && next !== at; next = parent.get(at)) {
      at = next;
    }
    return at;
  };
  const byPlace = new Map<string, { key: string; at: [number, number, number] }[]>();
  for (const { key, spot } of spots) {
    parent.set(key, key);
    const at = spotPosition(spot) ?? [0, 0, 0];
    const place = `${spot.finding}|${placeOf(spot)}`;
    byPlace.set(place, [...(byPlace.get(place) ?? []), { key, at }]);
  }
  for (const members of byPlace.values()) {
    for (let i = 0; i < members.length; i += 1) {
      for (let j = i + 1; j < members.length; j += 1) {
        const a = members[i];
        const b = members[j];
        if (a === undefined || b === undefined) {
          continue;
        }
        if (Math.hypot(a.at[0] - b.at[0], a.at[1] - b.at[1], a.at[2] - b.at[2]) <= PASSAGE) {
          parent.set(root(a.key), root(b.key));
        }
      }
    }
  }
  return new Map(spots.map(({ key }) => [key, root(key)]));
}

/**
 * The region of the list a place belongs to: an interior cell, or the
 * marked place nearest to a position in a worldspace.
 */
function regionOf(
  t: Texts,
  worlds: Map<string, RenderedReport["map"]["worlds"][number]>,
  at: { interior: boolean; place: string; position: readonly number[] | null },
): Group {
  if (at.interior) {
    return { key: `interior:${at.place}`, label: t.workInterior(at.place), aside: null };
  }
  // A city inside its walls takes the places of the world it is drawn on.
  const world = worldShowing(worlds.values(), at.place);
  const near =
    at.position === null ? undefined : nearest(world?.markers ?? [], at.position, 1)[0]?.marker;
  return near === undefined
    ? { key: `world:${at.place}`, label: at.place, aside: null }
    : {
        key: `world:${at.place}|${near.name}`,
        label: near.name || t.placesKind[near.kind],
        aside: at.place,
      };
}

/** The spots of all collisions not set aside that name their objects. */
function useItems(report: RenderedReport): Item[] {
  const { t, ignored } = useSession();
  const passageTitle = usePassageTitle();
  return useMemo(() => {
    const pairs = new Map(pairsOf(report, ignored).map((pair) => [pair.id, pair]));
    // The findings of each pair of mods, whatever kind of collision.
    const modsKey = (pair: Pair) =>
      pair.sides
        .map((side) => side.plugin.toLowerCase())
        .sort()
        .join("|");
    const byMods = new Map<string, Pair[]>();
    for (const pair of pairs.values()) {
      byMods.set(modsKey(pair), [...(byMods.get(modsKey(pair)) ?? []), pair]);
    }
    const collisions = new Set(
      report.findings
        .filter((rendered) => isCollision(rendered) && !ignored.has(rendered.finding.id))
        .map((rendered) => rendered.finding.id),
    );
    const headlines = new Map(
      report.findings.map((rendered) => [rendered.finding.id, rendered.headline]),
    );
    const worlds = new Map(report.map.worlds.map((world) => [world.name, world]));
    // A spot is named by its objects; the same objects twice are one spot.
    const seen = new Set<string>();
    const keyed = report.map.spots.flatMap((spot) => {
      const key = spotKey(spot);
      if (key === null || seen.has(key) || !collisions.has(spot.finding)) {
        return [];
      }
      seen.add(key);
      return [{ key, spot }];
    });
    // A spot in a passage the scan found (ADR 0072) belongs to it; others
    // to their neighbours close by.
    const inPassages = new Map<string, string>();
    for (const [passage, members] of spotsInPassages(keyed, report.map.passages ?? [])) {
      for (const member of members) {
        inPassages.set(member.key, passage);
      }
    }
    const passages = passagesOf(keyed.filter(({ key }) => !inPassages.has(key)));
    const scanned = new Map(
      (report.map.passages ?? []).map((passage) => [passageKey(passage), passage]),
    );
    return keyed.map(({ key, spot }) => {
      const pair = pairs.get(spot.finding) ?? null;
      const region = regionOf(
        t,
        worlds,
        spot.location.type === "interior"
          ? { interior: true, place: spot.location.cell, position: null }
          : { interior: false, place: spot.location.world, position: spotPosition(spot) },
      );
      const plugins = pair?.sides.map((side) => side.plugin) ?? [];
      const mods = pair === null ? spot.finding : modsKey(pair);
      return {
        key,
        spot,
        kind: workKind(spot),
        pairs: pair === null ? [] : (byMods.get(mods) ?? [pair]),
        sides: sidesOf(spot.parts ?? []),
        region,
        mods: {
          key: mods,
          label:
            plugins.length === 2
              ? `${plugins[0]} · ${plugins[1]}`
              : (headlines.get(spot.finding) ?? spot.finding),
          aside: null,
        },
        passage: inPassages.get(key) ?? passages.get(key) ?? key,
        passageGroup: ((): Group => {
          const at = inPassages.get(key);
          const passage = at === undefined ? undefined : scanned.get(at);
          return at === undefined || passage === undefined
            ? region
            : {
                key: at,
                label: passageTitle(passage, report.map.worlds),
                aside: `${shortName(passage.plugins[0])} ⟷ ${shortName(passage.plugins[1])}`,
                passage: at,
              };
        })(),
        text: [
          region.label,
          region.aside ?? "",
          spot.location.type === "interior" ? spot.location.cell : spot.location.world,
          ...(spot.parts ?? []).flatMap((part) => [part.name, part.plugin]),
        ]
          .join(" ")
          .toLowerCase(),
      };
    });
  }, [report, ignored, t, passageTitle]);
}

/** The order of two groups by their open spots or all their spots. */
function byOrder(sort: Sorting, openA: number, openB: number, allA: number, allB: number): number {
  const [a, b] = sort.startsWith("open") ? [openA, openB] : [allA, allB];
  return sort.endsWith("up") ? a - b : b - a;
}

/** Groups of items, the groups with the most serious spots first, each worst first. */
function grouped(
  items: Item[],
  by: Grouping,
  sort: Sorting,
  open: (item: Item) => boolean,
): { group: Group; items: Item[] }[] {
  const groups = new Map<string, { group: Group; items: Item[] }>();
  for (const item of items) {
    const group = groupOf(item, by);
    const entry = groups.get(group.key) ?? { group, items: [] };
    entry.items.push(item);
    groups.set(group.key, entry);
  }
  const serious = (entry: { items: Item[] }) =>
    entry.items.filter((item) => item.kind !== "touch").length;
  const worst = (entry: { items: Item[] }) =>
    Math.min(...entry.items.map((item) => RANK[item.kind]));
  const left = (entry: { items: Item[] }) => entry.items.filter(open).length;
  // Groups with nothing left to decide go last, either way.
  const done = (entry: { items: Item[] }) => (left(entry) === 0 ? 1 : 0);
  const passageFirst = (entry: { group: Group }) => (entry.group.passage === undefined ? 1 : 0);
  return [...groups.values()]
    .map((entry) => ({
      ...entry,
      // Worst first; the spots of one passage stay together.
      items: [...entry.items].sort(
        (a, b) =>
          RANK[a.kind] - RANK[b.kind] ||
          a.passage.localeCompare(b.passage) ||
          (b.spot.depth ?? 0) - (a.spot.depth ?? 0),
      ),
    }))
    .sort(
      (a, b) =>
        passageFirst(a) - passageFirst(b) ||
        done(a) - done(b) ||
        byOrder(sort, left(a), left(b), a.items.length, b.items.length) ||
        worst(a) - worst(b) ||
        serious(b) - serious(a) ||
        b.items.length - a.items.length ||
        a.group.label.localeCompare(b.group.label),
    );
}

/**
 * The collisions: a list of spots to decide one by one beside the spot
 * looked at in 3D, and the pairs of mods to decide as a whole.
 */
export function Collisions({
  report,
  start,
  startPassage = null,
}: {
  report: RenderedReport;
  /** The spot to open with, if any. */
  start: MapSpot | null;
  /** The passage to open with, by its key, if any; `start` is one of its spots. */
  startPassage?: string | null;
}) {
  const {
    t,
    lang,
    ignored,
    patchChoices: choices,
    setPatchChoices,
    showPatch,
    pairAt,
    pinnedAsked,
    decide: decideDuel,
    spots: spotsByFinding,
    api,
  } = useSession();
  // What is hidden and decided, the same on every page (ADR 0081).
  const { decisions: shared } = useDecisions();
  const own = collisionsTexts[lang];
  const bar = collisionsBarTexts[lang];
  const stepTexts = useCollisionStepTexts();
  const p = usePassageTexts();
  const pinText = usePinTexts();
  // Where a visit in the game found a spot fine, by its decision key.
  const checked = useCheckedInGame(report);
  const checkedPlaceDays = useCheckedPlaces(report);
  const notFine = useNotFineInGame(report);
  const notFinePlaces = useNotFinePlaces(report);
  // Spots pinned to solve later by hand (ADR 0050): a filter of their own.
  const pins = useMemo(() => pinsOf(choices), [choices]);
  const [pinnedOnly, setPinnedOnly] = useState(
    () => pinnedAsked || remembered("mallet.workPinned", false, (value) => value === "on"),
  );
  useEffect(() => {
    if (pinnedAsked) {
      setPinnedOnly(true);
    }
  }, [pinnedAsked]);
  const items = useItems(report);
  // The pair to open with, from the names of its two mods (ADR 0048).
  const focusPair = useMemo(() => {
    if (pairAt === null) {
      return null;
    }
    const wanted = pairAt
      .map((name) => name.toLowerCase())
      .sort()
      .join("|");
    const named = new Map(
      report.findings.map((rendered) => {
        const args = rendered.finding.args as Record<string, unknown>;
        const names = [args.first, args.second].map((name) => String(name ?? "").toLowerCase());
        return [rendered.finding.id, names.sort().join("|")];
      }),
    );
    return items.find((item) => named.get(item.spot.finding) === wanted)?.mods.key ?? null;
  }, [pairAt, report, items]);
  const [kinds, setKinds] = useState<Set<WorkKind>>(() =>
    remembered(
      "mallet.workKinds3",
      new Set<WorkKind>(["duplicate", "door", "overlap", "deep"]),
      (value) =>
        new Set(
          value
            .split(",")
            .filter((kind): kind is WorkKind => WORK_KINDS.includes(kind as WorkKind)),
        ),
    ),
  );
  const [by, setBy] = useState<Grouping>(() =>
    remembered<Grouping>("mallet.workGroup", "region", (value) =>
      value === "mods" || value === "region" || value === "passage" ? value : null,
    ),
  );
  const [sort, setSort] = useState<Sorting>(() =>
    remembered<Sorting>("mallet.workSort", "open-down", (value) =>
      value === "open"
        ? "open-down"
        : value === "spots"
          ? "spots-down"
          : SORTINGS.includes(value as Sorting)
            ? (value as Sorting)
            : null,
    ),
  );
  const changeSort = (next: Sorting) => {
    setSort(next);
    remember("mallet.workSort", next);
  };
  const changeBy = (next: Grouping) => {
    setBy(next);
    remember("mallet.workGroup", next);
  };
  const [hideDecided, setHideDecided] = useState(() =>
    remembered("mallet.workHideDecided", false, (value) => value === "on"),
  );
  const [advance, setAdvance] = useState(() =>
    remembered("mallet.workAdvance2", false, (value) => value === "on"),
  );
  const changeAdvance = (next: boolean) => {
    setAdvance(next);
    remember("mallet.workAdvance2", next ? "on" : "off");
  };
  // The spot's notes in full, or as badges in their cards (the default),
  // which leaves the 3D view its height.
  const [notesInFull, setNotesInFull] = useState(() =>
    remembered("mallet.workNotes", false, (value) => value === "on"),
  );
  // Tinted parts and ghosts, or the place as the game would show it.
  // The markings, the same in every 3D view (see `view-tools.tsx`).
  const [marks, setMarks] = useMarkings();

  const decision = useCallback(
    (item: Item, from: PatchChoices = choices) =>
      decisionAt(from, item.spot.finding, item.key, item.spot.parts ?? []),
    [choices],
  );
  const counts = useMemo(() => {
    const found: Record<WorkKind, number> = {
      duplicate: 0,
      door: 0,
      overlap: 0,
      deep: 0,
      touch: 0,
    };
    for (const item of items) {
      found[item.kind] += 1;
    }
    return found;
  }, [items]);
  const groups = useMemo(
    () =>
      grouped(
        items.filter((item) => kinds.has(item.kind)),
        by,
        sort,
        (item) => decision(item) === undefined,
      ),
    [items, kinds, by, sort, decision],
  );
  /** Every spot of the chosen kinds, in the order of the list. */
  const ordered = useMemo(() => groups.flatMap((entry) => entry.items), [groups]);
  const decidedCount = ordered.filter((item) => decision(item) !== undefined).length;
  // The open spots of the kinds switched off: the sidebar counts them, the head says so.
  const notShown = WORK_KINDS.filter((kind) => !kinds.has(kind))
    .map((kind) => ({
      kind,
      open: items.filter((item) => item.kind === kind && decision(item) === undefined).length,
    }))
    .filter((entry) => entry.open > 0);
  const notShownCount = notShown.reduce((sum, entry) => sum + entry.open, 0);
  // What the search looks for: places, mods, objects.
  const [query, setQuery] = useState("");
  const needle = query.trim().toLowerCase();
  const listing: Listing<Item> = {
    hideDecided,
    matches: (item) =>
      (!pinnedOnly || pins.has(item.key)) && (needle === "" || item.text.includes(needle)),
    decided: (item) => decision(item) !== undefined,
  };
  // A passage's group keeps its decided spots (see `work-rows.ts`).
  const shown = (item: Item) => isListed(item, groupOf(item, by).passage !== undefined, listing);

  const byKey = useMemo(() => new Map(items.map((item) => [item.key, item])), [items]);
  // Where the spots were not fine in the game: by their decision keys, and by
  // the place, as a decision of the whole collision is kept under another key.
  const markOfSpots = (keys: readonly string[]): NotFineMark | null => {
    const spots = keys.flatMap((key) => byKey.get(key) ?? []);
    const byPlace = reportMark(
      notFinePlaces,
      spots.map((item) => spotPlaceKey(item.spot.location)),
      spots.some((item) => decision(item) !== undefined),
    );
    const byKeys = latestMark(notFine, keys);
    return laterMark(byPlace, byKeys);
  };
  // The same for the "fine" tick: the day a visit found the spots fine, by
  // their decision keys or by the place.
  const checkedOfSpots = (keys: readonly string[]): number | null => {
    const spots = keys.flatMap((key) => byKey.get(key) ?? []);
    return laterDay(
      latestCheck(checked, keys),
      reportChecked(
        checkedPlaceDays,
        spots.map((item) => spotPlaceKey(item.spot.location)),
        spots.some((item) => decision(item) !== undefined),
      ),
    );
  };
  const passages = useMemo(() => {
    const found = new Map<string, Item[]>();
    for (const item of items) {
      found.set(item.passage, [...(found.get(item.passage) ?? []), item]);
    }
    return found;
  }, [items]);
  // The passages (ADR 0072), each decided as a whole on a stage of its
  // own; the one opened, if any, instead of a spot.
  // Every place, as Step by step goes through them: passages first.
  const places = useMemo(
    () => collisionClusters(reportSpots(report, ignored, choices), report.map.passages ?? []),
    [report, ignored, choices],
  );
  const passageClusters = useMemo(
    () => places.filter((cluster) => cluster.passage !== undefined),
    [places],
  );
  const [passageAt, setPassageAt] = useState<string | null>(null);
  // The passage framed in the one 3D view: what it shows, and its sections
  // as the view's layer of objects measures them.
  const [version, setVersion] = useState<PassageVersion>("now");
  // The parts of the passage the view leaves out for a look, by their keys: nothing is decided.
  const [lookedAway, setLookedAway] = useState<ReadonlySet<string>>(new Set());
  // Whether keeping one version brings back what it stands on (ADR 0117).
  const [bringBack, setBringBack] = useState(() =>
    remembered("mallet.bringBack", true, (value) => value !== "off"),
  );
  const [passageLayer, setPassageLayer] = useState<AreaLayer | null>(null);
  const [passageArea, setPassageArea] = useState<AreaObjects | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another passage starts as it is now.
  useEffect(() => {
    setVersion("now");
    setLookedAway(new Set());
  }, [passageAt]);
  const openedPassage = passageClusters.find((cluster) => cluster.key === passageAt) ?? null;
  const passageItem =
    openedPassage === null
      ? undefined
      : openedPassage.spots.map(({ key }) => byKey.get(key)).find((item) => item !== undefined);
  // The passage the camera frames, also while one of its spots is open.
  const [framed, setFramed] = useState<{ key: string; frame: StageFrame } | null>(null);
  const startKey = start === null ? null : spotKey(start);
  const [currentKey, setCurrentKey] = useState<string | null>(startKey);
  // A spot handed over later (from the map or a comparison) is opened too.
  useEffect(() => {
    if (startKey !== null) {
      setCurrentKey(startKey);
      setPassageAt(null);
      setFramed(null);
    }
  }, [startKey]);
  // A passage handed over (from the guided review) is opened in the view.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only a passage handed over opens.
  useEffect(() => {
    if (startPassage !== null) {
      openPassage(startPassage);
    }
  }, [startPassage, startKey]);
  // The pair of mods to decide as a whole, below the spot's panel: opened
  // from the spot, or handed over (ADR 0048) with its worst spot.
  const [openedPair, setOpenedPair] = useState<string | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only a pair handed over opens.
  useEffect(() => {
    if (focusPair === null) {
      return;
    }
    setOpenedPair(focusPair);
    const first = items
      .filter((item) => item.mods.key === focusPair)
      .sort((a, b) => RANK[a.kind] - RANK[b.kind])[0];
    if (first !== undefined) {
      setCurrentKey(first.key);
      setPassageAt(null);
    }
  }, [focusPair]);
  const current =
    (currentKey === null ? undefined : byKey.get(currentKey)) ??
    ordered.find((item) => decision(item) === undefined) ??
    ordered[0] ??
    null;

  // What is left out to look at, without deciding: plugins at the current spot.
  const [preview, setPreview] = useState<Set<string>>(new Set());
  const currentSpot = current?.key;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new spot starts without a preview.
  useEffect(() => {
    setPreview(new Set());
  }, [currentSpot]);

  /** The spot after (or before) the current one that `wanted` accepts, round the end. */
  const step = (direction: 1 | -1, wanted: (item: Item) => boolean): Item | null => {
    if (ordered.length === 0) {
      return null;
    }
    const at = current === null ? -1 : ordered.indexOf(current);
    for (let move = 1; move <= ordered.length; move += 1) {
      const index = (at + direction * move + ordered.length * 2) % ordered.length;
      const candidate = ordered[index];
      if (candidate !== undefined && candidate !== current && wanted(candidate)) {
        return candidate;
      }
    }
    return null;
  };
  const go = (item: Item | null) => {
    if (item !== null) {
      setCurrentKey(item.key);
      setOpenedPair((open) => (open === item.mods.key ? open : null));
      setPassageAt(null);
      // A spot of the passage in view is picked where it is: the camera and
      // the objects read stay. Elsewhere, the view goes to the spot.
      setFramed((before) => (before !== null && before.key === item.passage ? before : null));
    }
  };
  /** Frames a passage in the view, to decide it as a whole. */
  const openPassage = (key: string) => {
    const cluster = passageClusters.find((candidate) => candidate.key === key);
    const first = cluster?.spots
      .map(({ key: spot }) => byKey.get(spot))
      .find((item) => item !== undefined);
    if (cluster === undefined || first === undefined) {
      return;
    }
    setPassageAt(key);
    setFramed({
      key,
      frame: {
        centre: cluster.centre,
        distance: Math.max(CLOSE, (cluster.radius * 2.4) / CELL),
        spot: first.spot,
      },
    });
  };
  const goOn = (next: PatchChoices) => {
    if (advance) {
      go(step(1, (candidate) => decision(candidate, next) === undefined));
    }
  };

  /** Whether a spot is kept as the game had it: the "Original game" of its bar. */
  const keptAsGame = (item: Item) => {
    const [first, second] = item.sides;
    return (
      item.sides.length === 2 &&
      first !== undefined &&
      second !== undefined &&
      isOriginalGame(decision(item), first.parts, second.plugin, shared.isHidden)
    );
  };
  const decideGame = (item: Item) => {
    const [first, second] = item.sides;
    if (item.sides.length !== 2 || first === undefined || second === undefined) {
      return;
    }
    const next = chooseOriginalGame(choices, item.key, first.parts, second.plugin);
    setPatchChoices(next);
    setPreview(new Set());
    if (item === current) {
      goOn(next);
    }
  };
  const decide = (item: Item, plugin: string | null) => {
    // Leaving the original game takes back what hid the first mod's parts.
    const first = item.sides[0];
    const base =
      first !== undefined && keptAsGame(item) ? releaseOriginalGame(choices, first.parts) : choices;
    const next = chooseSpot(base, item.key, plugin);
    setPatchChoices(next);
    setPreview(new Set());
    if (item === current) {
      goOn(next);
    }
  };
  const decidePassage = (
    passage: Item[],
    plugin: string,
    extra: ObjectRef[],
    notes?: HiddenWithNotes,
  ) => {
    let next = choices;
    for (const item of passage) {
      next = chooseSpot(next, item.key, plugin);
    }
    // The passage's parts of that mod that no spot names go with it.
    const first = passage[0];
    const whole =
      first === undefined
        ? undefined
        : passageClusters.find((cluster) => cluster.key === first.passage)?.passage?.passage;
    const unnamed =
      whole === undefined
        ? []
        : unnamedParts(
            whole,
            passage.map((item) => item.spot),
            plugin,
          );
    for (const object of [...unnamed, ...extra]) {
      next = chooseObject(next, object, true);
    }
    setPatchChoices(next, notes);
    setPreview(new Set());
    goOn(next);
  };
  const mergeDoors = (item: Item, group: DoorGroup, plan: DoorMerge | null) => {
    const next = mergeDoorChoices(choices, item.key, group, plan, spotsByFinding);
    setPatchChoices(next);
    setPreview(new Set());
    if (item === current) {
      goOn(next);
    }
  };
  // An object hidden or shown again in the view, as on every page: a
  // door of stacked doors through the door decision (ADR 0067, 0081).
  const hideOrShow = (object: ObjectRef, hide: boolean) =>
    setPatchChoices(hide ? shared.hide([object]) : shared.show([object]));
  const undecide = (item: Item) => setPatchChoices(undecideSpot(choices, item.key));
  const decideMods = (pairs: Pair[], plugin: string | null) => {
    // The duel of the two mods, if one gathers these findings: the pair's
    // verdict is its verdict (ADR 0048).
    const duel = report.duels.find((rendered) =>
      pairs.some((pair) => rendered.duel.findings.includes(pair.id)),
    );
    if (duel !== undefined && plugin !== null) {
      const loser = duel.duel.sides.findIndex((side) =>
        (side.plugins ?? []).some((name) => name.toLowerCase() === plugin.toLowerCase()),
      );
      if (loser === 0 || loser === 1) {
        decideDuel(duel.duel.id, loser === 0 ? 1 : 0);
      }
    }
    let next = choices;
    for (const pair of pairs) {
      const side =
        plugin === null
          ? null
          : pair.sides.find((candidate) => candidate.plugin.toLowerCase() === plugin.toLowerCase());
      if (side !== undefined) {
        next = chooseFinding(next, pair, side?.plugin ?? null);
      }
    }
    setPatchChoices(next);
  };
  const togglePreview = (plugin: string) => {
    const next = new Set(preview);
    if (next.has(plugin)) {
      next.delete(plugin);
    } else {
      next.add(plugin);
    }
    setPreview(next);
  };

  // Keys, as bound in the settings (ADR 0104): arrows go through the
  // spots, digits decide, V switches the markings, F fast forward. None
  // while a move mode is open, whose arrows move objects.
  const keys = useRef<(event: KeyboardEvent) => void>(() => {});
  keys.current = (event) => {
    const target = event.target as HTMLElement | null;
    if (
      openedPassage !== null ||
      event.defaultPrevented ||
      target?.closest("input, select, textarea, [contenteditable]")
    ) {
      return;
    }
    const action = pageKeyOf(currentBindings(), event, "spots");
    const side = (index: number) => {
      const found = current?.sides[index];
      if (current !== null && found?.hideable === true) {
        decide(current, found.plugin);
      }
    };
    switch (action) {
      case "spots.next":
        go(step(1, shown));
        break;
      case "spots.previous":
        go(step(-1, shown));
        break;
      case "spots.nextOpen":
        go(step(1, (item) => decision(item) === undefined));
        break;
      case "spots.markings":
        setMarks(!marks);
        break;
      case "spots.fastForward":
        changeAdvance(!advance);
        break;
      case "spots.keepBoth":
        if (current !== null) {
          decide(current, null);
        }
        break;
      case "spots.hideFirst":
        side(0);
        break;
      case "spots.hideSecond":
        side(1);
        break;
      default:
        return;
    }
    event.preventDefault();
  };
  useEffect(() => {
    const listen = (event: KeyboardEvent) => keys.current(event);
    window.addEventListener("keydown", listen);
    return () => window.removeEventListener("keydown", listen);
  }, []);

  const passageSegments = usePassageSegments(openedPassage, passageLayer, passageArea);
  // What the last decision of a whole passage did, with the choices before
  // it for the undo, and whether one waits for what the game ties in.
  const [outcome, setOutcome] = useState<{
    done: PassageOutcome;
    before: PatchChoices;
  } | null>(null);
  const [deciding, setDeciding] = useState(false);
  // What the last batch of suggestions taken did, with the choices before
  // it for the undo, and whether one is being taken.
  const [taken, setTaken] = useState<{ result: TakeResult; before: PatchChoices } | null>(null);
  const take = useGuarded();
  const taking = take.busy;
  const choicesNow = useRef(choices);
  choicesNow.current = choices;
  // What the game ties in among the passage's parts, asked as soon as the
  // passage is open, so that deciding it answers at once.
  const tiesKey =
    openedPassage === null ? null : `${openedPassage.key}|${passageSegments?.length ?? "scan"}`;
  // `tied` is null where the game could not be asked: that is not cached as
  // "nothing is tied" and nothing is hidden on its word.
  const [ties, setTies] = useState<{
    key: string;
    tied: Map<string, ObjectAnchors> | null;
  } | null>(null);
  const [tiesAttempt, setTiesAttempt] = useState(0);
  const [unknownAt, setUnknownAt] = useState<"ties" | "walks" | null>(null);
  const tiesAsked = useRef<string | null>(null);
  const tiedFor = (cluster: Cluster, item: Item): Promise<Map<string, ObjectAnchors> | null> => {
    const passage = cluster.passage?.passage;
    if (passage === undefined) {
      return Promise.resolve(new Map());
    }
    const { location } = item.spot;
    const place = location.type === "interior" ? location.cell : location.world;
    return tiedIn(api, place, [
      ...sideParts(passage, passageSegments, 0),
      ...sideParts(passage, passageSegments, 1),
    ]);
  };
  const tiedForNow = useRef(tiedFor);
  tiedForNow.current = tiedFor;
  // biome-ignore lint/correctness/useExhaustiveDependencies: "Try again" asks once more.
  useEffect(() => {
    if (tiesKey === null || openedPassage === null || passageItem === undefined) {
      return;
    }
    if (tiesAsked.current === tiesKey) {
      return;
    }
    tiesAsked.current = tiesKey;
    void tiedForNow.current(openedPassage, passageItem).then((tied) => {
      if (tied === null) {
        // Not known: asked again by "Try again", not remembered for this passage.
        tiesAsked.current = null;
      }
      setTies({ key: tiesKey, tied });
    });
  }, [tiesKey, openedPassage, passageItem, tiesAttempt]);
  const tiesNow = ties !== null && ties.key === tiesKey ? ties.tied : null;
  const tiesFailed = ties !== null && ties.key === tiesKey && ties.tied === null;
  // Where characters walk on the passage's parts (ADR 0051), asked as soon
  // as it is open: a part they walk on stays when a version is kept, as in
  // Step by step, and is offered with "Hide them anyway".
  const passageWalk = useMemo(() => {
    const passage = openedPassage?.passage?.passage;
    const location = passageItem?.spot.location;
    if (openedPassage === null || passage === undefined || location === undefined) {
      return null;
    }
    const place =
      location.type === "interior"
        ? location.cell
        : (report.map.worlds.find(
            (world) =>
              world.name === location.world || (world.children ?? []).includes(location.world),
          )?.name ?? location.world);
    const centre: [number, number] | null =
      location.type === "interior" ? null : [openedPassage.centre[0], openedPassage.centre[1]];
    const queries: WalkQuery[] = [
      ...sideParts(passage, passageSegments, 0),
      ...sideParts(passage, passageSegments, 1),
    ].map((id) => ({ id }));
    return { place, centre, queries };
  }, [openedPassage, passageItem, passageSegments, report.map.worlds]);
  const {
    walked: passageWalked,
    failed: passageWalksFailed,
    retry: retryPassageWalks,
  } = useWalkedState(
    tiesKey ?? "",
    passageWalk?.place ?? null,
    passageWalk?.centre ?? null,
    passageWalk?.queries ?? [],
  );
  // biome-ignore lint/correctness/useExhaustiveDependencies: another passage starts without a note.
  useEffect(() => {
    setOutcome(null);
    setDeciding(false);
    setUnknownAt(null);
  }, [passageAt]);
  /** One side's version of a passage kept, or both: the preview's and the decision's one rule. */
  const versionOf = (
    cluster: Cluster,
    side: PassageSide,
    tied: ReadonlyMap<string, ObjectAnchors> | null,
    walked: ReadonlyMap<string, number> | null,
    before: PatchChoices,
  ): KeptVersion | null => {
    const passage = cluster.passage?.passage;
    return passage === undefined
      ? null
      : keptVersion({
          choices: before,
          spots: spotsByFinding,
          cluster,
          segments: passageSegments,
          area: passageArea,
          side,
          facts: passageFacts(passage, tied, walked),
          hiddenOf: (next) => shared.whatIf(next).hiddenKeys,
          bringBack,
        });
  };
  // What the view shows of a choice of the bar while it is pointed at: the
  // place as keeping that version would leave it, what stays of the other
  // side included.
  // biome-ignore lint/correctness/useExhaustiveDependencies: versionOf reads what is listed.
  const previewed = useMemo(
    () =>
      openedPassage === null || version === "now"
        ? null
        : versionOf(openedPassage, version, tiesNow, passageWalked, choices),
    [
      openedPassage,
      version,
      tiesNow,
      passageWalked,
      choices,
      passageSegments,
      passageArea,
      shared,
      bringBack,
    ],
  );
  /**
   * Keeps one side's version of a whole passage, or both: what the game
   * ties in or characters walk on stays, and the kept side's parts hidden by hand are shown
   * again. The view then shows the place as decided, and the panel says
   * what was done.
   */
  const keepWhole = (cluster: Cluster, side: PassageSide) => {
    const apply = (
      tied: ReadonlyMap<string, ObjectAnchors>,
      walked: ReadonlyMap<string, number>,
    ) => {
      const before = choicesNow.current;
      const kept = versionOf(cluster, side, tied, walked, before);
      if (kept === null) {
        return;
      }
      setPatchChoices(kept.choices);
      setVersion("now");
      setLookedAway(new Set());
      setPreview(new Set());
      setOutcome({
        before,
        done: {
          key: cluster.key,
          side,
          hidden: kept.gone.length,
          stays: kept.stays,
          byHand: kept.byHand,
          restored: kept.restored,
        },
      });
    };
    setUnknownAt(null);
    if (side === null) {
      apply(new Map(), new Map());
    } else if (tiesNow !== null && passageWalked !== null) {
      apply(tiesNow, passageWalked);
    } else if (passageItem !== undefined) {
      setDeciding(true);
      const walk = passageWalk;
      void Promise.all([
        tiesNow ?? tiedFor(cluster, passageItem),
        passageWalked ??
          (walk === null
            ? Promise.resolve(new Map<string, number>())
            : walkedOn(api, walk.place, walk.centre, walk.queries).catch(() => null)),
      ]).then(([tied, walked]) => {
        setDeciding(false);
        // What is not known keeps its parts: nothing is hidden, and the user is told.
        if (tied === null) {
          setUnknownAt("ties");
        } else if (walked === null) {
          setUnknownAt("walks");
        } else {
          apply(tied, walked);
        }
      });
    }
  };
  /**
   * Whether a passage is kept as the game has it (ADR 0117): most parts of
   * both sides that may go are hidden (what the game ties in may stay), and
   * what the game's version brings back is back.
   */
  const keptAsTheGame = (passage: MapPassage) => {
    const gone = (side: 0 | 1) => {
      const going = passage.parts[side].filter((part) => part.hideable && goesWithSide(part));
      const hidden = going.filter((part) => shared.isHidden(part.object)).length;
      return hidden > 0 && hidden * 2 >= going.length;
    };
    const back =
      passageRestores(passage, "game").length === 0 || takesBack(choices, passage, "game");
    return gone(0) && gone(1) && back;
  };
  /**
   * Turns bringing back what a kept version stands on on or off (ADR 0117),
   * for the passages kept from now on, and for this one where one side's
   * version is kept.
   */
  const changeBringBack = (cluster: Cluster, on: boolean) => {
    setBringBack(on);
    remember("mallet.bringBack", on ? "on" : "off");
    const passage = cluster.passage?.passage;
    if (passage === undefined || keptAsTheGame(passage)) {
      return;
    }
    // The side kept: the other side's parts that may go are mostly hidden,
    // its own are not (a decision with spots held open counts too).
    const share = (side: 0 | 1) => {
      const going = passage.parts[side].filter((part) => part.hideable && goesWithSide(part));
      const hidden = going.filter((part) => shared.isHidden(part.object)).length;
      return going.length === 0 ? 0 : hidden / going.length;
    };
    const side =
      share(1) >= 0.5 && share(0) === 0 ? 0 : share(0) >= 0.5 && share(1) === 0 ? 1 : null;
    if (side === null) {
      return;
    }
    setPatchChoices(
      on
        ? withRestores(choices, passageRestores(passage, side))
        : withoutPassageRestores(choices, passage),
    );
  };
  /**
   * Takes a whole passage's decision back: its spots are open again, and
   * the parts decided on their own with it, and what it brought back, go.
   */
  const undecidePassage = (cluster: Cluster) => {
    const passage = cluster.passage?.passage;
    let next = choices;
    for (const { key } of cluster.spots) {
      next = undecideSpot(next, key);
    }
    if (passage !== undefined) {
      next = forgetObjects(
        withoutPassageRestores(next, passage),
        passage.parts.flat().map((part) => part.object),
      );
    }
    setPatchChoices(next);
    setOutcome(null);
    setVersion("now");
  };
  /** Hides the parts of a passage's side given up that stayed, as the user asks. */
  const hideAnyway = (objects: ObjectRef[]) => {
    let next = choices;
    for (const object of objects) {
      next = chooseObject(next, object, true);
    }
    setPatchChoices(next);
  };
  // What of the side given up stays in the passage opened, as it is
  // decided now: named in its head, not left behind in silence.
  const passageStays = useMemo(() => {
    const passage = openedPassage?.passage?.passage;
    if (passage === undefined) {
      return [];
    }
    // Decided against one side: wholly, or with spots left open around
    // parts that stay (what they walk on, or what the game ties in).
    const decided = shared.decisionOfPassage(passage);
    const against = new Set(
      (openedPassage?.spots ?? []).flatMap(({ item }) => {
        const value = shared.decisionOf(item.spot);
        return value === undefined ? [] : [(value ?? "").toLowerCase()];
      }),
    );
    const [only] = [...against];
    const facts = passageFacts(passage, tiesNow, passageWalked);
    // Every spot still open holds a part of that side that stays.
    const held = (plugin: string) =>
      (openedPassage?.spots ?? [])
        .filter(({ item }) => shared.decisionOf(item.spot) === undefined)
        .every(({ item }) =>
          (item.spot.parts ?? []).some(
            (part) => part.plugin.toLowerCase() === plugin && fateOf(part.object, facts) !== "go",
          ),
        );
    const loser =
      decided.type === "hidden"
        ? decided.plugin.toLowerCase()
        : decided.type === "mixed" &&
            decided.open > 0 &&
            against.size === 1 &&
            only !== undefined &&
            held(only)
          ? only
          : undefined;
    const losing = passage.plugins.findIndex((plugin) => plugin.toLowerCase() === loser);
    if (losing !== 0 && losing !== 1) {
      return [];
    }
    return staying(sideParts(passage, passageSegments, losing), shared.hiddenKeys, facts);
  }, [openedPassage, shared, passageSegments, tiesNow, passageWalked]);
  const hiddenObjects = shared.hiddenObjects;
  // The suggestion about a mod that collides widely, when the list is
  // narrowed to that mod or to a pair with it (ADR 0043, 0061).
  const wide = useMemo(() => {
    const names = [...(pairAt ?? []), ...(needle.length >= 3 ? [needle] : [])].map((name) =>
      name.toLowerCase(),
    );
    return wideFindings(report.findings, ignored).filter((rendered) => {
      const mod = String(rendered.finding.args.mod ?? "").toLowerCase();
      return mod !== "" && names.some((name) => mod === name || mod.includes(name));
    });
  }, [report.findings, ignored, pairAt, needle]);
  const wideBanners = wide.map((rendered) => (
    <WideAdvice key={rendered.finding.id} rendered={rendered} />
  ));
  // A plugin of a mod switched off in Vortex that the game still loads.
  const stillLoaded = useMemo(() => {
    const found = new Map<string, string>();
    for (const plugin of report.switchedOffPlugins ?? []) {
      if (plugin.loaded) {
        found.set(plugin.plugin.toLowerCase(), plugin.mod.name);
      }
    }
    return found;
  }, [report.switchedOffPlugins]);
  const offHere = current?.sides.find((side) => stillLoaded.has(side.plugin.toLowerCase()));
  // What takes it out, on the spot as on the mod's page (ADR 0073).
  const offFinding =
    offHere === undefined
      ? undefined
      : report.findings.find(
          (rendered) =>
            rendered.finding.kind === STILL_LOADED &&
            String(rendered.finding.args.plugin ?? "").toLowerCase() ===
              offHere.plugin.toLowerCase(),
        );
  const offNote = offHere !== undefined && (
    <Notice
      tone="warning"
      row
      className="still-loaded-note"
      actions={
        offFinding !== undefined && (
          <>
            <DisablePluginsButton rendered={offFinding} />
            <ShowFilesButton files={stillFiles(offFinding)} />
          </>
        )
      }
    >
      <p>
        {switchedOffTexts[lang].stillLoadedSpot(
          stillLoaded.get(offHere.plugin.toLowerCase()) ?? offHere.plugin,
          offHere.plugin,
        )}
      </p>
    </Notice>
  );
  const toPatch = (
    <button
      type="button"
      className="primary small work-action"
      title={t.workToPatch(hiddenObjects.length)}
      aria-label={t.workToPatch(hiddenObjects.length)}
      onClick={showPatch}
    >
      {t.viewPatch}
      <span className="work-action-count">{hiddenObjects.length}</span>
    </button>
  );
  // Every place's suggestion at once, by the rule Step by step uses too
  // (`take-suggestions.ts`), with what Step by step measured.
  const survey = measuredPlaces.of(report);
  const suggested = suggestedPlaces(places, survey);
  const takeAll = () =>
    take.run(async () => {
      const before = choicesNow.current;
      const result = await takeEverySuggestion(api, {
        choices: before,
        clusters: places,
        survey,
        worlds: report.map.worlds,
      });
      const after =
        result.choices === before ? before : withBatch(choicesNow.current, before, result.choices);
      if (result.choices !== before) {
        setPatchChoices(after);
      }
      setTaken({ result: { ...result, choices: after }, before });
    });
  const takeSuggestions = (suggested.length > 0 || taking) && (
    <button
      type="button"
      className="small work-action"
      title={`${stepTexts.take(suggested.length)}. ${stepTexts.takeTip}`}
      aria-label={stepTexts.take(suggested.length)}
      disabled={taking}
      onClick={() => {
        void takeAll();
      }}
    >
      <Icon of={Sparkles} />
      <span className="work-action-count">{suggested.length}</span>
    </button>
  );
  // Where a place the batch left open is: its passage, or its first open spot.
  const placeLabel = (key: string) => {
    const place = places.find((candidate) => candidate.key === key);
    const first = place?.spots
      .map((member) => byKey.get(member.key))
      .find((item) => item !== undefined);
    if (place === undefined || first === undefined) {
      return null;
    }
    return `${first.region.label}: ${first.mods.label}`;
  };
  const goToPlace = (key: string) => {
    const place = places.find((candidate) => candidate.key === key);
    const items = (place?.spots ?? []).flatMap((member) => {
      const item = byKey.get(member.key);
      return item === undefined ? [] : [item];
    });
    const item = items.find((one) => decision(one) === undefined) ?? items[0];
    if (place === undefined || item === undefined) {
      return;
    }
    reveal(item);
    if (place.passage !== undefined) {
      setCurrentKey(item.key);
      openPassage(place.key);
    } else {
      go(item);
    }
  };
  const takeFailure = <ActionFailure error={take.error} lang={lang} />;
  const takenNote = taken !== null && (
    <TakenNote
      result={taken.result}
      labelOf={placeLabel}
      onGo={goToPlace}
      onUndo={
        sameChoices(choices, taken.result.choices) && taken.result.choices !== taken.before
          ? () => {
              setPatchChoices(taken.before);
              setTaken(null);
            }
          : null
      }
    />
  );
  // Collisions that name no spot to look at, listed apart.
  const withSpots = new Set(items.map((item) => item.spot.finding));
  const spotless = report.findings.filter(
    (rendered) => isCollision(rendered) && !withSpots.has(rendered.finding.id),
  ).length;
  const also = spotless > 0 && (
    <Disclosure className="work-also" title={own.also} hint={own.alsoNote} aside={spotless}>
      <TaskList findings={report.findings} filter="collisions" exclude={withSpots} />
    </Disclosure>
  );

  // Going to the conflict an object's card names (ADR 0102): its place
  // opens in the list with the spot picked, the view frames it, and no
  // filter of the list hides it.
  // The spot gone to last, which the list opens and marks while a passage is framed.
  const [revealed, setRevealed] = useState<{ key: string; at: number } | null>(null);
  const reveal = (item: Item) => {
    if (!kinds.has(item.kind)) {
      setKinds(new Set([...kinds, item.kind]));
    }
    // A passage's group lists its decided spots anyway.
    if (hideDecided && decision(item) !== undefined && groupOf(item, by).passage === undefined) {
      setHideDecided(false);
    }
    if (pinnedOnly && !pins.has(item.key)) {
      setPinnedOnly(false);
    }
    if (needle !== "" && !item.text.includes(needle)) {
      setQuery("");
    }
  };
  const goToConflict = (target: ConflictTarget) => {
    const key = target.spot === null ? null : spotKey(target.spot);
    const cluster =
      target.passage === null
        ? undefined
        : passageClusters.find((candidate) => candidate.key === target.passage?.key);
    const item =
      (key === null ? undefined : byKey.get(key)) ??
      cluster?.spots.map((member) => byKey.get(member.key)).find((found) => found !== undefined);
    if (item === undefined) {
      return;
    }
    reveal(item);
    if (cluster !== undefined) {
      setCurrentKey(item.key);
      openPassage(cluster.key);
    } else {
      go(item);
    }
    setRevealed({ key: item.key, at: Date.now() });
  };
  // A spot handed over from another page shows in the list as well.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only a spot handed over is revealed.
  useEffect(() => {
    const item = startKey === null ? undefined : byKey.get(startKey);
    if (item !== undefined) {
      reveal(item);
    }
  }, [startKey]);
  const reasonPage = { worlds: report.map.worlds, goTo: goToConflict };

  // The spot the view shows, as below.
  const viewed = passageItem ?? current;
  // What the patch hides without a conflict, by the region of the list it
  // stands in: from the notes where they say, else where the view holds it.
  const orphans = useMemo(() => {
    const worlds = new Map(report.map.worlds.map((world) => [world.name, world]));
    const loaded = new Map(
      (passageArea?.objects ?? []).map((object) => [matchKey(object.id), object]),
    );
    const viewPlace =
      viewed === null
        ? null
        : viewed.spot.location.type === "interior"
          ? { interior: true, place: viewed.spot.location.cell }
          : { interior: false, place: viewed.spot.location.world };
    const found = new Map<string, { group: Group; objects: Orphan[] }>();
    for (const { object, note } of hiddenWithoutConflict(shared)) {
      const there = loaded.get(matchKey(object));
      const at =
        note?.place != null
          ? { interior: note.interior === true, place: note.place, position: note.at ?? null }
          : there !== undefined && viewPlace !== null
            ? { ...viewPlace, position: there.position }
            : null;
      if (at === null) {
        continue;
      }
      const group = regionOf(t, worlds, at);
      const entry = found.get(group.key) ?? { group, objects: [] };
      entry.objects.push({ object, name: there?.name ?? null, at: at.position });
      found.set(group.key, entry);
    }
    return found;
  }, [report, shared, passageArea, viewed, t]);

  // What narrows the list: kinds switched off, decided spots left out, only the pinned.
  const activeFilters =
    WORK_KINDS.filter((kind) => !kinds.has(kind)).length +
    (hideDecided ? 1 : 0) +
    (pinnedOnly ? 1 : 0);

  if (items.length === 0) {
    return (
      <section className="work">
        <div className="work-actions">{toPatch}</div>
        {wideBanners}
        <EmptyState>{t.workEmpty}</EmptyState>
        {also}
      </section>
    );
  }
  // The pair opened below the spot's panel, with its spots.
  const pairItems = openedPair === null ? [] : items.filter((item) => item.mods.key === openedPair);
  const pairPanel = pairItems[0] !== undefined && (
    <PairPanel
      findings={pairItems[0].pairs}
      spots={pairItems}
      decision={decision}
      duels={report.duels}
      onDecideMods={decideMods}
      onClose={() => setOpenedPair(null)}
    />
  );
  const passage = current === null ? [] : (passages.get(current.passage) ?? []);
  const currentInPassage =
    current === null
      ? undefined
      : passageClusters.find((cluster) => cluster.key === current.passage);
  // The spot the panel and the view are about: a passage's first while the
  // passage is open.
  const shownItem = passageItem ?? current;

  return (
    <section className="work work-spots">
      {takeFailure}
      {takenNote}
      <div className="work-bench">
        <div className="work-left">
          <Toolbar stacked className="work-filters">
            <div className="work-actions">
              {takeSuggestions}
              {toPatch}
              <ListProgress
                decided={decidedCount}
                total={ordered.length}
                asideCount={notShownCount}
                aside={
                  notShownCount > 0
                    ? own.notShown(
                        notShownCount,
                        notShown
                          .map((entry) => `${t.spotKinds[entry.kind]} ${entry.open}`)
                          .join(", "),
                      )
                    : null
                }
              />
            </div>
            {wideBanners}
            <div className="work-filter-row">
              <FilterMenu
                label={bar.filter}
                active={activeFilters}
                activeHint={bar.filterActive(activeFilters)}
                groups={[
                  WORK_KINDS.map((kind) => ({
                    id: kind,
                    on: kinds.has(kind),
                    colour: `var(--spot-${kind})`,
                    label: t.spotKinds[kind],
                    count: counts[kind],
                    hint: t.spotKindHints[kind],
                    onChange: (on: boolean) => {
                      const next = new Set(kinds);
                      if (on) {
                        next.add(kind);
                      } else {
                        next.delete(kind);
                      }
                      setKinds(next);
                      remember("mallet.workKinds3", [...next].join(","));
                    },
                  })),
                  [
                    {
                      id: "hide-decided",
                      on: hideDecided,
                      label: t.workHideDecided,
                      onChange: (on: boolean) => {
                        setHideDecided(on);
                        remember("mallet.workHideDecided", on ? "on" : "off");
                      },
                    },
                    ...(pins.size > 0 || pinnedOnly
                      ? [
                          {
                            id: "pinned",
                            on: pinnedOnly,
                            icon: <PinIcon />,
                            label: pinText.filter(pins.size),
                            onChange: (on: boolean) => {
                              setPinnedOnly(on);
                              remember("mallet.workPinned", on ? "on" : "off");
                            },
                          },
                        ]
                      : []),
                  ],
                ]}
              />
              <label className="work-group-by">
                <span className="aside">{t.workGroupBy}</span>
                <Select
                  className="small"
                  value={by}
                  title={bar.groupHint[by]}
                  onChange={(event) => changeBy(event.target.value as Grouping)}
                >
                  <option value="region" title={bar.groupHint.region}>
                    {t.workByRegion}
                  </option>
                  <option value="mods" title={bar.groupHint.mods}>
                    {t.workByMods}
                  </option>
                  <option value="passage" title={bar.groupHint.passage}>
                    {p.groupBy}
                  </option>
                </Select>
              </label>
            </div>
            <SearchSort
              value={query}
              onChange={setQuery}
              placeholder={t.workSearch}
              orders={SORTINGS.map((id) => ({
                id,
                label: own.orders[id],
                up: id.endsWith("up"),
              }))}
              order={sort}
              onOrder={changeSort}
            />
          </Toolbar>
          <WorkList
            groups={groups}
            by={by}
            current={openedPassage === null ? current : null}
            listing={listing}
            searching={needle !== ""}
            decision={decision}
            pins={pins}
            checkedOf={(item) => checkedOfSpots([item.key])}
            markOf={(item) => markOfSpots([item.key])}
            onPick={go}
            passageAt={openedPassage?.key ?? null}
            onPassage={openPassage}
            orphans={by === "region" ? orphans : new Map()}
            revealed={revealed}
          />
          <ListFooter
            onPrevious={() => go(step(-1, shown))}
            onNext={() => go(step(1, shown))}
            onNextOpen={() => go(step(1, (item) => decision(item) === undefined))}
            advance={{
              on: advance,
              label: t.workAfterDecide,
              hint: t.workAfterDecideHint,
              onChange: changeAdvance,
            }}
          />
          {also}
        </div>
        <div className="work-stage">
          {offNote}
          {shownItem === null ? (
            <EmptyState>{t.workPickSpot}</EmptyState>
          ) : (
            <Spot
              report={report}
              reasonPage={reasonPage}
              item={shownItem}
              frame={framed?.frame ?? null}
              passageView={
                openedPassage === null
                  ? null
                  : {
                      head: (up) => (
                        <>
                          <PassageHead
                            up={up}
                            cluster={openedPassage}
                            worlds={report.map.worlds}
                            decided={
                              openedPassage.passage === undefined
                                ? { type: "open" }
                                : shared.decisionOfPassage(openedPassage.passage.passage)
                            }
                            segments={passageSegments}
                            outcome={
                              outcome !== null && outcome.done.key === openedPassage.key
                                ? outcome.done
                                : null
                            }
                            pending={deciding}
                            stays={passageStays}
                            previewed={
                              previewed === null || version === "now" || version === null
                                ? null
                                : {
                                    side: version,
                                    stays: previewed.stays,
                                    restored: previewed.restored,
                                  }
                            }
                            gameKept={
                              openedPassage.passage !== undefined &&
                              keptAsTheGame(openedPassage.passage.passage)
                            }
                            bringBack={bringBack}
                            onBringBack={(on) => changeBringBack(openedPassage, on)}
                            onHideAnyway={hideAnyway}
                            onKeep={(side) => keepWhole(openedPassage, side)}
                            onLook={setVersion}
                            looks={{
                              looked: lookedAway,
                              isHidden: shared.isHidden,
                              onLook: (objects, away) => {
                                const next = new Set(lookedAway);
                                for (const object of objects) {
                                  if (away) {
                                    next.add(matchKey(object));
                                  } else {
                                    next.delete(matchKey(object));
                                  }
                                }
                                setLookedAway(next);
                              },
                              onShow: (objects) => setPatchChoices(shared.show(objects)),
                            }}
                            onUndecide={() => undecidePassage(openedPassage)}
                            checkedDay={checkedOfSpots(
                              openedPassage.spots.map((member) => member.key),
                            )}
                            notFine={markOfSpots(openedPassage.spots.map((member) => member.key))}
                            onUndo={() => {
                              if (outcome !== null) {
                                setPatchChoices(outcome.before);
                                setOutcome(null);
                              }
                            }}
                            onHideAgain={() => {
                              if (outcome === null) {
                                return;
                              }
                              let next = choices;
                              for (const object of outcome.done.byHand) {
                                next = chooseObject(next, object, true);
                              }
                              setPatchChoices(next);
                              setOutcome({ ...outcome, done: { ...outcome.done, byHand: [] } });
                            }}
                          />
                          {(tiesFailed || passageWalksFailed || unknownAt !== null) && (
                            <LookupUnknown
                              what={tiesFailed || unknownAt === "ties" ? "ties" : "walks"}
                              lang={lang}
                              onRetry={() => {
                                setUnknownAt(null);
                                setTiesAttempt((n) => n + 1);
                                retryPassageWalks();
                              }}
                            />
                          )}
                        </>
                      ),
                      focus: openedPassage.passage?.keys ?? new Set(),
                      plain: version !== "now" || !marks,
                      previewObjects: [],
                      // The place as keeping that version leaves it: the
                      // decision's own rule, so that deciding hides exactly this.
                      hiddenObjects:
                        previewed !== null
                          ? shared.whatIf(previewed.choices).hiddenObjects
                          : lookedAway.size === 0
                            ? null
                            : [
                                ...hiddenObjects,
                                ...(openedPassage.passage?.passage.parts ?? [])
                                  .flat()
                                  .map((part) => part.object)
                                  .filter((object) => lookedAway.has(matchKey(object))),
                              ],
                      restores: previewed === null ? null : restoresOf(previewed.choices),
                    }
              }
              onArea={setPassageArea}
              onLayer={setPassageLayer}
              passageNote={
                openedPassage === null &&
                currentInPassage !== undefined &&
                currentInPassage.passage !== undefined
                  ? {
                      name: passagePlace(currentInPassage.passage.passage, report.map.worlds),
                      onOpen: () => openPassage(currentInPassage.key),
                    }
                  : null
              }
              checkedDay={checkedOfSpots(
                openedPassage === null
                  ? [shownItem.key]
                  : openedPassage.spots.map((member) => member.key),
              )}
              notFine={markOfSpots(
                openedPassage === null
                  ? [shownItem.key]
                  : openedPassage.spots.map((member) => member.key),
              )}
              ordered={ordered}
              passage={passage}
              decided={decision(shownItem)}
              ownChoice={shownItem.key in choices}
              choices={choices}
              hiddenObjects={hiddenObjects}
              preview={preview}
              marks={marks}
              notesInFull={notesInFull}
              onNotesInFull={(next) => {
                setNotesInFull(next);
                remember("mallet.workNotes", next ? "on" : "off");
              }}
              onPreview={togglePreview}
              onDecide={(plugin) => decide(shownItem, plugin)}
              keptAsGame={keptAsGame(shownItem)}
              onGame={() => decideGame(shownItem)}
              onUndecide={() => undecide(shownItem)}
              onDecideMods={decideMods}
              onOpenPair={() => setOpenedPair(shownItem.mods.key)}
              onOpenMods={setOpenedPair}
              by={by}
              places={places}
              pairPanel={pairPanel}
              onDecidePassage={decidePassage}
              onObject={hideOrShow}
              onMergeDoors={(group, plan) => mergeDoors(shownItem, group, plan)}
              onDoor={hideOrShow}
              onPick={(spot) => {
                const key = spotKey(spot);
                go(key === null ? null : (byKey.get(key) ?? null));
              }}
            />
          )}
        </div>
      </div>
    </section>
  );
}

/** An object the patch hides without a conflict, as the list offers it again (ADR 0102). */
interface Orphan {
  object: ObjectRef;
  /** Its name, where the view holds it. */
  name: string | null;
  /** Where it stands, if known. */
  at: readonly number[] | null;
}

/**
 * Makes the objects a place's patch hides without a conflict glow in the 3D
 * view for a moment, like the locate button of one object (ADR 0105); where
 * the view does not hold them, an arrow points to where they stand.
 */
function flashOrphans(objects: Orphan[]) {
  const centre = framing(objects.flatMap(({ at }) => (at !== null && at.length >= 3 ? [at] : [])));
  locate(
    objects.map(({ object }) => object),
    centre?.target ?? null,
  );
}

/**
 * The objects a place's patch hides without a conflict (ADR 0102), as a
 * small group under its spots: each to find in the view and to show again.
 * Clicking its heading makes them all glow in the view (ADR 0105).
 */
function Orphans({ objects }: { objects: Orphan[] }) {
  const r = useObjectReasonTexts();
  const { decisions, setChoices } = useDecisions();
  return (
    <Disclosure
      className="work-orphans"
      hint={`${r.withoutConflictHint} ${r.flashHint}`}
      title={
        <>
          <Eye open={false} /> {r.withoutConflict}
        </>
      }
      aside={objects.length}
      onToggle={(now) => {
        // Opening the group makes its objects glow in the view (ADR 0105).
        if (now) {
          flashOrphans(objects);
        }
      }}
    >
      <ul>
        {objects.map(({ object, name, at }) => (
          <li key={matchKey(object)}>
            <span title={object.plugin}>
              {name ??
                r.unnamed(
                  object.plugin,
                  object.localId.toString(16).padStart(6, "0").toUpperCase(),
                )}
            </span>
            <LocateButton objects={[object]} at={at} />
            <SignButton
              icon={<Eye open />}
              label={r.showAgain}
              onClick={() => setChoices(decisions.show([object]))}
            />
          </li>
        ))}
      </ul>
    </Disclosure>
  );
}

interface WorkListProps {
  groups: { group: Group; items: Item[] }[];
  by: Grouping;
  current: Item | null;
  /** How the filters narrow the groups; a passage's group keeps its decided spots. */
  listing: Listing<Item>;
  /** Whether a search is on: every group with a find is open. */
  searching: boolean;
  decision: (item: Item) => string | null | undefined;
  /** The spots pinned to solve later, by key. */
  pins: Set<string>;
  /** The day a visit in the game found a spot fine, by its key or its place. */
  checkedOf: (item: Item) => number | null;
  /** What a visit in the game found not fine at a spot: by its key or its place. */
  markOf: (item: Item) => NotFineMark | null;
  onPick: (item: Item) => void;
  /** The passage framed in the view, by key. */
  passageAt: string | null;
  /** Frames a passage in the view, to decide it as a whole (ADR 0072). */
  onPassage: (key: string) => void;
  /** What the patch hides without a conflict, by the key of the region it stands in (ADR 0102). */
  orphans: Map<string, { group: Group; objects: Orphan[] }>;
  /** The spot gone to from an object's card (ADR 0102): its group opens, and it is marked. */
  revealed: { key: string; at: number } | null;
}

/** The spots by group; the group of the current spot is open, others open on a click. */
function WorkList({
  groups,
  by,
  current,
  listing,
  searching,
  decision,
  pins,
  checkedOf,
  markOf,
  onPick,
  passageAt,
  onPassage,
  orphans,
  revealed,
}: WorkListProps) {
  const r = useObjectReasonTexts();
  const { t, lang } = useSession();
  const g = gameCheckTexts[lang];
  const pinText = usePinTexts();
  const [open, setOpen] = useState<Set<string>>(new Set());
  const currentGroup = current === null ? null : groupOf(current, by).key;
  const list = useRef<HTMLDivElement>(null);
  // The current spot stays in sight when it changes.
  const currentKey = current?.key;
  useEffect(() => {
    if (currentKey === undefined) {
      return;
    }
    const row = list.current?.querySelector<HTMLElement>(`[data-key="${CSS.escape(currentKey)}"]`);
    row?.scrollIntoView({ block: "nearest" });
  }, [currentKey]);
  // A spot gone to from an object's card: its group opens, and it comes into sight.
  const marked = current === null ? (revealed?.key ?? null) : null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: only a new reveal opens a group.
  useEffect(() => {
    const found = groups.find(({ items }) => items.some((item) => item.key === revealed?.key));
    if (revealed === null || found === undefined) {
      return;
    }
    setOpen((before) => new Set([...before, found.group.key]));
    window.requestAnimationFrame(() => {
      const row = list.current?.querySelector<HTMLElement>(
        `[data-key="${CSS.escape(revealed.key)}"]`,
      );
      row?.scrollIntoView({ block: "nearest" });
    });
  }, [revealed]);

  // Regions with nothing but objects hidden without a conflict come last.
  const listed = new Set(groups.map(({ group }) => group.key));
  const alone = [...orphans.values()].filter(({ group }) => !listed.has(group.key));
  return (
    <div className="work-list" ref={list}>
      {groups.map(({ group, items }) => {
        // A passage is a checklist: its decided spots go below, never away.
        const checklist = group.passage !== undefined;
        const visible = rowsOf(items, checklist, listing);
        const without = orphans.get(group.key)?.objects ?? [];
        if (visible.length === 0 && without.length === 0) {
          return null;
        }
        const isOpen = searching || open.has(group.key) || group.key === currentGroup;
        const decided = items.filter((item) => decision(item) !== undefined).length;
        const kinds = WORK_KINDS.map((kind) => ({
          kind,
          count: items.filter((item) => item.kind === kind).length,
        })).filter((entry) => entry.count > 0);
        return (
          <section
            className="work-group"
            key={group.key}
            data-done={decided === items.length || undefined}
          >
            <button
              type="button"
              className="work-group-head"
              aria-expanded={isOpen}
              aria-current={
                group.passage !== undefined && group.passage === passageAt ? "true" : undefined
              }
              data-passage={group.passage === undefined ? undefined : true}
              onClick={(event) => {
                // The sign of what is hidden without a conflict makes it glow in the view
                // (ADR 0105), and opens the list of it; it never closes the group.
                if (
                  without.length > 0 &&
                  event.target instanceof Element &&
                  event.target.closest(".icon-badge") !== null
                ) {
                  flashOrphans(without);
                  if (!isOpen) {
                    setOpen(new Set(open).add(group.key));
                  }
                  return;
                }
                const next = new Set(open);
                // A passage's name frames the passage; it closes only when framed already.
                if (group.passage !== undefined && group.passage !== passageAt) {
                  next.add(group.key);
                  onPassage(group.passage);
                } else if (isOpen) {
                  next.delete(group.key);
                } else {
                  next.add(group.key);
                }
                setOpen(next);
              }}
            >
              <span className="work-group-name">
                {group.label}
                {group.aside !== null && <span className="aside"> · {group.aside}</span>}
              </span>
              <span className="work-group-counts">
                {kinds.map(({ kind, count }) => (
                  <Chip key={kind} colour={`var(--spot-${kind})`} title={t.spotKinds[kind]}>
                    <span className="visually-hidden">{t.spotKinds[kind]} </span>
                    {count}
                  </Chip>
                ))}
                {without.length > 0 && (
                  <IconBadge
                    icon={<Eye open={false} />}
                    count={without.length}
                    label={`${r.withoutConflict} · ${r.flashHint}`}
                    tone="warning"
                  />
                )}
                <span className="aside">
                  {decided}/{items.length}
                </span>
              </span>
            </button>
            {isOpen && without.length > 0 && <Orphans objects={without} />}
            {isOpen && (
              <ul className="work-items">
                {visible.map((item, index) => {
                  const day = checkedOf(item);
                  const mark = markOf(item);
                  return (
                    <li
                      key={item.key}
                      className={
                        index > 0 && visible[index - 1]?.passage === item.passage
                          ? "work-in-passage"
                          : undefined
                      }
                    >
                      <button
                        type="button"
                        className="work-item"
                        aria-current={item === current || item.key === marked ? "true" : undefined}
                        data-key={item.key}
                        data-done={(checklist && decision(item) !== undefined) || undefined}
                        onClick={() => onPick(item)}
                      >
                        <PlaceIcon shape="circle" origin="spot" kind={item.kind} />
                        <span className="work-item-text">
                          <span className="work-item-names">
                            {[
                              ...new Set(
                                item.sides.map((side) => side.parts[0]?.name ?? side.plugin),
                              ),
                            ].join(" · ")}
                          </span>
                          <span className="aside">
                            {by === "mods"
                              ? item.region.label
                              : item.sides.map((side) => side.plugin).join(" · ")}
                          </span>
                        </span>
                        {pins.has(item.key) && (
                          <span className="work-pin" title={pinText.pinned}>
                            <PinIcon />
                          </span>
                        )}
                        {day !== null && (
                          <span
                            className="work-checked-mark"
                            title={g.checkedBadge(dayOf(day, lang))}
                          >
                            <Icon of={Check} />
                          </span>
                        )}
                        {mark !== null && <NotFineSign mark={mark} className="work-checked-mark" />}
                        <Status decided={decision(item)} doors={item.spot.doors} />
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </section>
        );
      })}
      {alone.map(({ group, objects }) => (
        <section className="work-group" key={group.key}>
          <div className="work-group-head work-group-plain">
            <span className="work-group-name">
              {group.label}
              {group.aside !== null && <span className="aside"> · {group.aside}</span>}
            </span>
            <span className="work-group-counts">
              <IconBadge
                icon={<Eye open={false} />}
                count={objects.length}
                label={`${r.withoutConflict} · ${r.flashHint}`}
                tone="warning"
                onClick={() => flashOrphans(objects)}
              />
            </span>
          </div>
          <Orphans objects={objects} />
        </section>
      ))}
    </div>
  );
}

/** What is decided for a spot, as a small mark. */
function Status({
  decided,
  doors,
}: {
  decided: string | null | undefined;
  /** The spot's doors, where it is a group of stacked doors. */
  doors?: DoorGroup | null;
}) {
  const { t, lang } = useSession();
  if (decided === undefined) {
    return <span className="work-status open">{t.workOpen}</span>;
  }
  // Merged doors: the one kept is named (ADR 0067).
  const kept = keptLabel(doors, decided);
  if (kept !== null) {
    return <span className="work-status hidden">{doorTexts[lang].statusKept(kept)}</span>;
  }
  if (decided === null) {
    return <span className="work-status kept">{t.workKept}</span>;
  }
  return (
    <span className="work-status hidden" title={t.workHidden(decided)}>
      {t.workHidden(shortName(decided))}
    </span>
  );
}

/** A plugin's name without its extension, to fit a small mark. */
function shortName(plugin: string): string {
  return plugin.replace(/\.(esp|esm|esl)$/i, "");
}

/**
 * What makes the spot's stage frame a passage (ADR 0072): the camera kept
 * on it, and while the passage itself is open its head in place of the
 * spot's panel. The stage stays the same, so nothing is read anew.
 */
interface SpotFrameProps {
  frame?: StageFrame | null;
  passageView?: {
    /** The panel of the passage, given the line that escalates from it. */
    head: (up: ReactNode) => ReactNode;
    focus: Set<string>;
    plain: boolean;
    previewObjects: ObjectRef[];
    /** What the view shows hidden while one version is previewed, instead of what the patch hides now. */
    hiddenObjects: ObjectRef[] | null;
    /** The versions taken back the view draws while one version is previewed (ADR 0117). */
    restores: ReturnType<typeof restoresOf> | null;
  } | null;
  /** Told about the objects the view reads, besides the spot's own use. */
  onArea?: (area: AreaObjects | null) => void;
  /** Told about the view's layer of objects, to measure what it shows. */
  onLayer?: (layer: AreaLayer | null) => void;
}

interface SpotProps {
  report: RenderedReport;
  /** What the object cards of the view tell and where they go to a conflict (ADR 0102). */
  reasonPage: ObjectReasonPage;
  item: Item;
  /** The passage the spot is part of, named in its head with the way to decide it whole. */
  passageNote: { name: string; onOpen: () => void } | null;
  /** The day (Unix milliseconds) a visit in the game found the spot fine, if one did. */
  checkedDay: number | null;
  /** What a visit in the game found not fine at the spot, if it did. */
  notFine: NotFineMark | null;
  /** The spots of the list, drawn as pins where they are in the same world. */
  ordered: Item[];
  /** The spots of its passage, itself among them. */
  passage: Item[];
  decided: string | null | undefined;
  /** Whether this spot has a choice of its own rather than its pair's. */
  ownChoice: boolean;
  choices: PatchChoices;
  hiddenObjects: ObjectRef[];
  preview: Set<string>;
  marks: boolean;
  /** Whether the notes are shown in full rather than as badges in their cards. */
  notesInFull: boolean;
  onNotesInFull: (inFull: boolean) => void;
  onPreview: (plugin: string) => void;
  onDecide: (plugin: string | null) => void;
  /** Whether the spot is kept as the game had it: neither mod's part stays. */
  keptAsGame: boolean;
  /** Keeps the spot as the game had it. */
  onGame: () => void;
  onUndecide: () => void;
  onDecideMods: (pairs: Pair[], plugin: string | null) => void;
  /** Opens the pair of this spot's two mods, to decide it as a whole. */
  onOpenPair: () => void;
  /** Opens a pair of mods, by its key, to decide it as a whole. */
  onOpenMods: (key: string) => void;
  /** How the list is grouped, which says what the spot escalates to first. */
  by: Grouping;
  /** Every place, for the ways out of a troublemaker. */
  places: readonly Cluster[];
  /** The pair opened, below the panel. */
  pairPanel: ReactNode;
  /** Decides spots for `plugin` and hides `extra` with it, each with its note why (ADR 0102). */
  onDecidePassage: (
    passage: Item[],
    plugin: string,
    extra: ObjectRef[],
    notes?: HiddenWithNotes,
  ) => void;
  onObject: (object: ObjectRef, hide: boolean) => void;
  /** Merges stacked doors into the one `plan` keeps (ADR 0067). */
  onMergeDoors: (group: DoorGroup, plan: DoorMerge | null) => void;
  /** Hides a door of stacked doors, or shows it again, through the door decision. */
  onDoor: (object: ObjectRef, hide: boolean) => void;
  onPick: (spot: MapSpot) => void;
}

/** The spot looked at: what it is, what to do about it, and the place in 3D. */
function Spot(props: SpotProps & SpotFrameProps) {
  const { t, lang, showOnMap } = useSession();
  const own = collisionsTexts[lang];
  const k = useKeyTexts();
  const [bindings] = useKeyBindings();
  const { item, passage, preview, decided, marks } = props;
  const { spot, pairs } = item;
  const depth = spot.depth ?? null;
  // One door of stacked doors looked at alone in the view (ADR 0067).
  const [doorLook, setDoorLook] = useState<ObjectRef | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new spot looks at all again.
  useEffect(() => {
    setDoorLook(null);
  }, [item.key]);
  // What the patch hides, from the one source of every choice (ADR 0081).
  const hiddenKeys = useDecisions().decisions.hiddenKeys;
  const pairSpots = spotsOf(pairs);
  const modSides = sidesOfMods(pairs);
  // The objects of the area, to hide a whole passage of one mod.
  const [area, setArea] = useState<AreaObjects | null>(null);
  // One mod's objects here: what the magic wand above the view takes from
  // its part at its level (ADR 0103), and which mod is looked at without
  // them, before deciding.
  const [layer, setLayer] = useState<AreaLayer | null>(null);
  const toldLayer = props.onLayer;
  const onLayer = useCallback(
    (found: AreaLayer | null) => {
      setLayer(found);
      toldLayer?.(found);
    },
    [toldLayer],
  );
  const [wandLevel] = useWandLevel();
  const arrived = useLayerArrivals(layer, area !== null && wandLevel > 0);
  const [aroundPreview, setAroundPreview] = useState<string | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the wand measures again as models arrive.
  const nearby = useMemo(
    () => objectsWithWand(item.sides, area, layer, wandLevel),
    [item.sides, area, layer, wandLevel, arrived],
  );
  // Of the tied objects taken, those the game can do without (ADR 0046).
  const { api } = useSession();
  const place = spot.location.type === "interior" ? spot.location.cell : spot.location.world;
  // Asked again only when other objects are tied, not each time the wand measures.
  const tiedAll = [...nearby.values()].flatMap((found) => found?.tied ?? []);
  const tiedKey = tiedAll.map(matchKey).join(",");
  // biome-ignore lint/correctness/useExhaustiveDependencies: the key stands for the list.
  const tiedList = useMemo(() => tiedAll, [tiedKey]);
  const [letGo, setLetGo] = useState<Set<string>>(new Set());
  // Whether the game could not be asked: the tied objects then stay out of what the wand takes.
  const [letGoUnknown, setLetGoUnknown] = useState(false);
  const [letGoAttempt, setLetGoAttempt] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: "Try again" asks once more.
  useEffect(() => {
    setLetGo(new Set());
    setLetGoUnknown(false);
    if (tiedList.length === 0) {
      return;
    }
    let outdated = false;
    api
      .objectAnchors(place, tiedList)
      .then((answers) => {
        if (outdated) {
          return;
        }
        if (answers === null) {
          setLetGoUnknown(true);
        } else {
          setLetGo(
            new Set(
              answers
                .filter((answer) => answer.verdict !== "locked")
                .map((answer) => matchKey(answer.object)),
            ),
          );
        }
      })
      .catch(() => {
        if (!outdated) {
          setLetGoUnknown(true);
        }
      });
    return () => {
      outdated = true;
    };
  }, [api, place, tiedList, letGoAttempt]);
  const around = useMemo(() => {
    const all = new Map<string, { objects: ObjectRef[]; careful: number } | null>();
    for (const [plugin, found] of nearby) {
      if (found === null) {
        all.set(plugin, null);
        continue;
      }
      const allowed = found.tied.filter((object) => letGo.has(matchKey(object)));
      all.set(plugin, { objects: [...found.free, ...allowed], careful: allowed.length });
    }
    return all;
  }, [nearby, letGo]);
  const previewObjects = aroundPreview === null ? [] : (around.get(aroundPreview)?.objects ?? []);
  // A turn of the wand's knob makes what it takes glow for a moment.
  const wandBefore = useRef(wandLevel);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only a turn of the knob lights them.
  useEffect(() => {
    if (wandBefore.current === wandLevel) {
      return;
    }
    wandBefore.current = wandLevel;
    const lit = [...around.values()].flatMap((found) => found?.objects ?? []);
    if (layer !== null && lit.length > 0) {
      layer.pulse(lit);
    }
  }, [wandLevel]);
  // What the wand took stays lit in the colour of its mod (C7).
  const wandGlow = useMemo(() => {
    if (layer === null || area === null || wandLevel === 0) {
      return undefined;
    }
    const byKey = new Map(
      area.objects.map((object) => [objectKey(object.id.plugin, object.id.localId), object]),
    );
    const groups = item.sides.map((side, at) => ({
      at,
      objects: around.get(side.plugin.toLowerCase())?.objects ?? [],
    }));
    if (groups.every((group) => group.objects.length === 0)) {
      return undefined;
    }
    return (
      context: CanvasRenderingContext2D,
      toScreen: (point: [number, number, number]) => { x: number; y: number } | null,
    ) => {
      const style = getComputedStyle(document.documentElement);
      for (const group of groups) {
        const colour = style.getPropertyValue(group.at === 0 ? "--cb-blue" : "--cb-green").trim();
        for (const object of group.objects) {
          const placed = byKey.get(objectKey(object.plugin, object.localId));
          const box = placed === undefined ? null : layer.boxOf(placed, layer.drawnMove(placed.id));
          if (box !== null) {
            paintGlowBox(context, toScreen, box, colour || "#ffd54a");
          }
        }
      }
    };
  }, [layer, area, wandLevel, item.sides, around]);
  const [first, second] = modSides;
  // The paths characters walk on over the parts a choice here would hide
  // (ADR 0051), asked where the stage reads the place: a city inside its
  // walls in the worldspace whose land it stands on.
  const w = useWalkTexts();
  const { location } = spot;
  const walkPlace =
    location.type === "interior"
      ? location.cell
      : (props.report.map.worlds.find(
          (world) =>
            world.name === location.world || (world.children ?? []).includes(location.world),
        )?.name ?? location.world);
  const at = spotPosition(spot);
  const walkQueries = useMemo<WalkQuery[]>(
    () =>
      item.sides
        .filter((side) => side.hideable)
        .flatMap((side) => side.parts.map((part) => ({ id: part.object }))),
    [item],
  );
  // The repair of the paths over what a choice would hide, shown in the
  // view (ADR 0058).
  const [repairShown, setRepairShown] = useState<PathsOverlay | null>(null);
  const {
    walked,
    failed: walksFailed,
    retry: retryWalks,
  } = useWalkedState(
    item.key,
    walkPlace,
    location.type === "interior" || at === null ? null : [at[0], at[1]],
    walkQueries,
  );
  // Where characters walk is asked or could not be read: nothing that
  // takes parts away is offered on the word of "nobody walks here".
  const walksUnknown = walked === null;
  const unknownSay = actionTexts[lang].unknown;
  /** The parts of a side characters walk on, and how many pieces of path lie on them. */
  const walkedOf = (side: Pick<Side, "parts">) => {
    const parts = side.parts.filter(
      (part) => (walked?.get(objectKey(part.object.plugin, part.object.localId)) ?? 0) > 0,
    );
    const pieces = parts.reduce(
      (sum, part) => sum + (walked?.get(objectKey(part.object.plugin, part.object.localId)) ?? 0),
      0,
    );
    return { parts, pieces };
  };
  // Where characters could no longer go with a side's parts hidden (ADR
  // 0059): the ways are drawn for the side looked at without its parts.
  const walkCentre: [number, number] | null =
    location.type === "interior" || at === null ? null : [at[0], at[1]];
  // The third choice beside hiding and keeping: the smaller side set down elsewhere.
  const apartSides = useMemo(
    () =>
      item.sides.map((side) => ({
        plugin: side.plugin,
        parts: side.parts.map((part) => part.object),
        extra: around.get(side.plugin.toLowerCase())?.objects ?? [],
      })),
    [item.sides, around],
  );
  const apart = useMoveApart({
    kind: item.kind,
    place: walkPlace,
    centre: walkCentre,
    sides: apartSides,
    resetKey: item.key,
  });
  const leftWalked = item.sides.find(
    (side) =>
      side.hideable &&
      (preview.has(side.plugin) || decided === side.plugin) &&
      walkedOf(side).parts.length > 0,
  );
  const leftReach = useReach(
    walkPlace,
    walkCentre,
    leftWalked === undefined ? [] : walkedOf(leftWalked).parts.map((part) => part.object),
  );
  const paintReach = usePaintReach(leftReach);
  const paintOver = useMemo(
    () =>
      paintReach === undefined
        ? wandGlow
        : wandGlow === undefined
          ? paintReach
          : (
              context: CanvasRenderingContext2D,
              toScreen: (point: [number, number, number]) => { x: number; y: number } | null,
            ) => {
              paintReach(context, toScreen);
              wandGlow(context, toScreen);
            },
    [paintReach, wandGlow],
  );
  const n = spotNotesTexts[lang];
  // What the lines the view then draws mean, in one line over the view.
  const routesLegend =
    leftWalked === undefined ||
    leftReach === undefined ||
    leftReach === null ||
    leftReach.changes.length === 0
      ? null
      : (() => {
          const lost = leftReach.changes.filter((change) => change.outcome !== "longer").length;
          const name = shortName(leftWalked.plugin);
          return (
            <p className="routes-legend" role="note">
              <strong>
                {preview.has(leftWalked.plugin) ? n.routesPreview(name) : n.routesHidden(name)}
              </strong>
              {": "}
              {n.routesKey}
              {lost > 0 && <>, {n.routesNone}</>}
              {" · "}
              {n.routesCount(leftReach.changes.length, lost)}
            </p>
          );
        })();
  // The paths mode (ADR 0071): where characters walk around the spot.
  const listedSpots = useMemo(() => props.ordered.map((entry) => entry.spot), [props.ordered]);
  const pathsMode = usePathsMode({
    area,
    interior: location.type === "interior",
    hidden: props.hiddenObjects,
    spots: listedSpots,
    onOpen: props.onPick,
  });
  const shownPaths = useMemo(
    () => withPaths(pathsMode.overlay, repairShown),
    [pathsMode.overlay, repairShown],
  );
  /**
   * What hiding `parts` of a side does to the characters' paths (ADR 0051,
   * 0058, 0059): badges in the side's card, or the notes in full.
   */
  const sideNotes = (side: Side, parts: Side["parts"]) => {
    const { parts: walkedParts, pieces } = walkedOf({ parts });
    if (!side.hideable || walkedParts.length === 0) {
      return null;
    }
    const names = [...new Set(walkedParts.map((part) => part.name))].join(", ");
    const warning = w.spotWarning(names, shortName(side.plugin), pieces);
    return (
      <>
        <Notice
          tone="warning"
          badge={{
            icon: <PathIcon />,
            summary: n.walked,
            hint: warning,
            onShow: () => props.onPreview(side.plugin),
            shown: preview.has(side.plugin),
          }}
        >
          <Notice tone="warning" row className="walk-warning">
            {warning}
          </Notice>
        </Notice>
        <SideReach
          place={walkPlace}
          centre={walkCentre}
          objects={walkedParts.map((part) => part.object)}
          onShow={() => props.onPreview(side.plugin)}
          shown={preview.has(side.plugin)}
        />
        <RepairPaths
          place={walkPlace}
          centre={walkCentre}
          objects={parts.map((part) => part.object)}
          onShow={setRepairShown}
        />
      </>
    );
  };

  const bar = collisionsBarTexts[lang];
  const pa = usePassageTexts();
  const g = gameCheckTexts[lang];
  const keycap = (action: KeyAction) => firstKey(bindings, action, k);
  /** A tooltip with the key that does the same, as the user bound it. */
  const withKey = (words: string, key: string) => (key === "" ? words : `${words} (${key})`);
  const wt = useWandTexts();
  const tr = useTroubleTexts();
  const [, setWandLevel] = useWandLevel();
  const [waysOpen, setWaysOpen] = useState(false);
  // The door a choice in the bar keeps, while it is pointed at: its outcome shows in the panel.
  const [doorHover, setDoorHover] = useState<number | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new spot closes the ways out again.
  useEffect(() => {
    setWaysOpen(false);
  }, [item.key]);
  /** One mod's part here: its name, its objects with the eye, the wand's knob, what hiding it touches. */
  const sideColumn = (side: Side, at: number) => {
    const plugin = side.plugin.toLowerCase();
    const taken = around.get(plugin) ?? null;
    const objects = taken?.objects ?? [];
    const careful = taken?.careful ?? 0;
    const name = side.parts.map((part) => part.name).join(", ");
    const left = preview.has(side.plugin) || decided === side.plugin;
    return (
      <div className="spot-side" data-side={at === 0 ? "a" : "b"} key={side.plugin}>
        <div className="spot-side-head">
          <strong title={side.plugin}>{shortName(side.plugin)}</strong>
          <PreferenceMark spots={[spot]} plugin={side.plugin} />
          {passage.length > 1 && (
            <OverflowMenu
              align={at === 0 ? "start" : "end"}
              items={[
                {
                  label: own.passageHide(passage.length),
                  disabled: !side.hideable,
                  onClick: () => props.onDecidePassage(passage, side.plugin, []),
                },
              ]}
            />
          )}
        </div>
        <div className="spot-side-objects" data-left={left || undefined}>
          <button
            type="button"
            className="work-eye"
            aria-pressed={preview.has(side.plugin)}
            title={t.workPreviewWithout(name)}
            aria-label={t.workPreviewWithout(name)}
            onClick={() => props.onPreview(side.plugin)}
          >
            <Eye open={!left} />
          </button>
          <span className="spot-side-names" title={`${name}\n${side.plugin}`}>
            {name}
            {side.hideable && walkedOf(side).parts.length > 0 && (
              <>
                {" "}
                <PathIcon />
              </>
            )}
          </span>
          <LocateButton objects={side.parts.map((part) => part.object)} at={spot.position} />
        </div>
        <div className="spot-side-wand" title={wandLevelSay(wt, wandLevel)}>
          <IconButton
            icon={Minus}
            label={bar.wandLess}
            disabled={wandLevel === 0}
            onClick={() => setWandLevel(wandLevel - 1)}
          />
          <span
            className="spot-wand-level"
            title={bar.wandTakes(objects.length, shortName(side.plugin))}
          >
            <Icon of={WandSparkles} size={14} />
            {wandLevel}
            {taken !== null && wandLevel > 0 && (
              <span className="spot-wand-count">{objects.length}</span>
            )}
          </span>
          <IconButton
            icon={Plus}
            label={bar.wandMore}
            disabled={wandLevel >= WAND_TOP}
            onClick={() => setWandLevel(wandLevel + 1)}
          />
          {taken !== null && wandLevel > 0 && (
            <>
              <button
                type="button"
                className="small work-eye-button"
                aria-pressed={aroundPreview === plugin}
                disabled={objects.length === 0}
                title={own.aroundPreview(side.plugin)}
                aria-label={own.aroundPreview(side.plugin)}
                onClick={() => setAroundPreview(aroundPreview === plugin ? null : plugin)}
              >
                <Eye open={aroundPreview !== plugin} />
              </button>
              <button
                type="button"
                className="small"
                disabled={objects.length === 0 || walksUnknown}
                title={`${own.aroundHideHere(objects.length, wandLevel)}. ${own.aroundHideHint}`}
                onClick={() => {
                  setAroundPreview(null);
                  // Each remembers the spot it went with (ADR 0102).
                  props.onDecidePassage(
                    [],
                    side.plugin,
                    objects,
                    aroundNotes(spot, objects, area?.objects ?? []),
                  );
                }}
              >
                {bar.hideNear(objects.length)}
              </button>
              {careful > 0 && (
                <span className="relief-object-warning" title={own.aroundCarefulHint}>
                  {own.aroundCareful(careful)}
                </span>
              )}
            </>
          )}
        </div>
        <div className="spot-side-notes">
          <NoticeRow>
            {sideNotes(side, side.parts)}
            <SpotMoves parts={side.parts} />
          </NoticeRow>
        </div>
        {!side.hideable && (
          <div className="needed-parts">
            {side.parts.map((part) => (
              <NeededPart
                key={`${part.object.plugin}:${part.object.localId}`}
                place={place}
                object={part.object}
                name={part.name}
              />
            ))}
          </div>
        )}
      </div>
    );
  };
  // The one line that escalates: this spot is part of a passage, the pair
  // meets at many spots, or a mod is a troublemaker as a whole. What the
  // list is grouped by says which comes first.
  const modOf = useMemo(() => pluginMods(props.report), [props.report]);
  const troubles = useMemo(() => troubleById(props.report), [props.report]);
  const troublemaker = item.sides
    .map((side) => {
      const mod = modOf(side.plugin);
      return mod === null ? undefined : troubles.get(mod.id);
    })
    .filter((found) => found !== undefined && gradeRank(found.grade) >= gradeRank("notable"))
    .sort((a, b) => gradeRank(b?.grade ?? "fine") - gradeRank(a?.grade ?? "fine"))[0];
  const passageLine =
    props.passageNote === null ? null : (
      <>
        <span className="spot-up-text">{pa.inPassage(props.passageNote.name)}</span>
        <button type="button" className="small" onClick={props.passageNote.onOpen}>
          {pa.openPassage}
        </button>
      </>
    );
  const pairLine =
    first !== undefined && second !== undefined && pairSpots > 1 ? (
      <>
        <span className="spot-up-text" data-warn={pairSpots >= MANY || undefined}>
          {pairSpots >= MANY
            ? t.workPairMany(first.plugin, second.plugin, pairSpots)
            : own.pairSpots(shortName(first.plugin), shortName(second.plugin), pairSpots)}
        </span>
        <button type="button" className="small" onClick={props.onOpenPair}>
          {own.openThePair}
        </button>
      </>
    ) : null;
  const modLine =
    troublemaker === undefined ? null : (
      <>
        <span className="spot-up-text" data-warn>
          {bar.troubleLine(troublemaker.mod.name, tr.grade[troublemaker.grade])}
        </span>
        <button
          type="button"
          className="small"
          aria-expanded={waysOpen}
          onClick={() => setWaysOpen(!waysOpen)}
        >
          {bar.troubleWays}
        </button>
      </>
    );
  const escalation =
    props.by === "passage"
      ? (pairLine ?? modLine ?? passageLine)
      : props.by === "mods"
        ? (modLine ?? passageLine ?? pairLine)
        : (passageLine ?? pairLine ?? modLine);
  // The one bar: keeping a mod's part hides the other's; two mods read as
  // "Keep A, Both, Keep B", more than two as what to hide.
  const [barFirst, barSecond] = item.sides;
  const doors = spot.doors ?? null;
  // A spot of doors decides which door stays: its choices are the bar's, so
  // the panel of doors below shows no second bar.
  const barChoices: DecisionChoice[] =
    doors !== null
      ? doorChoices({
          group: doors,
          merged: mergedInto(doors, (object) => hiddenKeys.has(matchKey(object))),
          keptAll: decided === null,
          onMerge: (plan) => props.onMergeDoors(doors, plan),
          onKeepAll: () => props.onMergeDoors(doors, null),
          onHover: setDoorHover,
          d: doorTexts[lang],
          bar,
        })
      : item.sides.length === 2 && barFirst !== undefined && barSecond !== undefined
        ? (() => {
            const keep = (kept: Side, gone: Side, key: string): DecisionChoice => ({
              id: `keep:${kept.plugin}`,
              label: bar.keep(shortName(kept.plugin)),
              hint: !gone.hideable
                ? t.workCannotHide
                : walksUnknown
                  ? unknownSay.walks
                  : withKey(bar.keepTip(shortName(kept.plugin), shortName(gone.plugin)), key),
              pressed: decided === gone.plugin && !props.keptAsGame,
              disabled: !gone.hideable || walksUnknown,
              mark: gone.suggested ? t.patchSuggested : undefined,
              onPick: () => props.onDecide(gone.plugin),
            });
            const both: DecisionChoice = {
              id: "both",
              label: bar.both,
              hint: withKey(bar.bothTip, keycap("spots.keepBoth")),
              pressed: decided === null,
              onPick: () => props.onDecide(null),
            };
            // The mods stand outside, each on its side; what keeps both or
            // neither stands between them.
            return [
              keep(barFirst, barSecond, keycap("spots.hideSecond")),
              both,
              {
                id: "game",
                label: bar.originalGame,
                hint: walksUnknown ? unknownSay.walks : bar.originalGameTip,
                icon: <GameIcon />,
                pressed: props.keptAsGame,
                disabled: !barFirst.hideable || !barSecond.hideable || walksUnknown,
                onPick: props.onGame,
              },
              keep(barSecond, barFirst, keycap("spots.hideFirst")),
            ];
          })()
        : [
            ...item.sides.map(
              (side, at): DecisionChoice => ({
                id: `hide:${side.plugin}`,
                label: `${t.workHideVerb} ${shortName(side.plugin)}`,
                hint: !side.hideable
                  ? t.workCannotHide
                  : walksUnknown
                    ? unknownSay.walks
                    : undefined,
                pressed: decided === side.plugin,
                disabled: !side.hideable || walksUnknown,
                keycap:
                  at === 0 ? keycap("spots.hideFirst") : at === 1 ? keycap("spots.hideSecond") : "",
                mark: side.suggested ? t.patchSuggested : undefined,
                onPick: () => props.onDecide(side.plugin),
              }),
            ),
            {
              id: "both",
              label: bar.both,
              hint: bar.bothTip,
              pressed: decided === null,
              keycap: keycap("spots.keepBoth"),
              onPick: () => props.onDecide(null),
            },
          ];
  // The paths as a tool of the views' ring (ADR 0095). How far "around"
  // reaches is no tool any more: the magic wand's level says what a mod's
  // part takes along here (ADR 0103).
  const passageView = props.passageView ?? null;
  const ringTools: ViewToolSpec[] = [pathsMode.spec];
  const spotMenu = [
    ...(spot.location.type === "exterior"
      ? [
          {
            label: own.showOnMap,
            icon: <Icon of={MapPin} />,
            onClick: () => showOnMap(spot),
          },
        ]
      : []),
    {
      label: n.showNotes,
      icon: props.notesInFull ? <Icon of={Check} /> : undefined,
      why: n.showNotesHint,
      onClick: () => props.onNotesInFull(!props.notesInFull),
    },
  ];
  const titleTip = [
    t.spotKinds[item.kind],
    item.region.label,
    item.region.aside,
    depth !== null && item.kind !== "duplicate" ? t.workDepth(depth / UNITS_PER_METRE) : null,
  ]
    .filter((part) => part !== null && part !== "")
    .join(" · ");
  // A passage is decided in its own bar: it is the pair's decision here, so no second one is offered below.
  const passageUp = modLine;

  return (
    <NotesInFull value={props.notesInFull}>
      <div className="work-decision work-spot">
        {passageView === null ? (
          <div className="spot-panel" data-kind={item.kind}>
            <div className="spot-strip">
              <PinIconButton keys={[item.key]} decided={decided !== undefined} />
              <OverflowMenu align="start" items={spotMenu} />
            </div>
            {item.sides[0] !== undefined && sideColumn(item.sides[0], 0)}
            <div className="spot-mid">
              <span className="spot-kind-line" title={t.spotKindHints[item.kind]}>
                {t.spotKinds[item.kind]}
              </span>
              <div className="spot-title">
                <strong className="spot-title-text" title={titleTip}>
                  {item.region.label}
                </strong>
                {props.notFine !== null && <NotFineSign mark={props.notFine} />}
                {props.checkedDay !== null && (
                  <span
                    className="work-checked"
                    title={g.checkedBadge(dayOf(props.checkedDay, lang))}
                  >
                    <Icon of={Check} />
                  </span>
                )}
              </div>
              <DecisionBar
                className="spot-decision"
                label={bar.bar}
                hint={spotKeysHint(bindings, k)}
                choices={barChoices}
                undecide={
                  props.ownChoice
                    ? { label: t.workReset, onClick: props.onUndecide, inside: true }
                    : null
                }
              />
              {(escalation !== null || apart.offered) && (
                <div className="spot-up">
                  <MoveApartChoice apart={apart} />
                  {escalation}
                </div>
              )}
              {item.sides.every((side) => !side.hideable) && (
                <Notice row>
                  <p>{t.workBothNeeded}</p>
                </Notice>
              )}
            </div>
            {item.sides.length > 1 && (
              <div className="spot-side-rest">
                {item.sides.slice(1).map((side, at) => sideColumn(side, at + 1))}
              </div>
            )}
            {spot.doors !== null && spot.doors !== undefined && (
              <div className="spot-doors">
                <DoorPanel
                  group={spot.doors}
                  hidden={(object) => hiddenKeys.has(matchKey(object))}
                  keptAll={decided === null}
                  onMerge={(plan) => spot.doors && props.onMergeDoors(spot.doors, plan)}
                  onKeepAll={() => spot.doors && props.onMergeDoors(spot.doors, null)}
                  place={walkPlace}
                  centre={walkCentre}
                  looking={doorLook}
                  onLookAt={setDoorLook}
                  pair={doorPair(item, props.onOpenMods)}
                  choicesInHead
                  hovered={doorHover}
                  onLocate={(door) => locate([door.object], door.position ?? spot.position)}
                  notesOf={(door) => {
                    // With one mod the notes of its column above are the doors' notes too.
                    if (item.sides.length < 2) {
                      return null;
                    }
                    const side = item.sides.find((candidate) =>
                      candidate.parts.some(
                        (part) => matchKey(part.object) === matchKey(door.object),
                      ),
                    );
                    return side === undefined
                      ? null
                      : sideNotes(
                          side,
                          side.parts.filter(
                            (part) => matchKey(part.object) === matchKey(door.object),
                          ),
                        );
                  }}
                />
              </div>
            )}
            {walksFailed && <LookupUnknown what="walks" lang={lang} onRetry={retryWalks} />}
            {letGoUnknown && (
              <LookupUnknown
                what="ties"
                lang={lang}
                onRetry={() => setLetGoAttempt((n) => n + 1)}
              />
            )}
            {(apart.offered && apart.open) || waysOpen || props.pairPanel ? (
              <div className="spot-popover">
                <MoveApartPanel apart={apart} />
                {waysOpen && troublemaker !== undefined && (
                  <TroubleWays
                    trouble={troublemaker}
                    report={props.report}
                    clusters={props.places}
                  />
                )}
                {props.pairPanel}
              </div>
            ) : null}
          </div>
        ) : (
          <div className="spot-panel-wrap">
            {passageView.head(passageUp)}
            {waysOpen && troublemaker !== undefined ? (
              <div className="spot-popover">
                <TroubleWays trouble={troublemaker} report={props.report} clusters={props.places} />
              </div>
            ) : null}
          </div>
        )}
      </div>
      <ExtraViewTools tools={ringTools} paths={{ paths: pathsMode.paths, show: pathsMode.show }}>
        <Stage
          {...props}
          onArea={(found) => {
            setArea(found);
            props.onArea?.(found);
          }}
          onLayer={onLayer}
          previewObjects={passageView?.previewObjects ?? previewObjects}
          hiddenObjects={passageView?.hiddenObjects ?? props.hiddenObjects}
          restores={passageView?.restores ?? null}
          tools={pathsMode.tool}
          frame={props.frame ?? null}
          focusKeys={passageView?.focus ?? apart.focus}
          previewMoves={apart.preview}
          plain={passageView?.plain ?? !marks}
          paint={passageView === null ? paintOver : undefined}
          paths={shownPaths}
          lookAt={doorLook}
          legend={
            <>
              {passageView === null && routesLegend}
              {pathsMode.legend}
            </>
          }
        />
      </ExtraViewTools>
    </NotesInFull>
  );
}

/** What hiding one side's parts would break for the characters (ADR 0059). */
function SideReach(props: {
  place: string | null;
  centre: [number, number] | null;
  objects: ObjectRef[];
  /** Looks at the place without the side's part, which draws the ways that change. */
  onShow?: () => void;
  shown?: boolean;
}) {
  return (
    <ReachNote
      onShow={props.onShow}
      shown={props.shown}
      reach={useReach(props.place, props.centre, props.objects)}
      follow={
        props.place === null
          ? null
          : { place: props.place, centre: props.centre, hidden: props.objects }
      }
    />
  );
}

/** The spot in 3D, up close, with what is hidden drawn as ghosts or left out. */
function Stage({
  report,
  reasonPage,
  item,
  ordered,
  hiddenObjects,
  preview,
  marks,
  onPick,
  onDecide,
  onDoor,
  onArea,
  previewObjects,
  tools,
  paint,
  paths = null,
  lookAt = null,
  legend,
  frame = null,
  focusKeys = null,
  plain,
  onLayer,
  restores = null,
  previewMoves = null,
}: Pick<
  SpotProps,
  | "report"
  | "reasonPage"
  | "item"
  | "ordered"
  | "hiddenObjects"
  | "preview"
  | "marks"
  | "onPick"
  | "onDecide"
  | "onDoor"
> & {
  onArea: (area: AreaObjects | null) => void;
  /** Where the camera stays, framing a place larger than the spot (ADR 0072). */
  frame?: StageFrame | null;
  /** What is lit up instead of the spot's parts, such as a passage's. */
  focusKeys?: Set<string> | null;
  /** Whether the place is shown as the game would. */
  plain: boolean;
  /** The versions taken back the view draws, while a version is previewed (ADR 0117). */
  restores?: ReturnType<typeof restoresOf> | null;
  /** Told about the view's layer of objects, to measure what it shows. */
  onLayer?: (layer: AreaLayer | null) => void;
  /** Moves drawn without being recorded: a variant of moving apart. */
  previewMoves?: ReturnType<typeof useMoveApart>["preview"];
  /** Objects left out to look at, without deciding. */
  previewObjects: ObjectRef[];
  /** The page's tools for the bar over the view. */
  tools: ReactNode;
  /** What more to draw over the 3D view, such as the ways characters take. */
  paint?: ComponentProps<typeof MapView3D>["paint"];
  /** The repair of paths to show in the view (ADR 0058), if any. */
  paths?: PathsOverlay | null;
  /** One part looked at alone: lit up, the spot's other parts as ghosts. */
  lookAt?: ObjectRef | null;
  /** Shown over the view, such as the legend of the paths mode (ADR 0071). */
  legend?: ReactNode;
}) {
  const { t } = useSession();
  const location = item.spot.location;
  const worldName = location.type === "exterior" ? location.world : undefined;
  // A city inside its walls is drawn on the map of the world whose land it
  // uses, with its objects.
  const world = report.map.worlds.find(
    (candidate) =>
      candidate.name === worldName ||
      (worldName !== undefined && (candidate.children ?? []).includes(worldName)),
  );
  const picture = useWorldPicture(world?.terrain ? world.name : undefined);
  const [hover, setHover] = useState<Picked | null>(null);
  const worldSpots = useMemo(
    () =>
      ordered
        .map((candidate) => candidate.spot)
        .filter(
          (spot) =>
            spot.location.type === "exterior" &&
            world !== undefined &&
            (spot.location.world === world.name ||
              (world.children ?? []).includes(spot.location.world)),
        ),
    [ordered, world],
  );
  const markers = useMemo(
    () => (world?.markers ?? []).filter((marker) => marker.origin !== "removed"),
    [world],
  );
  const viewCentre = frame?.centre ?? null;
  // Framed, the camera stays on the frame whichever of its spots is open.
  // What the markings mean here: the spot's parts, and what the patch hides.
  const markingsLegend = (
    <>
      <span className="work-legend-focus" /> {t.workThisSpot}
      <span className="work-legend-ghost" /> {t.workGhost}
    </>
  );
  const framedPick = useMemo<Picked | null>(
    () =>
      frame === null ? null : { type: "spot", spot: { ...frame.spot, position: frame.centre } },
    [frame],
  );
  const spotPick = useMemo<Picked>(() => ({ type: "spot", spot: item.spot }), [item.spot]);
  const picked = framedPick ?? spotPick;
  const parts = item.spot.parts ?? [];
  const looked = lookAt === null ? null : objectKey(lookAt.plugin, lookAt.localId);
  const viewFocus = focusKeys;
  const focus = useMemo(
    () =>
      viewFocus !== null
        ? viewFocus
        : looked === null
          ? new Set(parts.map((part) => objectKey(part.object.plugin, part.object.localId)))
          : new Set([looked]),
    [parts, looked, viewFocus],
  );
  const ghosts = useMemo(() => {
    const keys = new Set(hiddenObjects.map((object) => objectKey(object.plugin, object.localId)));
    for (const part of parts) {
      if (preview.has(part.plugin) && goesWithSide(part)) {
        keys.add(objectKey(part.object.plugin, part.object.localId));
      }
    }
    for (const object of previewObjects) {
      keys.add(objectKey(object.plugin, object.localId));
    }
    // Looking at one part alone, the others show as ghosts.
    if (looked !== null) {
      for (const part of parts) {
        const key = objectKey(part.object.plugin, part.object.localId);
        if (key !== looked) {
          keys.add(key);
        }
      }
    }
    return keys;
  }, [hiddenObjects, parts, preview, previewObjects, looked]);

  // An object of another collision picked in the view opens that collision.
  const { spots: spotsByFinding } = useSession();
  const { decisions } = useDecisions();
  const openSpotOf = (object: AreaObject | null) => {
    if (object === null) {
      return;
    }
    const key = objectKey(object.id.plugin, object.id.localId);
    if (parts.some((part) => objectKey(part.object.plugin, part.object.localId) === key)) {
      return;
    }
    const spot = spotOf(spotsByFinding, object);
    if (spot !== null) {
      onPick(spot);
    }
  };

  // What can be done with an object picked in the view.
  // The cards name passages by their places and go to conflicts in the list.
  const withPage = (object: AreaObject, tools: PartTools) => (
    <ObjectReasonProvider page={reasonPage}>{extra(object, tools)}</ObjectReasonProvider>
  );
  const extra = (object: AreaObject, tools: PartTools) => {
    const key = objectKey(object.id.plugin, object.id.localId);
    const part = parts.find(
      (candidate) => objectKey(candidate.object.plugin, candidate.object.localId) === key,
    );
    if (part !== undefined) {
      // A door of stacked doors goes through the door decision (ADR 0067).
      const door = item.spot.doors !== null && item.spot.doors !== undefined;
      // Hidden on its own, by the spot's choice, by merged doors or by the
      // decision of its passage (ADR 0072), and shown again the same way as
      // anywhere (ADR 0081).
      const hidden = decisions.isHidden(part.object);
      const place = location.type === "interior" ? location.cell : location.world;
      const interior = location.type === "interior";
      // Moving is offered for what is shown, beside hiding it, in the same row.
      const against = parts
        .filter((other) => other.plugin !== part.plugin)
        .map((other) => other.object);
      return (
        <>
          {/* Why the patch hides, moves or keeps it, and showing it again (ADR 0102). */}
          <ObjectReason
            object={part.object}
            where={whereaboutsOf(object, place, interior)}
            around={tools.layer?.area?.objects}
            extra={
              hidden ? undefined : (
                <>
                  {goesWithSide(part) ? (
                    <button
                      type="button"
                      className="small primary"
                      onClick={() => (door ? onDoor(part.object, true) : onDecide(part.plugin))}
                    >
                      {t.workHideObject}
                    </button>
                  ) : (
                    <span className="aside">
                      {isChangedGameObject(part) ? t.workGameObjectStays : t.workCannotHide}
                    </span>
                  )}
                  <MoveButtons object={object} tools={tools} against={against} />
                </>
              )
            }
          />
          {!hidden && <MovedNote object={object} />}
          <ActionPlaceInfo
            object={object}
            place={place}
            interior={interior}
            around={tools.layer?.area?.objects}
          />
          <PartsTogether tools={tools} place={place} interior={interior} />
        </>
      );
    }
    return (
      <FreeObjectActions
        object={object}
        tools={tools}
        place={location.type === "interior" ? location.cell : location.world}
        interior={location.type === "interior"}
      />
    );
  };

  if (location.type === "interior") {
    return (
      <InteriorView
        key={location.cell}
        cell={location.cell}
        centre={viewCentre ?? item.spot.position ?? null}
        focus={focus}
        hidden={ghosts}
        restores={restores}
        plain={plain}
        markingsLegend={markingsLegend}
        objectExtra={withPage}
        onObject={openSpotOf}
        onArea={onArea}
        onLayer={onLayer}
        tools={tools}
        paths={paths}
        paint={paint}
      >
        {legend}
      </InteriorView>
    );
  }
  if (world === undefined || !world.terrain) {
    return (
      <div className="map-frame map-missing work-inside">
        <p className="empty">{t.workNoLand}</p>
        <div className="console">
          <code className="command" title={t.consoleHint}>
            {item.spot.console}
          </code>
          <CopyButton text={item.spot.console} />
        </div>
      </div>
    );
  }
  return (
    <MapView3D
      key={world.name}
      world={world}
      terrain={world.terrain}
      picture={picture}
      owner={-1}
      showCells={false}
      markers={marks ? markers : []}
      spots={marks ? worldSpots : []}
      picked={picked}
      hover={hover}
      onPick={(next) => {
        if (next?.type === "spot") {
          onPick(next.spot);
        }
      }}
      onHover={setHover}
      focus={focus}
      hidden={ghosts}
      restores={restores}
      objectExtra={withPage}
      onObject={openSpotOf}
      spotDistance={frame?.distance ?? CLOSE}
      plain={plain}
      markingsLegend={markingsLegend}
      onArea={onArea}
      onLayer={onLayer}
      tools={tools}
      paint={paint}
      paths={paths}
      previewMoves={previewMoves}
    >
      {legend}
    </MapView3D>
  );
}

/**
 * What is decided for a pair of mods: on every spot the same mod hidden,
 * and whether the duel of the two (ADR 0029) says the same.
 */
function PairVerdict({
  findings,
  spots,
  decision,
  duels,
}: {
  findings: Pair[];
  spots: Item[];
  decision: (item: Item) => string | null | undefined;
  duels: RenderedDuel[];
}) {
  const { t, decisions } = useSession();
  const losers = new Set(spots.map((item) => decision(item)));
  const duel = duels.find((rendered) =>
    findings.some((pair) => rendered.duel.findings.includes(pair.id)),
  );
  const duelWinner = duel === undefined ? undefined : decisions[duel.duel.id];
  const [loser] = [...losers];
  if (losers.size !== 1 || loser === undefined || loser === null) {
    return duel !== undefined && duelWinner !== undefined ? (
      <span className="work-verdict">
        {t.workDuelWinner(duel.duel.sides[duelWinner === 0 ? 0 : 1].name)}
      </span>
    ) : null;
  }
  const winner = sidesOfMods(findings).find(
    (side) => side.plugin.toLowerCase() !== loser.toLowerCase(),
  );
  return (
    <span className="work-verdict" data-done="true">
      {t.workWinsEverywhere(winner?.plugin ?? "")}
    </span>
  );
}

/**
 * A pair of mods whose objects collide, to decide as a whole: one mod's
 * objects hidden on every spot of the two, or both kept everywhere.
 */
function PairPanel({
  findings,
  spots,
  decision,
  duels,
  onDecideMods,
  onClose,
}: {
  findings: Pair[];
  spots: Item[];
  decision: (item: Item) => string | null | undefined;
  /** The duels of the report, to tell where one was decided. */
  duels: RenderedDuel[];
  onDecideMods: (pairs: Pair[], plugin: string | null) => void;
  onClose: () => void;
}) {
  const { t, lang, openCompare } = useSession();
  const own = collisionsTexts[lang];
  const sides = sidesOfMods(findings);
  const decided = spots.filter((item) => decision(item) !== undefined).length;
  // The duel of the two about files is decided among the assets.
  const duel = duels.find((rendered) =>
    findings.some((pair) => rendered.duel.findings.includes(pair.id)),
  );
  const files = duel?.duel.topics.some(
    (topic) => topic.topic !== "objects" && topic.topic !== "contained",
  );
  // Opened below the panel, it comes into sight.
  const panel = useRef<HTMLElement>(null);
  useEffect(() => {
    panel.current?.scrollIntoView({ block: "nearest" });
  }, []);
  return (
    <section className="work-pair-row" aria-label={own.openThePair} ref={panel}>
      <div className="work-pair-head">
        <strong>{sides.map((side) => side.plugin).join(" × ")}</strong>
        <PairVerdict findings={findings} spots={spots} decision={decision} duels={duels} />
        <span className="aside">{t.workProgress(decided, spots.length)}</span>
        <span className="spacer" />
        <IconButton icon={X} label={t.viewerClose} onClick={onClose} />
      </div>
      <div className="work-pair-actions">
        {sides.map((side) => (
          <button
            type="button"
            className="small"
            key={side.plugin}
            disabled={side.objects === 0}
            onClick={() => onDecideMods(findings, side.plugin)}
          >
            {t.workEverywhere(side.plugin)}
          </button>
        ))}
        <button type="button" className="small" onClick={() => onDecideMods(findings, null)}>
          {t.workKeepEverywhere}
        </button>
        {duel !== undefined && files === true && (
          <button type="button" className="small quiet" onClick={() => openCompare(duel.duel.id)}>
            {own.compareFiles}
          </button>
        )}
      </div>
    </section>
  );
}

/**
 * The two mods whose doors stack, to open all their collisions: the pair
 * of the spot's finding, keyed as the worklist keys pairs (by the plugins
 * that placed the doors, not those whose versions win); null where the
 * doors are one mod's.
 */
function doorPair(
  item: Item,
  open: (key: string) => void,
): { first: string; second: string; onOpen: () => void } | null {
  const pair = modPairOf(item.pairs[0]?.sides.map((side) => side.plugin) ?? []);
  return pair === null ? null : { ...pair, onOpen: () => open(item.mods.key) };
}
