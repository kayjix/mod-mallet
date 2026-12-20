// The spot of the collisions in 3D, up close (ADR 0040).

import { type ComponentProps, type ReactNode, useMemo, useState } from "react";
import { CopyButton, useDecisions, useSession } from "./Actions";
import { ActionPlaceInfo } from "./action-places";
import type { useMoveApart } from "./apart-panel";
import { type AreaLayer, objectKey, type PartTools } from "./area-layer";
import { CLOSE, type StageFrame } from "./collisions-model";
import type { SpotProps } from "./collisions-spot";
import type { AreaObject, AreaObjects } from "./generated/area-objects";
import type { ObjectRef } from "./generated/rendered-report";
import { InteriorView } from "./InteriorView";
import { useWorldPicture } from "./MapView";
import { MapView3D } from "./MapView3D";
import { type Picked, worldOrCell } from "./map-places";
import { MoveButtons, MovedNote } from "./move-controls";
import { FreeObjectActions, PartsTogether, spotOf } from "./object-actions";
import { hideKindOf } from "./object-card-rules.ts";
import { ObjectReason, ObjectReasonProvider, whereaboutsOf } from "./object-reason";
import { goesWithSide } from "./patch";
import type { PathsOverlay } from "./paths-layer";
import type { restoresOf } from "./restores";

