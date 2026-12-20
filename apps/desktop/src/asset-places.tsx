// From an asset to the places it is used (package 6): every place where
// objects use one of the asset's models, each one click from its place file.
// The list comes from the index of every placed object of the setup, so it
// is complete without any place being looked at first. Where the index
// cannot be read, the list falls back on the places the window has read
// (3D views, place files), and places can be read a few at a time.

import { useMemo, useState } from "react";
import { useSession } from "./Actions";
import { actionTexts } from "./action-texts";
import { CELL } from "./map-places";
import { placesToList } from "./model-places";
import {
  hasRead,
  type ModelPlace,
  markRead,
  placesOfModel,
  placesRead,
  useModelUses,
} from "./model-uses";
import { knownPlaces, placeId, placeName } from "./place-file";
import { useModelPlaces } from "./use-model-places";
import { whatIsHereTexts } from "./what-is-here-texts";
import "./what-is-here.css";

/** How many places one click on "look in more places" reads. */
const BATCH = 6;

/** How many places are listed. */
const LISTED = 12;

/** The places where objects use any of `models`. */
export function AssetPlaces({ models }: { models: string[] }) {
  const remote = useModelPlaces(models);
  const { lang } = useSession();
  const w = whatIsHereTexts[lang];
  return (
    <section className="asset-places">
      <h4>{w.usedAt}</h4>
      {remote === undefined ? (
        <p className="aside">{w.usedAtLooking}</p>
      ) : remote === null ? (
        <ReadSoFar models={models} />
      ) : (
        <Listed remote={remote} />
      )}
    </section>
  );
}

/** The places of the index of the whole setup. */
function Listed({ remote }: { remote: NonNullable<ReturnType<typeof useModelPlaces>> }) {
  const { lang, openPlace } = useSession();
  const w = whatIsHereTexts[lang];
  const { places, total } = placesToList(remote, []);
  return (
    <>
      <p className="aside">{total === 0 ? w.usedAtNoneAnywhere : w.usedAtTotal(total)}</p>
      <PlaceButtons places={places.slice(0, LISTED)} open={openPlace} />
    </>
  );
}

function PlaceButtons({
  places,
  open,
}: {
  places: ModelPlace[];
  open?: (place: ModelPlace["place"]) => void;
}) {
  const { lang } = useSession();
  const w = whatIsHereTexts[lang];
  return (
    <span className="what-is-here-links">
      {places.map(({ place, count }) => (
        <button
          key={placeId(place)}
          type="button"
          className="small quiet"
          title={w.usedCount(count)}
          onClick={() => open?.(place)}
        >
          {placeName(place)} ({count})
        </button>
      ))}
    </span>
  );
}

/** The fallback where the index cannot be read: the places read so far, and a way to read more. */
function ReadSoFar({ models }: { models: string[] }) {
  const { lang, api, spots, report, openPlace, patchChoices, decided } = useSession();
  const w = whatIsHereTexts[lang];
  useModelUses();
  const [reading, setReading] = useState(false);
  // The places that could not be read: not tried again in this window, and
  // never noted as read.
  const [unreadable, setUnreadable] = useState<ReadonlySet<string>>(new Set());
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
  const unread = known.filter((place) => !hasRead(place) && !unreadable.has(placeId(place)));
  const readMore = async () => {
    setReading(true);
    const failed: string[] = [];
    try {
      for (const place of unread.slice(0, BATCH)) {
        try {
          // The session's api notes the models of what it reads.
          await (place.type === "interior"
            ? api.interiorObjects(place.cell)
            : api.areaObjects(place.world, (place.x + 0.5) * CELL, (place.y + 0.5) * CELL, 2200));
          markRead(place);
        } catch {
          failed.push(placeId(place));
        }
      }
    } finally {
      if (failed.length > 0) {
        setUnreadable((now) => new Set([...now, ...failed]));
      }
      setReading(false);
    }
  };
  return (
    <>
      <p className="aside">{w.usedAtHint(placesRead())}</p>
      {list.length === 0 ? (
        <p className="aside">{w.usedAtNone}</p>
      ) : (
        <PlaceButtons places={list.slice(0, LISTED)} open={openPlace} />
      )}
      {unreadable.size > 0 && (
        <p className="aside" role="status">
          {w.readFailed(unreadable.size)}
        </p>
      )}
      {unread.length > 0 ? (
        <button type="button" className="small" disabled={reading} onClick={readMore}>
          {reading ? w.reading : w.readMore}
        </button>
      ) : unreadable.size > 0 ? (
        // Not "every place was read": the failed ones can be asked again.
        <button type="button" className="small" onClick={() => setUnreadable(new Set())}>
          {actionTexts[lang].unknown.retry}
        </button>
      ) : (
        <p className="aside">{w.readAll}</p>
      )}
    </>
  );
}
