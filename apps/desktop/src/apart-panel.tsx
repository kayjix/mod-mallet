// Moving one side of a collision apart (map collisions, a third way beside
// hiding and keeping): the choice in the spot's middle column and the
// panel under the columns. The engine proposes variants (`apart.ts`,
// `separation_proposals`); one is shown in the 3D view without recording
// it; accepting records the same moves the move mode records, so that
// the paths go along (ADR 0096) and everything that reads moves reads
// these.

import { Move as MoveIcon } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useDecisions, useSession } from "./Actions";
import { actionPlaceOf, useSpotsReach } from "./action-places";
import {
  type ApartSide,
  canMoveApart,
  distinctPoints,
  generationGuard,
  metres,
  movedGroupPoints,
  movedKeys,
  movedSpots,
  previewMoves,
  reachSummary,
  sidesForEngine,
  variantChanges,
} from "./apart.ts";
import { type ApartTexts, useApartTexts } from "./apart-texts";
import { reachLost } from "./carried-paths";
import type { SeparationProposals } from "./generated/separation-proposals";
import { type Move, withMoves } from "./moves";
import { useMovesTexts } from "./moves-texts";
import { matchKey, pairsOf } from "./patch";
import { mergedRelay, pathBuildKey, withPathBuild } from "./path-builds";
import { type RelayArea, relayBuild, worldOf } from "./paths-relay";
import { RelayPaths } from "./relay-paths";
import { Icon } from "./ui/icon";
import { ToggleChip } from "./ui/kit";
import { Notice } from "./ui/notice";

import "./apart.css";

/** The width of a cell in game units. */
const CELL = 4096;

/** What the spot knows that the third choice needs. */
export interface MoveApartArgs {
  /** The collision's kind: only collisions inside each other or crossing deeply can be moved apart. */
  kind: string;
  /** The worldspace whose land the collision stands on; null inside. */
  place: string | null;
  /** Where the collision is, east and north; null inside. */
  centre: [number, number] | null;
  sides: ApartSide[];
  /** Changes with the collision: a new one starts closed. */
  resetKey: string;
}

/** The state of the third choice, kept by the spot and shown by its two parts. */
export interface MoveApart {
  /** Whether the choice is offered for this collision. */
  offered: boolean;
  open: boolean;
  toggle: () => void;
  /** What the engine proposed; loading until it answers, failed where it could not be asked. */
  proposals: SeparationProposals | "loading" | "failed";
  chosen: number;
  choose: (at: number) => void;
  /** Whether the view shows where the objects stand now instead of the chosen variant. */
  before: boolean;
  setBefore: (on: boolean) => void;
  /** How many objects were moved by accepting; null before. */
  accepted: number | null;
  accept: () => void;
  putBack: () => void;
  /** The region of the move, for laying its paths anew; null before it. */
  layArea: RelayArea | null;
  /** Whether the paths were laid anew by themselves, rated good. */
  pathsLaid: boolean;
  /**
   * Whether characters reach the places that went along on the paths laid
   * anew: how many there are, how many are out of reach, and whether those
   * paths were taken (else they are offered); null before it is known.
   */
  reachAfter: { total: number; lost: number; laid: boolean } | null;
  /** The moves the view draws while a variant is shown; null where none. */
  preview: Map<string, Move> | null;
  /** The objects of the variant shown, to light up in the view; null where none. */
  focus: Set<string> | null;
  sides: ApartSide[];
  /** The worldspace and the middle of the collision, for asking about the places that go along. */
  place: string | null;
  centre: [number, number] | null;
}