/** The spot in 3D, up close, with what is hidden drawn as ghosts or left out. */
export function Stage({
  report,
  reasonPage,
  item,
  ordered,
  hiddenObjects,
  preview,
  marks,
  onPick,
  onDecide,
  onDoor,
  onArea,
  previewObjects,
  tools,
  paint,
  paths = null,
  lookAt = null,
  legend,
  frame = null,
  focusKeys = null,
  plain,
  onLayer,
  restores = null,
  previewMoves = null,
}: Pick<
  SpotProps,
  | "report"
  | "reasonPage"
  | "item"
  | "ordered"
  | "hiddenObjects"
  | "preview"
  | "marks"
  | "onPick"
  | "onDecide"
  | "onDoor"
> & {
  onArea: (area: AreaObjects | null) => void;
  /** Where the camera stays, framing a place larger than the spot (ADR 0072). */
  frame?: StageFrame | null;
  /** What is lit up instead of the spot's parts, such as a passage's. */
  focusKeys?: Set<string> | null;
  /** Whether the place is shown as the game would. */
  plain: boolean;
  /** The versions taken back the view draws, while a version is previewed (ADR 0117). */
  restores?: ReturnType<typeof restoresOf> | null;
  /** Told about the view's layer of objects, to measure what it shows. */
  onLayer?: (layer: AreaLayer | null) => void;
  /** Moves drawn without being recorded: a variant of moving apart. */
  previewMoves?: ReturnType<typeof useMoveApart>["preview"];
  /** Objects left out to look at, without deciding. */
  previewObjects: ObjectRef[];
  /** The page's tools for the bar over the view. */
  tools: ReactNode;
  /** What more to draw over the 3D view, such as the ways characters take. */
  paint?: ComponentProps<typeof MapView3D>["paint"];
  /** The repair of paths to show in the view (ADR 0058), if any. */
  paths?: PathsOverlay | null;
  /** One part looked at alone: lit up, the spot's other parts as ghosts. */
  lookAt?: ObjectRef | null;
  /** Shown over the view, such as the legend of the paths mode (ADR 0071). */
  legend?: ReactNode;
}) {
  const { t } = useSession();
  const location = item.spot.location;
  const worldName = location.type === "exterior" ? location.world : undefined;
  // A city inside its walls is drawn on the map of the world whose land it
  // uses, with its objects.
  const world = report.map.worlds.find(
    (candidate) =>
      candidate.name === worldName ||
      (worldName !== undefined && (candidate.children ?? []).includes(worldName)),
  );
  const picture = useWorldPicture(world?.terrain ? world.name : undefined);
  const [hover, setHover] = useState<Picked | null>(null);
  const worldSpots = useMemo(
    () =>
      ordered
        .map((candidate) => candidate.spot)
        .filter(
          (spot) =>
            spot.location.type === "exterior" &&
            world !== undefined &&
            (spot.location.world === world.name ||
              (world.children ?? []).includes(spot.location.world)),
        ),
    [ordered, world],
  );
  const markers = useMemo(
    () => (world?.markers ?? []).filter((marker) => marker.origin !== "removed"),
    [world],
  );
  const viewCentre = frame?.centre ?? null;
  // Framed, the camera stays on the frame whichever of its spots is open.
  // What the markings mean here: the spot's parts, and what the patch hides.
  const markingsLegend = (
    <>
      <span className="work-legend-focus" /> {t.workThisSpot}
      <span className="work-legend-ghost" /> {t.workGhost}
    </>
  );
  const framedPick = useMemo<Picked | null>(
    () =>
      frame === null ? null : { type: "spot", spot: { ...frame.spot, position: frame.centre } },
    [frame],
  );
  const spotPick = useMemo<Picked>(() => ({ type: "spot", spot: item.spot }), [item.spot]);
  const picked = framedPick ?? spotPick;
  const parts = item.spot.parts ?? [];
  const looked = lookAt === null ? null : objectKey(lookAt.plugin, lookAt.localId);
  const viewFocus = focusKeys;
  const focus = useMemo(
    () =>
      viewFocus !== null
        ? viewFocus
        : looked === null
          ? new Set(parts.map((part) => objectKey(part.object.plugin, part.object.localId)))
          : new Set([looked]),
    [parts, looked, viewFocus],
  );
  const ghosts = useMemo(() => {
    const keys = new Set(hiddenObjects.map((object) => objectKey(object.plugin, object.localId)));
    for (const part of parts) {
      if (preview.has(part.plugin) && goesWithSide(part)) {
        keys.add(objectKey(part.object.plugin, part.object.localId));
      }
    }
    for (const object of previewObjects) {
      keys.add(objectKey(object.plugin, object.localId));
    }
    // Looking at one part alone, the others show as ghosts.
    if (looked !== null) {
      for (const part of parts) {
        const key = objectKey(part.object.plugin, part.object.localId);
        if (key !== looked) {
          keys.add(key);
        }
      }
    }
    return keys;
  }, [hiddenObjects, parts, preview, previewObjects, looked]);

  // An object of another collision picked in the view opens that collision.
  const { spots: spotsByFinding } = useSession();
  const { decisions } = useDecisions();
  const openSpotOf = (object: AreaObject | null) => {
    if (object === null) {
      return;
    }
    const key = objectKey(object.id.plugin, object.id.localId);
    if (parts.some((part) => objectKey(part.object.plugin, part.object.localId) === key)) {
      return;
    }
    const spot = spotOf(spotsByFinding, object);
    if (spot !== null) {
      onPick(spot);
    }
  };

  // What can be done with an object picked in the view.
  // The cards name passages by their places and go to conflicts in the list.
  const withPage = (object: AreaObject, tools: PartTools) => (
    <ObjectReasonProvider page={reasonPage}>{extra(object, tools)}</ObjectReasonProvider>
  );
  const extra = (object: AreaObject, tools: PartTools) => {
    const key = objectKey(object.id.plugin, object.id.localId);
    const part = parts.find(
      (candidate) => objectKey(candidate.object.plugin, candidate.object.localId) === key,
    );
    if (part !== undefined && hideKindOf(part) === "on-its-own") {
      // A game object a mod changed, or a part the scan keeps from hiding with its side:
      // hidden on its own, after what ties it, with the warnings of any object (3d-interaction book).
      return (
        <FreeObjectActions
          object={object}
          tools={tools}
          place={worldOrCell(location)}
          interior={location.type === "interior"}
          against={parts
            .filter((other) => other.plugin !== part.plugin)
            .map((other) => other.object)}
          conflicts={false}
          scanHideable={part.hideable}
        />
      );
    }
    if (part !== undefined) {
      // A door of stacked doors goes through the door decision (ADR 0067).
      const door = item.spot.doors !== null && item.spot.doors !== undefined;
      // Hidden on its own, by the spot's choice, by merged doors or by the
      // decision of its passage (ADR 0072), and shown again the same way as
      // anywhere (ADR 0081).
      const hidden = decisions.isHidden(part.object);
      const place = worldOrCell(location);
      const interior = location.type === "interior";
      // Moving is offered for what is shown, beside hiding it, in the same row.
      const against = parts
        .filter((other) => other.plugin !== part.plugin)
        .map((other) => other.object);
      return (
        <>
          {/* Why the patch hides, moves or keeps it, and showing it again (ADR 0102). */}
          <ObjectReason
            object={part.object}
            where={whereaboutsOf(object, place, interior)}
            around={tools.layer?.area?.objects}
            extra={
              hidden ? undefined : (
                <>
                  <button
                    type="button"
                    className="small primary"
                    onClick={() => (door ? onDoor(part.object, true) : onDecide(part.plugin))}
                  >
                    {t.workHideObject}
                  </button>
                  <MoveButtons object={object} tools={tools} against={against} />
                </>
              )
            }
          />
          {!hidden && <MovedNote object={object} />}
          <ActionPlaceInfo
            object={object}
            place={place}
            interior={interior}
            around={tools.layer?.area?.objects}
          />
          <PartsTogether tools={tools} place={place} interior={interior} />
        </>
      );
    }
    return (
      <FreeObjectActions
        object={object}
        tools={tools}
        place={worldOrCell(location)}
        interior={location.type === "interior"}
      />
    );
  };

  if (location.type === "interior") {
    return (
      <InteriorView
        key={location.cell}
        cell={location.cell}
        centre={viewCentre ?? item.spot.position ?? null}
        focus={focus}
        hidden={ghosts}
        restores={restores}
        plain={plain}
        markingsLegend={markingsLegend}
        objectExtra={withPage}
        onObject={openSpotOf}
        onArea={onArea}
        onLayer={onLayer}
        tools={tools}
        paths={paths}
        paint={paint}
      >
        {legend}
      </InteriorView>
    );
  }
  if (world === undefined || !world.terrain) {
    return (
      <div className="map-frame map-missing work-inside">
        <p className="empty">{t.workNoLand}</p>
        <div className="console">
          <code className="command" title={t.consoleHint}>
            {item.spot.console}
          </code>
          <CopyButton text={item.spot.console} />
        </div>
      </div>
    );
  }
  return (
    <MapView3D
      key={world.name}
      world={world}
      terrain={world.terrain}
      picture={picture}
      owner={-1}
      showCells={false}
      markers={marks ? markers : []}
      spots={marks ? worldSpots : []}
      picked={picked}
      hover={hover}
      onPick={(next) => {
        if (next?.type === "spot") {
          onPick(next.spot);
        }
      }}
      onHover={setHover}
      focus={focus}
      hidden={ghosts}
      restores={restores}
      objectExtra={withPage}
      onObject={openSpotOf}
      spotDistance={frame?.distance ?? CLOSE}
      plain={plain}
      markingsLegend={markingsLegend}
      onArea={onArea}
      onLayer={onLayer}
      tools={tools}
      paint={paint}
      paths={paths}
      previewMoves={previewMoves}
    >
      {legend}
    </MapView3D>
  );
}
