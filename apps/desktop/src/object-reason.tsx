// Why the patch hides, moves or keeps an object (ADR 0102), as the first
// line of its card in every 3D view: a sign and a few words, the patch it
// comes from where that is not the one edited, and a sign that goes to the
// conflict behind it. Below, in the same place every time, the one action
// that undoes it: show it again, or, where a pair's or a passage's decision
// hid it, show this one alone.

import "./object-reason.css";
import { createContext, type ReactNode, useContext, useId, useState } from "react";
import { useDecisions, useSession } from "./Actions";
import { spotsOfPassage } from "./decisions";
import { doorTexts } from "./door-texts";
import type { AreaObject } from "./generated/area-objects";
import type { MapPassage, MapSpot, ObjectRef, RenderedReport } from "./generated/rendered-report";
import { MoreButton } from "./object-card";
import { useObjectReasonTexts } from "./object-reason-texts";
import { usePassageTitle } from "./passages";
import { matchKey } from "./patch";
import { PinIcon } from "./pins";
import { type Provenance, provenanceOf, type Whereabouts } from "./provenance";
import { passageKey } from "./review-clusters";
import { IconButton } from "./ui/icon-badge";
import { TickIcon } from "./ui/icons";
import { DoorIcon, MoveIcon, OverlapIcon } from "./ui/view-icons";
import { Eye } from "./view-tools";
import { WandIcon } from "./wand";

/** The conflict an object's reason goes to: a spot, a passage, or both. */
export interface ConflictTarget {
  spot: MapSpot | null;
  /** The passage, by its key in the collisions' list, with the passage itself. */
  passage: { key: string; passage: MapPassage } | null;
}

/** What the page around a 3D view tells an object's reason. */
export interface ObjectReasonPage {
  /** The worldspaces of the report, to name a passage by the place it is nearest. */
  worlds: RenderedReport["map"]["worlds"];
  /**
   * Goes to the conflict on this page: picks it in the list and frames it
   * in the view. Without it, the collisions' page opens at it.
   */
  goTo?: (target: ConflictTarget) => void;
}

const ReasonPage = createContext<ObjectReasonPage>({ worlds: [] });

/** Lets the object cards of the views inside tell passages by name and go to conflicts here. */
export function ObjectReasonProvider({
  page,
  children,
}: {
  page: ObjectReasonPage;
  children: ReactNode;
}) {
  return <ReasonPage.Provider value={page}>{children}</ReasonPage.Provider>;
}

/** A spot by its objects, one per mod, as the collisions' list names it. */
export function spotName(spot: MapSpot): string {
  const seen = new Set<string>();
  const names: string[] = [];
  for (const part of spot.parts ?? []) {
    const plugin = part.object.plugin.toLowerCase();
    if (!seen.has(plugin)) {
      seen.add(plugin);
      names.push(part.name);
    }
  }
  return names.join(" · ");
}

/** A plugin's name without its extension. */
const short = (plugin: string) => plugin.replace(/\.(esp|esm|esl)$/i, "");

/** Where an object picked in a view stands. */
export function whereaboutsOf(
  object: AreaObject,
  place: string | null,
  interior: boolean,
): Whereabouts | null {
  return place === null ? null : { place, interior, position: object.position };
}

/** The sign of a reason. */
function ReasonSign({ why }: { why: Provenance }) {
  switch (why.reason) {
    case "door":
      return <DoorIcon />;
    case "passage":
    case "pair":
      return <OverlapIcon />;
    case "together":
      return <WandIcon />;
    case "moved":
      return <MoveIcon />;
    case "kept":
    case "held":
      return <TickIcon />;
    case "none":
      return <Eye open />;
    default:
      return <Eye open={false} />;
  }
}

/**
 * Why the patch hides, moves or keeps `object`, and the action that undoes
 * a hiding. `around` are the objects of the view, to name the one it was
 * taken along with.
 */
