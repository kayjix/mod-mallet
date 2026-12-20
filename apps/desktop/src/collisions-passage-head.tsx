// The head of an opened passage in the collisions page: the passage's own
// panel, and the notice where what a decision needs could not be read.

import type { Dispatch, ReactNode, SetStateAction } from "react";
import { useDecisions, useSession } from "./Actions";
import type { NotFineMark } from "./game-check-tests";
import type { ObjectRef, RenderedReport } from "./generated/rendered-report";
import { LookupUnknown, type UnknownWhat } from "./lookup-unknown";
import type { PassageSide, RestoredObject, StayingPart } from "./passage-choices";
import { PassageHead, type PassageOutcome, type PassageVersion } from "./passage-view";
import { chooseObject, matchKey, type PatchChoices } from "./patch";
import type { Cluster } from "./review-clusters";
import type { StageSegment } from "./segments";
import { undoDecision } from "./undo-decision";

/** What the last decision of a passage did, with the choices before it for the undo. */
export interface PassageOutcomeNote {
  done: PassageOutcome;
  before: PatchChoices;
  /** The choices the decision made, to take back exactly what it changed. */
  after: PatchChoices;
}

/** What keeping one version of the passage would leave and bring back. */
export interface PassagePreview {
  stays: StayingPart[];
  restored: RestoredObject[];
}

/** What the head of an opened passage shows and does. */
export interface PassageHeadBlockProps {
  /** The one line that escalates from the passage: its pair, or a troublemaker. */
  up?: ReactNode;
  cluster: Cluster;
  worlds: RenderedReport["map"]["worlds"];
  segments: StageSegment[] | null;
  outcome: PassageOutcomeNote | null;
  setOutcome: Dispatch<SetStateAction<PassageOutcomeNote | null>>;
  /** Whether a decision waits for what the game ties in. */
  deciding: boolean;
  /** What of the side given up stays, as the passage is decided now; null while that is not known. */
  stays: StayingPart[] | null;
  /** The version pointed at, and what keeping it would do; null while none is. */
  version: PassageVersion;
  previewed: PassagePreview | null;
  /** Whether the passage is kept as the game has it. */
  gameKept: boolean;
  onHideAnyway: (objects: ObjectRef[]) => void;
  onKeep: (side: PassageSide) => void;
  onVersion: (version: PassageVersion) => void;
  /** The parts looked at with their eye closed, by {@link matchKey}. */
  lookedAway: ReadonlySet<string>;
  setLookedAway: (next: ReadonlySet<string>) => void;
  onUndecide: () => void;
  /** Whether the undo brings back exactly the earlier choices; else it only reopens the passage. */
  undoExact: boolean;
  checkedDay: number | null;
  notFine: NotFineMark | null;
  /** What could not be read, with how to ask again; null when nothing failed. */
  unknown: { what: UnknownWhat; plugins?: readonly string[]; onRetry: () => void } | null;
}

/** The passage panel with the notice of what could not be read under it. */
export function PassageHeadBlock(props: PassageHeadBlockProps) {
  const { lang, patchChoices: choices, setPatchChoices } = useSession();
  const { decisions: shared } = useDecisions();
  const { cluster, outcome, setOutcome, lookedAway } = props;
  return (
    <>
      <PassageHead
        up={props.up}
        cluster={cluster}
        worlds={props.worlds}
        decided={
          cluster.passage === undefined
            ? { type: "open" }
            : shared.decisionOfPassage(cluster.passage.passage)
        }
        segments={props.segments}
        outcome={outcome !== null && outcome.done.key === cluster.key ? outcome.done : null}
        pending={props.deciding}
        stays={props.stays ?? []}
        checking={props.stays === null && props.unknown === null}
        previewed={
          props.previewed === null || props.version === "now" || props.version === null
            ? null
            : {
                side: props.version,
                stays: props.previewed.stays,
                restored: props.previewed.restored,
              }
        }
        gameKept={props.gameKept}
        onHideAnyway={props.onHideAnyway}
        onKeep={props.onKeep}
        onLook={props.onVersion}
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
            props.setLookedAway(next);
          },
          onShow: (objects) => setPatchChoices(shared.show(objects)),
        }}
        onUndecide={props.onUndecide}
        undoExact={props.undoExact}
        checkedDay={props.checkedDay}
        notFine={props.notFine}
        onUndo={() => {
          if (outcome !== null) {
            setPatchChoices(undoDecision(choices, outcome.before, outcome.after));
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
      {props.unknown !== null && (
        <LookupUnknown
          what={props.unknown.what}
          lang={lang}
          plugins={props.unknown.plugins}
          onRetry={props.unknown.onRetry}
        />
      )}
    </>
  );
}
