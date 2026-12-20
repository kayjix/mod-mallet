// The collisions as a worklist (ADR 0040): every spot where objects of two
// mods collide, grouped by the place it is near or by the pair of mods,
// worst first. A spot picked in the list is flown to in 3D, with its two
// objects lit up; the user looks at it with one side or the other left
// out, decides which of them the patch hides (spot by spot, for a passage
// of spots close together, or for a pair of mods at once) and goes on.

import { Sparkles } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useDecisions, useSession } from "./Actions";
import { ActionFailure } from "./action-failure";
import type { AreaLayer } from "./area-layer";
import { isCollision } from "./arrange";
import {
  useCheckedInGame,
  useCheckedPlaces,
  useNotFineInGame,
  useNotFinePlaces,
} from "./checked-marks";
import { useCollisionStepTexts } from "./collision-step-texts";
import { collisionsBarTexts } from "./collisions-bar-texts";
import { useItems } from "./collisions-items";
import { type Orphan, WorkList } from "./collisions-list";
import {
  CLOSE,
  type Group,
  type Grouping,
  grouped,
  groupOf,
  type Item,
  RANK,
  regionOf,
  remember,
  remembered,
  SORTINGS,
  type Sorting,
  type StageFrame,
} from "./collisions-model";
import { PairPanel } from "./collisions-pair";
import { Spot } from "./collisions-spot";
import { collisionsTexts } from "./collisions-texts";
import { type HiddenWithNotes, mergeDoors as mergeDoorChoices } from "./decisions";
import { latestCheck } from "./game-check";
import { latestMark, type NotFineMark } from "./game-check-tests";
import type { AreaObjects } from "./generated/area-objects";
import type { ObjectAnchors } from "./generated/object-anchors";
import type {
  DoorGroup,
  DoorMerge,
  MapPassage,
  MapSpot,
  ObjectRef,
  RenderedReport,
} from "./generated/rendered-report";
import { reportSpots } from "./health";
import { pageKeyOf } from "./key-bindings";
import { currentBindings } from "./key-settings";
import { LookupUnknown } from "./lookup-unknown";
import { CELL, KINDS_WORST_FIRST, type WorkKind, worldOrCell } from "./map-places";
import type { ConflictTarget } from "./object-reason";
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
import { passagePlace } from "./passages";
import {
  chooseFinding,
  chooseObject,
  chooseSpot,
  decisionAt,
  forgetObjects,
  goesWithSide,
  matchKey,
  type Pair,
  type PatchChoices,
  pinsOf,
  spotKey,
  undecideSpot,
} from "./patch";
import { PinIcon, usePinTexts } from "./pins";
import { hiddenWithoutConflict } from "./provenance";
import {
  passageRestores,
  restoresOf,
  takesBack,
  withoutPassageRestores,
  withRestores,
} from "./restores";
import { type Cluster, collisionClusters } from "./review-clusters";
import {
  laterDay,
  laterMark,
  reportChecked,
  reportMark,
  spotPlaceKey,
} from "./review-report-marks";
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
import { Select } from "./ui/controls";
import { Disclosure } from "./ui/disclosure";
import { FilterMenu } from "./ui/filter-menu";
import { Icon } from "./ui/icon";
import { EmptyState, SearchSort, Toolbar } from "./ui/kit";
import { Notice } from "./ui/notice";
import { useGuarded } from "./use-guarded";
import { useMarkings } from "./view-tools";
import { useWalkedState, type WalkQuery, walkedOn } from "./walkways";
import { WideAdvice, wideFindings } from "./wide-advice";
import { ListFooter, ListProgress } from "./work-list-bits";
import { isListed, type Listing } from "./work-rows";
import "./work-panel.css";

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
            .filter((kind): kind is WorkKind => KINDS_WORST_FIRST.includes(kind as WorkKind)),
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
  const notShown = KINDS_WORST_FIRST.filter((kind) => !kinds.has(kind))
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
  // Hiding waits while where characters walk at the spot is not known: the
  // spot panel (collisions-spot.tsx) sets this flag through onHideBlocked
  // and clears it when it goes. Only the walks gate the keys; the ties gate
  // the wand's hide-near button alone.
  const hideBlocked = useRef(false);
  const setHideBlocked = useCallback((blocked: boolean) => {
    hideBlocked.current = blocked;
  }, []);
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
      if (current !== null && found?.hideable === true && !hideBlocked.current) {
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
    const place = worldOrCell(location);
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
      openedPassage === null || version === "now" || tiesNow === null || passageWalked === null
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
    KINDS_WORST_FIRST.filter((kind) => !kinds.has(kind)).length +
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
                  KINDS_WORST_FIRST.map((kind) => ({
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
              onHideBlocked={setHideBlocked}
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