/** The state of "Move apart" for one collision. */
export function useMoveApart(args: MoveApartArgs): MoveApart {
  const { api, report, ignored } = useSession();
  const { decisions, setChoices } = useDecisions();
  // The choices as they are now, for what finishes after the user went on.
  const choicesNow = useRef(decisions.choices);
  choicesNow.current = decisions.choices;
  const { kind, place, centre, sides, resetKey } = args;
  const offered = canMoveApart(kind, place !== null && centre !== null);
  const [open, setOpen] = useState(false);
  const [proposals, setProposals] = useState<SeparationProposals | "loading" | "failed">("loading");
  const [chosen, setChosen] = useState(0);
  const [before, setBefore] = useState(false);
  const [accepted, setAccepted] = useState<number | null>(null);
  const [moved, setMoved] = useState<ReturnType<typeof variantChanges>>([]);
  // What accepting decided besides the moves (the spots of the moved
  // objects, kept as both), to take back with them.
  const [decided, setDecided] = useState<Record<string, string | null>>({});
  const [layArea, setLayArea] = useState<RelayArea | null>(null);
  const [laid, setLaid] = useState<string | null>(null);
  const [reachAfter, setReachAfter] = useState<MoveApart["reachAfter"]>(null);
  // Stale once the moves were put back or another collision is shown.
  const laying = useRef(generationGuard());
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new collision starts closed.
  useEffect(() => {
    setOpen(false);
    setProposals("loading");
    setChosen(0);
    setBefore(false);
    setAccepted(null);
    setMoved([]);
    setDecided({});
    setLayArea(null);
    setLaid(null);
    setReachAfter(null);
    laying.current.next();
  }, [resetKey]);
  const engineSides = useMemo(() => sidesForEngine(sides), [sides]);
  const sidesKey = engineSides.map((side) => side.map(matchKey).join(",")).join("|");
  // Asked when opened, and again where the objects the wand takes change.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the key stands for the sides.
  useEffect(() => {
    if (!open || !offered || place === null || centre === null) {
      return;
    }
    let outdated = false;
    setProposals("loading");
    setChosen(0);
    api
      .separationProposals(place, centre[0], centre[1], engineSides, true)
      .then((found) => {
        if (!outdated) {
          setProposals(found ?? "failed");
        }
      })
      .catch(() => {
        if (!outdated) {
          setProposals("failed");
        }
      });
    return () => {
      outdated = true;
    };
  }, [api, open, offered, place, centre?.[0], centre?.[1], sidesKey]);

  const variant =
    proposals !== "loading" && proposals !== "failed" ? (proposals.variants[chosen] ?? null) : null;
  const showing = open && accepted === null && variant !== null;
  const preview = useMemo(
    () => (showing && !before && variant !== null ? previewMoves(variant) : null),
    [showing, before, variant],
  );
  const focus = useMemo(
    () => (showing && variant !== null ? movedKeys(variant) : null),
    [showing, variant],
  );
  return {
    offered,
    open,
    toggle: () => setOpen((now) => !now),
    proposals,
    chosen,
    choose: setChosen,
    before,
    setBefore,
    accepted,
    accept: () => {
      if (variant === null) {
        return;
      }
      const changes = variantChanges(variant);
      const after = decisions.move(changes);
      const movesOnly = withMoves(decisions.choices, changes);
      setDecided(
        Object.fromEntries(
          Object.keys(after)
            .filter((key) => movesOnly[key] !== after[key])
            .map((key) => [key, after[key] ?? null]),
        ),
      );
      setChoices(after);
      setMoved(changes);
      setAccepted(changes.length);
      setBefore(false);
      // The paths of the place are laid anew around the move: by themselves
      // where the result is rated good, else offered under the buttons.
      if (place !== null && centre !== null) {
        const location = {
          type: "exterior" as const,
          world: place,
          x: Math.floor(centre[0] / CELL),
          y: Math.floor(centre[1] / CELL),
        };
        const here: [number, number] = [centre[0], centre[1]];
        const base: RelayArea = {
          location,
          objects: changes.map(({ object }) => object),
          points: [here],
        };
        setLayArea(base);
        setLaid(null);
        setReachAfter(null);
        const asked = movedSpots(variant, (object) => actionPlaceOf(object) !== null);
        const ticket = laying.current.next();
        const world = report == null ? undefined : worldOf(pairsOf(report, ignored), after);
        // The paths conflicts of the cell along the moved group, where it
        // stood and where it stands, are taken into the region by the engine,
        // so that the two mods' paths are joined (package 16).
        Promise.all(
          movedGroupPoints(variant, here).map((around) =>
            api
              .relayConflictPoints(
                location,
                report?.pathConflicts ?? [],
                report?.pathStacks ?? [],
                around,
              )
              .catch((): [number, number][] => []),
          ),
        )
          .then((lists) => {
            const near = distinctPoints(lists);
            if (!laying.current.current(ticket)) {
              return undefined;
            }
            const area: RelayArea = { ...base, points: [here, ...near] };
            setLayArea(area);
            return api.pathBuild(relayBuild(area, world)).then(async (found) => {
              if (!laying.current.current(ticket) || found === null || found.refusal != null) {
                return;
              }
              // Rated good with nothing lost: taken by itself, else offered.
              const takenNow = found.quality?.tier === "good" && found.lost.length === 0;
              if (takenNow) {
                const kept = mergedRelay(choicesNow.current, relayBuild(area));
                setChoices(withPathBuild(choicesNow.current, kept, true));
                setLaid(pathBuildKey(kept));
              }
              // Whether characters reach the places that went along, on those paths.
              if (asked.length > 0 && place !== null) {
                const reach = await api
                  .spotsReachRelaid(place, relayBuild(area, world), asked)
                  .catch(() => null);
                if (laying.current.current(ticket) && reach !== null) {
                  setReachAfter({ ...reachSummary(reach.spots), laid: takenNow });
                }
              }
            });
          })
          .catch(() => undefined);
      }
    },
    putBack: () => {
      laying.current.next();
      let next = decisions.move(moved.map(({ object }) => ({ object, move: null })));
      for (const [key, value] of Object.entries(decided)) {
        if (next[key] === value) {
          delete next[key];
        }
      }
      if (laid !== null && layArea !== null) {
        next = withPathBuild(next, relayBuild(layArea), false);
      }
      setChoices(next);
      setMoved([]);
      setDecided({});
      setAccepted(null);
      setLayArea(null);
      setLaid(null);
      setReachAfter(null);
    },
    layArea,
    pathsLaid: laid !== null,
    reachAfter,
    preview,
    focus,
    sides,
    place,
    centre,
  };
}

