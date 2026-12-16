// The picture of a pair question: a snapshot of the largest
// place the two mods share, taken from the Map page's own drawing of the
// world, zoomed on that place with the places of the pair marked. Inside a
// building there is no map; a sign names the room. It is drawn once the
// card comes near the view, and cannot be dragged: it is looked at.

import { DoorOpen, ImageOff } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { MapCell, MapSpot, RenderedReport } from "./generated/rendered-report";
import { Grid, type SpotLook, useWorldPicture } from "./MapView";
import { isShown, startingFilter, worldShowing } from "./map-places";
import { readableCell } from "./map-step";
import type { PairArea } from "./pair-areas";
import { Icon } from "./ui/icon";
import { useWizardTexts } from "./use-home-texts";

const NO_CELLS: MapCell[] = [];

/** The height of the snapshot, whatever the card's width. */
const HEIGHT = () => 180;

/** Whether the element has come near the view. */
function useNearView() {
  const slot = useRef<HTMLDivElement>(null);
  const [near, setNear] = useState(false);
  useEffect(() => {
    const element = slot.current;
    if (element === null || near) {
      return;
    }
    const watcher = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          setNear(true);
          watcher.disconnect();
        }
      },
      { rootMargin: "200px 0px" },
    );
    watcher.observe(element);
    return () => watcher.disconnect();
  }, [near]);
  return { slot, near };
}

/** A snapshot of the largest place of `group`. */
export function PairPicture({ report, group }: { report: RenderedReport; group: PairArea }) {
  const w = useWizardTexts();
  const { slot, near } = useNearView();
  const largest = group.places[0];
  const focus = largest?.spots[0]?.item.spot;
  const location = focus?.location;
  const world =
    location?.type === "exterior" ? worldShowing(report.map.worlds, location.world) : undefined;
  const spots = useMemo(
    () =>
      group.places.flatMap((place) =>
        place.spots
          .map(({ item }) => item.spot)
          .filter((spot) => spot.location.type === "exterior"),
      ),
    [group],
  );
  const kinds = useMemo(() => {
    const found = new Map<MapSpot, SpotLook>();
    for (const place of group.places) {
      for (const { item } of place.spots) {
        found.set(item.spot, { kind: place.kind, decided: false });
      }
    }
    return found;
  }, [group]);
  const look = useCallback(
    (spot: MapSpot): SpotLook => kinds.get(spot) ?? { kind: "overlap", decided: false },
    [kinds],
  );
  const markers = useMemo(() => {
    const filter = startingFilter(world);
    return (world?.markers ?? []).filter((marker) => isShown(marker, filter));
  }, [world]);
  const picture = useWorldPicture(near ? world?.name : undefined);
  const caption =
    group.area.key === "inside" || world === undefined
      ? null
      : w.pictureOf(group.area.near, group.area.world);

  if (location === undefined || focus === undefined) {
    return (
      <div className="pair-picture" ref={slot}>
        <div className="pair-picture-sign">
          <Icon of={ImageOff} size={32} />
          <span>{w.noPicture}</span>
        </div>
      </div>
    );
  }
  if (location.type === "interior" || world === undefined) {
    return (
      <div className="pair-picture" ref={slot}>
        <div className="pair-picture-sign">
          <Icon of={location.type === "interior" ? DoorOpen : ImageOff} size={32} />
          <span>
            {location.type === "interior"
              ? w.insidePicture(readableCell(location.cell))
              : w.noPicture}
          </span>
        </div>
      </div>
    );
  }
  return (
    <div className="pair-picture" ref={slot}>
      {near && (
        <div className="pair-picture-map">
          <Grid
            key={group.key}
            cells={NO_CELLS}
            showCells={false}
            terrain={world.terrain ?? null}
            picture={picture}
            owner={-1}
            markers={markers}
            spots={spots}
            picked={null}
            hover={null}
            onPick={() => {}}
            onHover={() => {}}
            focus={focus}
            height={HEIGHT}
            look={look}
          />
        </div>
      )}
      {caption !== null && <span className="pair-picture-caption">{caption}</span>}
    </div>
  );
}
