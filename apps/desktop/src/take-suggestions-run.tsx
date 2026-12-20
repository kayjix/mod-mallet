// Taking every suggestion from a page: the places offered, what the game
// says about their parts asked first, then the one rule of
// `take-suggestions.ts`; and what the batch did, said the same way on
// Map collisions and Step by step.

import type { Api } from "./api";
import { useCollisionStepTexts } from "./collision-step-texts";
import { isTheGamesOwn } from "./game-plugins";
import type { ObjectAnchors } from "./generated/object-anchors";
import type { RenderedReport } from "./generated/rendered-report";
import { worldOrCell } from "./map-places";
import { matchKey, type PatchChoices } from "./patch";
import { type Cluster, openIn } from "./review-clusters";
import { MeasuredPlaces } from "./review-progress";
import type { StageSegment } from "./segments";
import {
  type PlaceSuggestion,
  type PlaceToTake,
  partsOfPlace,
  placeSuggestion,
  scanHideable,
  type TakeResult,
  takeSuggestions,
} from "./take-suggestions";
import { UndoButton } from "./ui/kit";
import { Notice } from "./ui/notice";
import { useWalkTexts, walkedOn } from "./walkways";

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

/** The worldspace (a city's parent, whose paths it walks) or cell a place's paths are asked in. */
function walkPlace(
  cluster: Cluster,
  worlds: RenderedReport["map"]["worlds"],
): { place: string; centre: [number, number] | null } | null {
  const location = cluster.spots[0]?.item.spot.location;
  if (location === undefined) {
    return null;
  }
  if (location.type === "interior") {
    return { place: location.cell, centre: null };
  }
  const parent = worlds.find((world) => (world.children ?? []).includes(location.world));
  return { place: parent?.name ?? location.world, centre: [cluster.centre[0], cluster.centre[1]] };
}

/**
 * Takes the suggestion of every open place of `clusters` in one batch:
 * for each place with one, asks the game what ties in the parts of the
 * side given up and where characters walk on them, then decides by
 * {@link takeSuggestions}. Places without a suggestion are reported as
 * left open.
 */
export async function takeEverySuggestion(
  api: Api,
  input: {
    choices: PatchChoices;
    clusters: readonly Cluster[];
    survey: ReadonlyMap<string, StageSegment[]>;
    worlds: RenderedReport["map"]["worlds"];
    /**
     * The side to keep where the user answered for the place, as a pair
     * question does (ADR 0116): it stands in for the suggestion, and the
     * same careful rule decides what of the other side goes.
     */
    keep?: (cluster: Cluster) => 0 | 1 | null;
    /** Told after each open place has been looked at: how many of how many. */
    onProgress?: (done: number, total: number) => void;
  },
): Promise<TakeResult> {
  const places: PlaceToTake[] = [];
  const total = input.clusters.filter((cluster) => openIn(cluster) > 0).length;
  let done = 0;
  input.onProgress?.(0, total);
  for (const cluster of input.clusters) {
    if (openIn(cluster) === 0) {
      continue;
    }
    const measured = input.survey.get(cluster.key);
    const suggested = placeSuggestion(cluster, measured)?.side ?? null;
    const side = input.keep === undefined ? suggested : input.keep(cluster);
    const parts = partsOfPlace(cluster, measured);
    const place: PlaceToTake = {
      key: cluster.key,
      plugins: cluster.plugins,
      spots: cluster.spots.map(({ key, item }) => ({ key, spot: item.spot })),
      keep: side,
      parts: [parts[0].map((part) => part.id), parts[1].map((part) => part.id)],
      facts: { tie: () => undefined, hideable: () => undefined, walked: () => false },
    };
    const where = walkPlace(cluster, input.worlds);
    const location = cluster.spots[0]?.item.spot.location;
    if (side !== null && (where === null || location === undefined)) {
      // Without a place to ask about, nothing is known of ties or walks.
      place.unknown = true;
    } else if (side !== null && where !== null && location !== undefined) {
      const losing = parts[side === 0 ? 1 : 0].filter((part) => !isTheGamesOwn(part.id));
      const anchors =
        losing.length === 0
          ? []
          : await api
              .objectAnchors(
                worldOrCell(location),
                losing.map((part) => part.id),
              )
              .catch(() => null);
      const walked = await walkedOn(api, where.place, where.centre, losing).catch(() => null);
      if (anchors === null || walked === null) {
        place.unknown = true;
      } else {
        const ties = new Map<string, ObjectAnchors>(
          anchors.map((tie) => [matchKey(tie.object), tie]),
        );
        const hideable = scanHideable(cluster);
        place.facts = {
          tie: (object) => ties.get(matchKey(object)),
          hideable: (object) => hideable.get(matchKey(object)),
          walked: (object) => (walked.get(matchKey(object)) ?? 0) > 0,
        };
      }
    }
    places.push(place);
    done += 1;
    input.onProgress?.(done, total);
  }
  return takeSuggestions({ choices: input.choices, places });
}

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
      {tied.length > 0 && (
        <Notice tone="warning" row className="taken-tied">
          <span>{c.takeTiedTitle(tied.length)}</span>
          {list(tied)}
        </Notice>
      )}
    </Notice>
  );
}
