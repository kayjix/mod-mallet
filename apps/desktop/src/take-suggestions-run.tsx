// Taking every suggestion from a page: the places offered, what the game
// says about their parts asked first, then the one rule of
// `take-suggestions.ts`; and what the batch did, said the same way on
// Map collisions and Step by step.

import { useSession } from "./Actions";
import { useCollisionStepTexts } from "./collision-step-texts";
import type { RenderedReport } from "./generated/rendered-report";
import { LookupUnknown } from "./lookup-unknown";
import { type Cluster, openIn } from "./review-clusters";
import { MeasuredPlaces } from "./review-progress";
import type { StageSegment } from "./segments";
import { takeEverySuggestion } from "./take-every";
import { type PlaceSuggestion, placeSuggestion, type TakeResult } from "./take-suggestions";
import { UndoButton } from "./ui/kit";
import { Notice } from "./ui/notice";
import { useWalkTexts } from "./walkways";

/**
 * What was measured of the places, per scan, while the window is open:
 * shared by Step by step, which measures them, and Map collisions, so that
 * both offer the same suggestions.
 */
export const measuredPlaces = new MeasuredPlaces<RenderedReport, StageSegment[]>();

/**
 * The open places with a clear suggestion, known without asking the game:
 * what the button offers. A place with stacked doors still open is left
 * out; its doors are merged in the door panel.
 */
export function suggestedPlaces(
  clusters: readonly Cluster[],
  survey: ReadonlyMap<string, StageSegment[]>,
): { cluster: Cluster; suggestion: PlaceSuggestion }[] {
  return clusters.flatMap((cluster) => {
    const doors = cluster.spots.some(
      ({ item }) => item.state === "open" && item.spot.doors != null,
    );
    if (openIn(cluster) === 0 || doors) {
      return [];
    }
    const suggestion = placeSuggestion(cluster, survey.get(cluster.key));
    return suggestion === null ? [] : [{ cluster, suggestion }];
  });
}

export { takeEverySuggestion };

/** How many places a batch left open, by why. */
export function leftCounts(result: TakeResult) {
  const count = (why: string) => result.left.filter((place) => place.why === why).length;
  return {
    none: count("no-suggestion"),
    tied: count("tied"),
    walked: count("walked"),
    nothing: count("nothing"),
    doors: count("doors"),
    unknown: count("unknown"),
    held: result.taken.filter((place) => place.open.length > 0).length,
  };
}

/**
 * What a batch of suggestions taken did, in one line, with the places
 * left to the user to go to and the one undo for the whole batch.
 */
export function TakenNote({
  result,
  labelOf,
  onGo,
  onUndo,
  current,
  chosen = false,
}: {
  result: TakeResult;
  /** A place's name in the lists, by its key; null where it is no longer listed. */
  labelOf: (key: string) => string | null;
  onGo: (key: string) => void;
  /** Takes the whole batch back; none once it is no longer the last change. */
  onUndo: (() => void) | null;
  /** The place shown now, marked in the lists. */
  current?: string | null;
  /** The user picked the side (a pair's answer): the note does not say "as suggested". */
  chosen?: boolean;
}) {
  const c = useCollisionStepTexts();
  const w = useWalkTexts();
  const counts = leftCounts(result);
  const { lang } = useSession();
  // Where the ties were unreadable, the plugins that could not be read are named.
  const unreadable = [
    ...new Set(
      result.left.flatMap((place) => (place.why === "unknown" ? (place.plugins ?? []) : [])),
    ),
  ];
  const list = (keys: string[]) =>
    keys.map((key) => {
      const label = labelOf(key);
      return label === null ? null : (
        <button
          type="button"
          key={key}
          className="small"
          aria-pressed={key === current}
          onClick={() => onGo(key)}
        >
          {label}
        </button>
      );
    });
  // Places that are no longer listed (decided since) are not counted either.
  const listed = (keys: string[]) => keys.filter((key) => labelOf(key) !== null);
  const walked = listed(
    result.left.filter((place) => place.why === "walked").map((place) => place.key),
  );
  const tied = listed([
    ...result.left.filter((place) => place.why === "tied").map((place) => place.key),
    ...result.taken.filter((place) => place.open.length > 0).map((place) => place.key),
  ]);
  return (
    <Notice tone="ok" role="status" className="taken-note">
      <p>
        {c.takeDone(result.taken.length, counts, chosen)}
        {onUndo !== null && (
          <>
            {" "}
            <UndoButton onClick={onUndo} />
          </>
        )}
      </p>
      {walked.length > 0 && (
        <Notice tone="warning" row className="walk-doubtful">
          <span>{w.doubtfulTitle(walked.length)}</span>
          {list(walked)}
        </Notice>
      )}
      {unreadable.length > 0 && <LookupUnknown what="ties" lang={lang} plugins={unreadable} row />}
      {tied.length > 0 && (
        <Notice tone="warning" row className="taken-tied">
          <span>{c.takeTiedTitle(tied.length)}</span>
          {list(tied)}
        </Notice>
      )}
    </Notice>
  );
}
