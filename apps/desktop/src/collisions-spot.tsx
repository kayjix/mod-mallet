// The panel of one spot of the collisions: what it is, what to do about it,
// and the place in 3D (ADR 0040).

import { Check, MapPin, Minus, Plus, WandSparkles } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useDecisions, useSession } from "./Actions";
import { actionTexts } from "./action-texts";
import { readAnchorsAnswer } from "./anchor-lookup";
import { MoveApartChoice, MoveApartPanel, useMoveApart } from "./apart-panel";
import { type AreaLayer, objectKey } from "./area-layer";
import { collisionsBarTexts } from "./collisions-bar-texts";
import {
  type Grouping,
  type Item,
  MANY,
  type Side,
  type StageFrame,
  sidesOfMods,
  spotsOf,
  UNITS_PER_METRE,
} from "./collisions-model";
import { doorPair } from "./collisions-pair";
import { Stage } from "./collisions-stage";
import { collisionsTexts } from "./collisions-texts";
import { DecisionBar, type DecisionChoice } from "./decision-bar";
import type { HiddenWithNotes } from "./decisions";
import { doorTexts } from "./door-texts";
import { DoorPanel, doorChoices, mergedInto } from "./doors";
import type { NotFineMark } from "./game-check-tests";
import { dayOf, gameCheckTexts } from "./game-check-texts";
import { GameIcon } from "./game-icon";
import type { AreaObjects } from "./generated/area-objects";
import type {
  DoorGroup,
  DoorMerge,
  MapSpot,
  ObjectRef,
  RenderedReport,
} from "./generated/rendered-report";
import { hideHeldBack } from "./hide-gate";
import type { KeyAction } from "./key-bindings";
import { firstKey, spotKeysHint, useKeyBindings } from "./key-settings";
import { useKeyTexts } from "./key-texts";
import { LocateButton, locate } from "./locate";
import { LookupUnknown } from "./lookup-unknown";
import { spotPosition, worldOrCell } from "./map-places";
import { SpotMoves } from "./move-controls";
import { NotFineSign } from "./not-fine-mark";
import { NeededPart } from "./object-actions";
import type { ObjectReasonPage } from "./object-reason";
import { usePassageTexts } from "./passage-texts";
import { matchKey, type Pair, type PatchChoices } from "./patch";
import type { PathsOverlay } from "./paths-layer";
import { usePathsMode, withPaths } from "./paths-mode";
import { PinIconButton } from "./pins";
import { pluginName } from "./plugin-names";
import { PreferenceMark } from "./preferences-ui";
import { aroundNotes } from "./provenance";
import { ReachNote, usePaintReach, useReach } from "./reach";
import { RepairPaths } from "./repair-paths";
import type { restoresOf } from "./restores";
import type { Cluster } from "./review-clusters";
import { spotNotesTexts } from "./spot-notes-texts";
import { gradeRank, pluginMods, troubleById } from "./trouble";
import { TroubleWays } from "./trouble-panel";
import { useTroubleTexts } from "./trouble-texts";
import { IconButton } from "./ui/controls";
import { Icon } from "./ui/icon";
import { NotesInFull, Notice, NoticeRow } from "./ui/notice";
import { OverflowMenu } from "./ui/overflow-menu";
import { ExtraViewTools, type ViewToolSpec } from "./view-tool-control";
import { Eye } from "./view-tools";
import { PathIcon, useWalkedState, useWalkTexts, type WalkQuery } from "./walkways";
import { useLayerArrivals, useWandLevel, useWandTexts, wandLevelSay } from "./wand";
import { WAND_TOP } from "./wand-chain";
import { glowGroups, glowSide, paintGlowBox } from "./wand-glow";
import { objectsWithWand } from "./wand-objects";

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

