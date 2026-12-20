// Taking every suggestion in one batch: what the game says about the
// parts asked first, then the one rule of `take-suggestions.ts`. Kept free
// of the window so that it can be tested with an api handed in.

import { ANCHORS_FAILED, type AnchorsRead, readAnchorsAnswer } from "./anchor-lookup.ts";
import type { Api } from "./api";
import { isTheGamesOwn } from "./game-plugins.ts";
import type { ObjectAnchors } from "./generated/object-anchors";
import type { RenderedReport } from "./generated/rendered-report";
import { worldOrCell } from "./map-places.ts";
import { matchKey, type PatchChoices } from "./patch.ts";
import { type Cluster, openIn } from "./review-clusters.ts";
import type { StageSegment } from "./segments";
import {
  type PlaceToTake,
  partsOfPlace,
  placeSuggestion,
  scanHideable,
  type TakeResult,
  takeSuggestions,
} from "./take-suggestions.ts";
import { walkedOn } from "./walk-query.ts";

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
      // The answer says why the ties are not known, where it can: which plugins could not be read.
      const read: AnchorsRead =
        losing.length === 0
          ? { anchors: [], plugins: [] }
          : await api
              .objectAnchorsAnswer(
                worldOrCell(location),
                losing.map((part) => part.id),
              )
              .then(readAnchorsAnswer)
              .catch(() => ANCHORS_FAILED);
      const anchors = read.anchors;
      const walked = await walkedOn(api, where.place, where.centre, losing).catch(() => null);
      if (anchors === null || walked === null) {
        place.unknown = true;
        if (read.plugins.length > 0) {
          place.unknownPlugins = read.plugins;
        }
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
