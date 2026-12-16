// From an asset to the places it is used (package 6): the places read so far
// where objects use one of the asset's models, each one click from its place
// file. Mod Mallet has no index of every placed object, so it lists what it
// has read (3D views, place files) and can read more places, the ones with
// something to decide first, a few at a time.

import { useMemo, useState } from "react";
import { useSession } from "./Actions";
import {
  hasRead,
  type ModelPlace,
  markRead,
  placesOfModel,
  placesRead,
  useModelUses,
} from "./model-uses";
import { knownPlaces, placeId, placeName } from "./place-file";
import { whatIsHereTexts } from "./what-is-here-texts";
import "./what-is-here.css";

/** How many places one click on "look in more places" reads. */
const BATCH = 6;

/** The places where objects use any of `models`, and a way to read more places. */
export function AssetPlaces({ models }: { models: string[] }) {
  const { lang, api, spots, report, openPlace, patchChoices, decided } = useSession();
  const w = whatIsHereTexts[lang];
  useModelUses();
  const [reading, setReading] = useState(false);
  const known = useMemo(
    () =>
      knownPlaces({
        spots: [...spots.values()].flat(),
        pathConflicts: report?.pathConflicts,
        pathStacks: report?.pathStacks,
        unlaidPaths: report?.unlaidPaths,
        choices: patchChoices,
        decisionOf: (spot) => decided.decisionOf(spot),
      }),
    [spots, report, patchChoices, decided],
  );
  const merged = new Map<string, ModelPlace>();
  for (const model of models) {
    for (const { place, count } of placesOfModel(model)) {
      const id = placeId(place);
      merged.set(id, { place, count: (merged.get(id)?.count ?? 0) + count });
    }
  }
  const list = [...merged.values()].sort((a, b) => b.count - a.count);
  const unread = known.filter((place) => !hasRead(place));
  const readMore = async () => {
    setReading(true);
    for (const place of unread.slice(0, BATCH)) {
      // The session's api notes the models of what it reads.
      await (place.type === "interior"
        ? api.interiorObjects(place.cell)
        : api.areaObjects(place.world, (place.x + 0.5) * 4096, (place.y + 0.5) * 4096, 2200)
      ).catch(() => null);
      markRead(place);
    }
    setReading(false);
  };
  return (
    <section className="asset-places">
      <h4>{w.usedAt}</h4>
      <p className="aside">{w.usedAtHint(placesRead())}</p>
      {list.length === 0 ? (
        <p className="aside">{w.usedAtNone}</p>
      ) : (
        <span className="what-is-here-links">
          {list.slice(0, 12).map(({ place, count }) => (
            <button
              key={placeId(place)}
              type="button"
              className="small quiet"
              title={w.usedCount(count)}
              onClick={() => openPlace?.(place)}
            >
              {placeName(place)} ({count})
            </button>
          ))}
        </span>
      )}
      {unread.length > 0 ? (
        <button type="button" className="small" disabled={reading} onClick={readMore}>
          {reading ? w.reading : w.readMore}
        </button>
      ) : (
        <p className="aside">{w.readAll}</p>
      )}
    </section>
  );
}