/** The third choice, beside keeping both and hiding: a button in the spot's middle column. */
export function MoveApartChoice({ apart }: { apart: MoveApart }) {
  const a = useApartTexts();
  if (!apart.offered) {
    return null;
  }
  return (
    <button
      type="button"
      className="small spot-apart"
      aria-pressed={apart.open}
      title={`${a.title}. ${a.hint}`}
      onClick={apart.toggle}
    >
      <Icon of={MoveIcon} />
      <span>{a.verb}</span>
    </button>
  );
}

/** A plugin's name for people: without its ending. */
const modName = (plugin: string) => plugin.replace(/\.(esp|esm|esl)$/i, "");

/** What the panel says about the variants the engine found, and how to take one. */
export function MoveApartPanel({ apart }: { apart: MoveApart }) {
  const a = useApartTexts();
  const m = useMovesTexts();
  if (!apart.offered || !apart.open) {
    return null;
  }
  const { proposals } = apart;
  const body = (() => {
    if (proposals === "loading") {
      return (
        <p className="aside" role="status">
          {a.looking}
        </p>
      );
    }
    if (proposals === "failed") {
      return (
        <Notice row tone="info">
          <p>{a.none["not-read"]}</p>
        </Notice>
      );
    }
    if (proposals.variants.length === 0) {
      return (
        <Notice row tone="info">
          <p>{a.none[proposals.none ?? "no-free-place"]}</p>
          {proposals.tried.total > 0 && (
            <p className="aside">
              {a.tried(
                proposals.tried.total,
                proposals.tried.ground,
                proposals.tried.objects,
                proposals.tried.ways,
              )}
            </p>
          )}
        </Notice>
      );
    }
    return <Variants apart={apart} proposals={proposals} a={a} metresOf={metres} m={m} />;
  })();
  return (
    <section className="work-apart" aria-label={a.title}>
      <div className="work-apart-head">
        <strong>{a.title}</strong>
        <span className="spacer" />
        <button type="button" className="small quiet" onClick={apart.toggle}>
          {a.close}
        </button>
      </div>
      {body}
    </section>
  );
}