export interface SpotProps {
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
  /**
   * Told whether hiding is held back because where characters walk is not
   * known, so that the keys of the page hold back too.
   */
  onHideBlocked?: (blocked: boolean) => void;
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
export function Spot(props: SpotProps & SpotFrameProps) {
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
  // The column whose knob was turned last: only its objects glow. The level is
  // one for both columns, but a person who takes one mod's objects looks at that
  // mod only, so what the other column would take must not light up.
  const [wandSide, setWandSide] = useState<string | null>(null);
  const arrived = useLayerArrivals(layer, area !== null && wandLevel > 0);
  const [aroundPreview, setAroundPreview] = useState<string | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the wand measures again as models arrive.
  const nearby = useMemo(
    () => objectsWithWand(item.sides, area, layer, wandLevel),
    [item.sides, area, layer, wandLevel, arrived],
  );
  // Of the tied objects taken, those the game can do without (ADR 0046).
  const { api } = useSession();
  const place = worldOrCell(spot.location);
  // Asked again only when other objects are tied, not each time the wand measures.
  const tiedAll = [...nearby.values()].flatMap((found) => found?.tied ?? []);
  const tiedKey = tiedAll.map(matchKey).join(",");
  // biome-ignore lint/correctness/useExhaustiveDependencies: the key stands for the list.
  const tiedList = useMemo(() => tiedAll, [tiedKey]);
  const [letGo, setLetGo] = useState<Set<string>>(new Set());
  // Whether the game could not be asked: the tied objects then stay out of what the wand takes.
  const [letGoUnknown, setLetGoUnknown] = useState(false);
  // The plugins that could not be read, when that is why.
  const [letGoPlugins, setLetGoPlugins] = useState<string[]>([]);
  const [letGoAttempt, setLetGoAttempt] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: "Try again" asks once more.
  useEffect(() => {
    setLetGo(new Set());
    setLetGoUnknown(false);
    setLetGoPlugins([]);
    if (tiedList.length === 0) {
      return;
    }
    let outdated = false;
    api
      .objectAnchorsAnswer(place, tiedList)
      .then((answer) => {
        if (outdated) {
          return;
        }
        const { anchors: answers, plugins } = readAnchorsAnswer(answer);
        if (answers === null) {
          setLetGoUnknown(true);
          setLetGoPlugins(plugins);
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
  // The column that glows: the one turned last, else one that takes something.
  const glowing = glowSide(
    wandSide,
    item.sides,
    (plugin) => around.get(plugin)?.objects.length ?? 0,
  );
  const previewObjects = aroundPreview === null ? [] : (around.get(aroundPreview)?.objects ?? []);
  // A turn of the wand's knob makes what it takes glow for a moment.
  const wandBefore = useRef(wandLevel);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only a turn of the knob lights them.
  useEffect(() => {
    if (wandBefore.current === wandLevel) {
      return;
    }
    wandBefore.current = wandLevel;
    const lit = glowing === null ? [] : (around.get(glowing)?.objects ?? []);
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
    const groups = glowGroups(item.sides, (plugin) => around.get(plugin)?.objects ?? [], glowing);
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
  }, [layer, area, wandLevel, glowing, item.sides, around]);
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
  const unknown = { walks: walked === null, ties: letGoUnknown };
  const walksUnknown = hideHeldBack("side", unknown) !== null;
  const aroundHeld = hideHeldBack("around", unknown);
  const unknownSay = actionTexts[lang].unknown;
  const { onHideBlocked } = props;
  useEffect(() => {
    onHideBlocked?.(walksUnknown);
    return () => onHideBlocked?.(false);
  }, [walksUnknown, onHideBlocked]);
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
          const name = pluginName(leftWalked.plugin);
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
    const warning = w.spotWarning(names, pluginName(side.plugin), pieces);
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
          <strong title={side.plugin}>{pluginName(side.plugin)}</strong>
          <PreferenceMark spots={[spot]} plugin={side.plugin} />
          {passage.length > 1 && (
            <OverflowMenu
              align={at === 0 ? "start" : "end"}
              items={[
                {
                  label: own.passageHide(passage.length),
                  disabled: !side.hideable || walksUnknown,
                  why: walksUnknown ? unknownSay.walks : undefined,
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
            onClick={() => {
              setWandSide(plugin);
              setWandLevel(wandLevel - 1);
            }}
          />
          <span
            className="spot-wand-level"
            title={bar.wandTakes(objects.length, pluginName(side.plugin))}
          >
            <Icon of={WandSparkles} size={14} />
            {wandLevel}
            {taken !== null && wandLevel > 0 && (
              <span className={`spot-wand-count${plugin === glowing ? "" : " quiet"}`}>
                {objects.length}
              </span>
            )}
          </span>
          <IconButton
            icon={Plus}
            label={bar.wandMore}
            disabled={wandLevel >= WAND_TOP}
            onClick={() => {
              setWandSide(plugin);
              setWandLevel(wandLevel + 1);
            }}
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
                disabled={objects.length === 0 || aroundHeld !== null}
                title={
                  aroundHeld !== null
                    ? unknownSay[aroundHeld]
                    : `${own.aroundHideHere(objects.length, wandLevel)}. ${own.aroundHideHint}`
                }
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
            : own.pairSpots(pluginName(first.plugin), pluginName(second.plugin), pairSpots)}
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
              label: bar.keep(pluginName(kept.plugin)),
              hint: !gone.hideable
                ? t.workCannotHide
                : walksUnknown
                  ? unknownSay.walks
                  : withKey(bar.keepTip(pluginName(kept.plugin), pluginName(gone.plugin)), key),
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
                label: `${t.workHideVerb} ${pluginName(side.plugin)}`,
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
                plugins={letGoPlugins}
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
