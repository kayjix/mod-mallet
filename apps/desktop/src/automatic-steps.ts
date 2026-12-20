// The deciding steps of Step by step's automatic run, as functions of their
// own so that a script can run them against a made-up setup (the window
// carries them out and shows their progress): the places, with what the
// user's rules answer, the clear suggestions, and the game's version where
// the kept mod stands on a swapped object of the game; and the paths.

import type { Api } from "./api";
import { automaticHooks } from "./automatic-hooks.ts";
import { markWritten } from "./book.ts";
import { withGameVersion } from "./game-version.ts";
import type { PairRule, PatchBook, PatchWritten } from "./generated/patch-book";
import type { RenderedReport } from "./generated/rendered-report";
import { pairAreas } from "./pair-areas.ts";
import { hitsOf } from "./pair-rules.ts";
import { applyPairRules } from "./pair-rules-run.ts";
import type { PatchChoices } from "./patch.ts";
import { mayKeepWithoutAsking } from "./restores.ts";
import type { Cluster } from "./review-clusters";
import type { StageSegment } from "./segments";
import type { TakeResult } from "./take-suggestions.ts";

/** `takeEverySuggestion`, handed in so that this file can be tested without the window; without `keep` it follows the suggestions. */
export type TakeAll = (
  api: Api,
  input: {
    choices: PatchChoices;
    clusters: readonly Cluster[];
    survey: ReadonlyMap<string, StageSegment[]>;
    worlds: RenderedReport["map"]["worlds"];
    keep?: (cluster: Cluster) => 0 | 1 | null;
    onProgress?: (done: number, total: number) => void;
  },
) => Promise<TakeResult>;

/** What the places step did. */
export interface PlacesDone {
  /** The choices after it. */
  choices: PatchChoices;
  /** Places the user's rules decided, and rules that kept both sides. */
  byRules: { places: number; kept: number } | null;
  /** Places decided by suggestion. */
  taken: number;
  /** Open places left for Guided. */
  left: number;
  /** Objects of the game brought back as the game had them. */
  restored: number;
}

/**
 * The places step: first the rules (`applyPairRules`, the function the
 * questions use), then every open place with a clear suggestion the careful
 * way, then, for each place decided with a passage, the game's version the
 * hook calls safe. `clustersOf` reads the open places of a set of choices.
 */
export async function decidePlaces(
  api: Api,
  take: TakeAll,
  input: {
    report: RenderedReport;
    choices: PatchChoices;
    rules: readonly PairRule[];
    clustersOf: (choices: PatchChoices) => readonly Cluster[];
    survey: ReadonlyMap<string, StageSegment[]>;
    modOf: (plugin: string) => string;
    onProgress?: (done: number, total: number, rules: boolean) => void;
  },
): Promise<PlacesDone> {
  let choices = input.choices;
  const worlds = input.report.map.worlds;
  let byRules: PlacesDone["byRules"] = null;
  const hits = hitsOf(input.rules, pairAreas(input.clustersOf(choices), worlds, input.modOf));
  if (hits.length > 0) {
    const applied = await applyPairRules(api, take, {
      choices,
      hits,
      survey: input.survey,
      worlds,
      modOf: input.modOf,
      onProgress: (done, total) => input.onProgress?.(done, total, true),
    });
    choices = applied.choices;
    byRules = { places: applied.places, kept: applied.kept };
  }
  const clusters = input.clustersOf(choices);
  const result: TakeResult = await take(api, {
    choices,
    clusters,
    survey: input.survey,
    worlds,
    onProgress: (done, total) => input.onProgress?.(done, total, false),
  });
  choices = result.choices;
  let restored = 0;
  const gameVersion = automaticHooks.gameVersion;
  if (gameVersion !== undefined) {
    for (const place of result.taken) {
      // The game's version is never brought back without the user (ADR 0117).
      if (!mayKeepWithoutAsking(place.keep)) {
        continue;
      }
      const passage = clusters.find((cluster) => cluster.key === place.key)?.passage?.passage;
      if (passage !== undefined) {
        const back = gameVersion(passage, place.keep);
        choices = withGameVersion(choices, back);
        restored += back.length;
      }
    }
  }
  // What is still open in the choices as they are now, which includes the
  // places taken that keep a spot open because a part stays.
  const open = input
    .clustersOf(choices)
    .filter((cluster) => cluster.spots.some(({ item }) => item.state === "open")).length;
  return {
    choices,
    byRules,
    taken: result.taken.length,
    left: open,
    restored,
  };
}

/** The statuses of a request the mod manager took. */
export const HANDED_ON: readonly string[] = ["installing", "started", "applied"];

/**
 * The book once a patch's install had the status `status`: the patch is
 * marked written only where the mod manager took the install, otherwise the
 * book is returned as it was (null for "not taken", so the caller can say so).
 */
export function bookAfterInstall(
  book: PatchBook,
  id: string,
  written: PatchWritten,
  status: string,
): PatchBook | null {
  return HANDED_ON.includes(status) ? markWritten(book, id, written) : null;
}