export function ObjectReason({
  object,
  where,
  around,
  extra,
  note,
}: {
  object: ObjectRef;
  where: Whereabouts | null;
  around?: readonly AreaObject[];
  /** Actions of the page, after the reason's own, in the same row. */
  extra?: ReactNode;
  /** An explanation of the actions, behind a ⓘ at the end of their row. */
  note?: ReactNode;
}) {
  const r = useObjectReasonTexts();
  const [noteOpen, setNoteOpen] = useState(false);
  const noteId = useId();
  const { t, lang, decideSpot, decidePassage } = useSession();
  const { decisions, setChoices } = useDecisions();
  const page = useContext(ReasonPage);
  const passageTitle = usePassageTitle();
  const why = provenanceOf(decisions, object, where);
  const spot = why.spot === null ? "" : spotName(why.spot);
  const nameOf = (other: ObjectRef) => {
    const found = around?.find((candidate) => matchKey(candidate.id) === matchKey(other));
    return (
      found?.name ??
      found?.model.split("/").pop() ??
      r.unnamed(other.plugin, other.localId.toString(16).padStart(6, "0").toUpperCase())
    );
  };
  const plugins = [...new Set((why.spot?.parts ?? []).map((part) => part.object.plugin))];
  const text = (() => {
    switch (why.reason) {
      case "spot":
        return r.spot(spot);
      case "pair":
        return r.pair(short(plugins[0] ?? ""), short(plugins[1] ?? ""));
      case "door":
        return r.door;
      case "passage":
        return why.passage === null
          ? r.spot(spot)
          : r.passage(passageTitle(why.passage, page.worlds));
      case "around":
        return why.guessed ? r.near(spot) : r.around(spot);
      case "together":
        return why.with === null ? r.own : r.together(nameOf(why.with));
      case "decision":
        return r.decision(spot);
      case "hand":
        return r.hand;
      case "own":
        return r.own;
      case "orphan":
        return r.orphan;
      case "moved":
        return r.moved;
      case "kept":
        return why.spot === null ? r.shownAgain : r.keptAt(spot);
      case "held":
        return why.passage === null
          ? r.keptAt(spot)
          : r.held(passageTitle(why.passage, page.worlds));
      default:
        return r.untouched;
    }
  })();
  // The patch that counts last makes the decision.
  const from = why.patches[why.patches.length - 1];
  const passage =
    why.passage === null ? null : { key: passageKey(why.passage), passage: why.passage };
  // Hidden around a spot or as a pair or a passage: the conflict is there.
  const target: ConflictTarget | null =
    why.spot === null && passage === null
      ? null
      : {
          spot: why.spot,
          passage:
            why.reason === "passage" || why.reason === "held" || why.spot === null ? passage : null,
        };
  const goTo = (to: ConflictTarget) => {
    if (page.goTo !== undefined) {
      page.goTo(to);
      return;
    }
    if (to.passage !== null) {
      const first =
        to.spot ?? spotsOfPassage(to.passage.passage, [...decisions.spots.values()].flat())[0];
      if (first !== undefined) {
        decidePassage(first, to.passage.key);
        return;
      }
    }
    if (to.spot !== null) {
      decideSpot(to.spot);
    }
  };
  const showOnly = () => {
    const { choices, notes } = decisions.showOnly([object]);
    // The objects left hidden stand where this one does.
    for (const note of Object.values(notes)) {
      note.place = where?.place ?? null;
      note.interior = where?.interior === true ? true : undefined;
    }
    setChoices(choices, notes);
  };
  const hidden = why.state === "hidden";
  return (
    <div className="object-reason" data-state={why.state} data-reason={why.reason}>
      <p className="object-reason-line" title={why.reason === "orphan" ? r.orphanHint : undefined}>
        <span className="object-reason-sign">
          <ReasonSign why={why} />
        </span>
        <span className="object-reason-text">
          {text}
          {from !== undefined && !from.edited && (
            <span className="aside"> · {r.inPatch(from.name)}</span>
          )}
        </span>
        {why.pinned && (
          <span className="object-reason-pin" title={r.pinned} role="img" aria-label={r.pinned}>
            <PinIcon />
          </span>
        )}
        <span className="object-reason-go">
          {target !== null && (
            <IconButton icon={<GoToIcon />} label={r.goToConflict} onClick={() => goTo(target)} />
          )}
        </span>
      </p>
      {(hidden || extra !== undefined || note !== undefined) && (
        <div className="object-reason-actions">
          {hidden &&
            (why.wider ? (
              <button
                type="button"
                className="small primary"
                title={r.showOnlyHint}
                onClick={showOnly}
              >
                {r.showOnly}
              </button>
            ) : (
              <button
                type="button"
                className="small primary"
                onClick={() => setChoices(decisions.show([object]))}
              >
                {why.reason === "door" ? doorTexts[lang].showAgain : t.workObjectShow}
              </button>
            ))}
          {extra}
          {note !== undefined && (
            <span className="object-reason-info">
              <MoreButton
                open={noteOpen}
                onToggle={() => setNoteOpen(!noteOpen)}
                controls={noteId}
              />
            </span>
          )}
        </div>
      )}
      {note !== undefined && noteOpen && (
        <div className="card-line-more object-reason-note" id={noteId}>
          {note}
        </div>
      )}
    </div>
  );
}

/** A target with an arrow into it: go to the conflict. */
export function GoToIcon() {
  return (
    <svg
      className="view-sign"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <circle cx="14" cy="10" r="6.5" />
      <circle cx="14" cy="10" r="2" />
      <path d="M3 21l7-7" />
      <path d="M3 16v5h5" />
    </svg>
  );
}