function Variants({
  apart,
  proposals,
  a,
  metresOf,
  m,
}: {
  apart: MoveApart;
  proposals: SeparationProposals;
  a: ApartTexts;
  metresOf: (units: number) => number;
  m: ReturnType<typeof useMovesTexts>;
}) {
  const variant = proposals.variants[apart.chosen] ?? proposals.variants[0];
  // Whether characters reach the places that go along, at their new spots.
  const spots = useMemo(
    () =>
      variant === undefined ? [] : movedSpots(variant, (object) => actionPlaceOf(object) !== null),
    [variant],
  );
  const reach = useSpotsReach(apart.place, apart.centre, spots, []);
  const reached = reach === undefined || reach === null ? null : reachSummary(reach);
  const movingAt = proposals.moving ?? 0;
  const group = proposals.groups[movingAt];
  const other = proposals.groups[1 - movingAt];
  if (variant === undefined || group === undefined) {
    return null;
  }
  const paths = variant.paths ?? null;
  return (
    <>
      <p className="aside">
        {a.summary(modName(group.plugin), group.objects.length, group.ground)}.{" "}
        {other !== undefined && a.stays(modName(other.plugin))}
      </p>
      <fieldset className="work-apart-variants">
        {proposals.variants.map((each, at) => (
          <button
            // The kinds are unique among the variants.
            key={each.kind}
            type="button"
            aria-pressed={apart.chosen === at}
            className="work-apart-variant"
            disabled={apart.accepted !== null}
            title={a.variantHint(metresOf(each.distance), each.turn, each.score)}
            onClick={() => apart.choose(at)}
          >
            <strong>{a.variant[each.kind]}</strong>
            <span className="aside">
              {a.variantHint(metresOf(each.distance), each.turn, each.score)}
            </span>
          </button>
        ))}
      </fieldset>
      {variant.notes.map((note) => (
        <Notice key={note} row tone={note === "paths-cut" ? "warning" : "info"}>
          <p>{a.notes[note]}</p>
        </Notice>
      ))}
      {apart.accepted !== null && apart.reachAfter !== null
        ? apart.reachAfter.total > 0 && (
            <Notice row tone={apart.reachAfter.lost > 0 ? "warning" : "ok"}>
              <p>
                {(apart.reachAfter.laid ? a.reachLaid : a.reachOffered)(
                  apart.reachAfter.total,
                  apart.reachAfter.lost,
                )}
              </p>
            </Notice>
          )
        : reached !== null &&
          reached.total > 0 && (
            <Notice row tone={reached.lost > 0 ? "warning" : "ok"}>
              <p>{a.reach(reached.total, reached.lost)}</p>
            </Notice>
          )}
      {paths !== null && (
        <p className="aside" role="status">
          {m.carried({ ...paths, ...reachLost(paths) })} {a.pathsFollow}
        </p>
      )}
      <div className="work-apart-actions">
        {apart.accepted === null ? (
          <>
            <ToggleChip
              on={apart.before}
              onChange={apart.setBefore}
              label={a.showNow}
              hint={a.showNowHint}
            />
            <button
              type="button"
              className="small primary"
              title={a.acceptHint}
              onClick={apart.accept}
            >
              {a.accept}
            </button>
          </>
        ) : (
          <>
            <span className="aside" role="status">
              {a.accepted(apart.accepted)}
              {apart.pathsLaid && ` ${a.pathsLaid}`}
            </span>
            {apart.layArea !== null && <RelayPaths area={apart.layArea} />}
            <button type="button" className="small" onClick={apart.putBack}>
              {a.putBack}
            </button>
          </>
        )}
      </div>
    </>
  );
}
