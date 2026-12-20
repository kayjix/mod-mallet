// What can be done with one object picked in a 3D view (ADR 0040, 0046):
// hide it on its own through the patch, with the reasons the game may rely
// on it; show it again however it was hidden; take what the magic wand
// took along with it (ADR 0055); or, where it is part of a
// collision, decide that collision on the collisions' page.

import { type ReactNode, useEffect, useState } from "react";
import { useDecisions, useSession } from "./Actions";
import { ActionPlaceInfo } from "./action-places";
import { ANCHORS_FAILED, readAnchorsAnswer } from "./anchor-lookup";
import type { Api } from "./api";
import { objectKey, type PartTools } from "./area-layer";
import { CharacterInfo } from "./character-info";
import { collisionsTexts } from "./collisions-texts";
import { DoorMergeOffer } from "./door-merge";
import type { AreaObject } from "./generated/area-objects";
import type { Anchor, ObjectAnchors } from "./generated/object-anchors";
import type { MapSpot, ObjectRef } from "./generated/rendered-report";
import type { Texts } from "./i18n";
import { LocateButton } from "./locate";
import { MoveButtons, MovedNote } from "./move-controls";
import { useMovesTexts } from "./moves-texts";
import { CardChip, CardLine } from "./object-card";
import { hideOfferOf } from "./object-card-rules.ts";
import { ObjectConflicts } from "./object-conflicts";
import { ObjectReason, whereaboutsOf } from "./object-reason";
import { useObjectReasonTexts } from "./object-reason-texts";
import { matchKey, spotKey } from "./patch";
import { PinButton } from "./pins";
import { handNotes, togetherNotes } from "./provenance";
import { LockIcon } from "./ui/view-icons";
import { useWandTexts, WandIcon } from "./wand";
import { offersFor, splitParts } from "./wand-parts";

/** The plugins of the games themselves, whose objects quests may need. */
const GAME_PLUGIN =
  /^(skyrim|update|dawnguard|hearthfires|dragonborn|fallout4|dlc\w*|oblivion|fallout3|falloutnv)\.esm$|^cc\w*\.es[lm]$/i;

/** Whether an object belongs to the game itself rather than to a mod. */
export const isGameObject = (object: { id: ObjectRef }) => GAME_PLUGIN.test(object.id.plugin);

/** What is known of an object's ties: its own answer, or that the ties are not known and which plugins could not be read. */
export interface AnchorsLook {
  /** The object's ties; null where they are not known. */
  anchors: ObjectAnchors | null;
  /** The plugins that could not be read, when that is why the ties are not known. */
  plugins: string[];
}

/** What is known of each object's ties, asked once per place and object. */
const asked = new Map<string, Promise<AnchorsLook>>();

function anchorsOf(api: Api, place: string, object: ObjectRef): Promise<AnchorsLook> {
  const key = `${place}|${object.plugin.toLowerCase()}|${object.localId}`;
  let found = asked.get(key);
  if (found === undefined) {
    const asking: Promise<AnchorsLook> = api
      .objectAnchorsAnswer(place, [object])
      .then(readAnchorsAnswer)
      .catch(() => ANCHORS_FAILED)
      .then((read) => ({
        anchors: read.anchors === null ? null : (read.anchors[0] ?? null),
        plugins: read.plugins,
      }));
    found = asking;
    asked.set(key, asking);
    // Where the game could not be asked, it is asked again next time.
    void asking.then((answer) => {
      if (answer.anchors === null && asked.get(key) === asking) {
        asked.delete(key);
      }
    });
  }
  return found;
}

/** Why the game may rely on an object: `undefined` while asking, `null` where it cannot be told. */
export function useAnchors(
  place: string | null,
  object: ObjectRef,
): ObjectAnchors | null | undefined {
  const look = useAnchorsLook(place, object);
  return look === undefined ? undefined : (look?.anchors ?? null);
}

/**
 * Why the game may rely on an object, with why not where it cannot be told:
 * `undefined` while asking, `null`
 * with no place to ask about; otherwise the answer, whose `anchors` is
 * null where it cannot be told (with the plugins that could not be read).
 */
export function useAnchorsLook(
  place: string | null,
  object: ObjectRef,
): AnchorsLook | null | undefined {
  const { api } = useSession();
  const [found, setFound] = useState<AnchorsLook | null | undefined>(undefined);
  const { plugin, localId } = object;
  useEffect(() => {
    if (place === null) {
      setFound(null);
      return;
    }
    let outdated = false;
    setFound(undefined);
    anchorsOf(api, place, { plugin, localId }).then((result) => {
      if (!outdated) {
        setFound(result);
      }
    });
    return () => {
      outdated = true;
    };
  }, [api, place, plugin, localId]);
  return found;
}

/** One tie, in words. */
function reasonText(t: Texts, anchor: Anchor): string {
  const other = anchor.other;
  const name = other == null ? "" : (other.name ?? `${other.plugin} ${other.localId.toString(16)}`);
  const text = t.anchorKinds[anchor.kind](name, anchor.keyword ?? null);
  if (other?.state === "gone") {
    return `${text} ${t.anchorGone}`;
  }
  return other?.state === "off" ? `${text} ${t.anchorOff}` : text;
}

/** The ties of an object that count, as a short list. */
export function AnchorReasons({ anchors }: { anchors: ObjectAnchors }) {
  const { t } = useSession();
  if (anchors.reasons.length === 0) {
    return null;
  }
  return (
    <ul className="anchor-reasons" data-verdict={anchors.verdict}>
      {anchors.reasons.map((anchor) => {
        const text = reasonText(t, anchor);
        return <li key={text}>{text}</li>;
      })}
    </ul>
  );
}

/** A note where a decision that waits for a switched-off mod would hide an object. */
export function WaitingNote({ object }: { object: ObjectRef }) {
  const { lang } = useSession();
  const { decisions } = useDecisions();
  const r = useObjectReasonTexts();
  return decisions.waits(object) ? (
    <CardChip tone="warning" more={<p>{collisionsTexts[lang].hiddenWhenOn}</p>}>
      {r.waitingShort}
    </CardChip>
  ) : null;
}

/**
 * What the magic wand took along with an object (ADR 0055), hidden or shown
 * again together; with the wand off, where to raise it.
 */
export function PartsTogether({
  tools,
  place = null,
  interior = false,
}: {
  tools: PartTools;
  /** The worldspace or interior cell the view shows, for the notes of what is hidden together. */
  place?: string | null;
  interior?: boolean;
}) {
  const { lang } = useSession();
  const { decisions, setChoices } = useDecisions();
  const own = collisionsTexts[lang];
  const w = useWandTexts();
  const m = useMovesTexts();
  const { selection: group, level } = tools;
  if (level === 0 && group.length <= 1) {
    return (
      <div className="parts-together">
        <CardLine
          tone="neutral"
          icon={<WandIcon />}
          more={
            <p>
              {w.raise} {m.pickHint}
            </p>
          }
        >
          {m.picked(1)}
        </CardLine>
      </div>
    );
  }
  if (group.length <= 1) {
    return (
      <div className="parts-together">
        <CardLine tone="neutral" icon={<WandIcon />} more={<p>{w.alone}</p>}>
          {w.took(group.length, level)}
        </CardLine>
      </div>
    );
  }
  // Both ways (ADR 0055): from a hidden object the hidden parts of the
  // selection are shown again, from a visible one the visible parts are
  // hidden; a selection of both states offers both.
  const isHidden = (part: AreaObject) => decisions.isHidden(part.id);
  const split = splitParts(group, isHidden);
  const first = group[0];
  const offers = offersFor(split, first !== undefined && isHidden(first));
  return (
    <div className="parts-together">
      <p className="aside wand-took">
        {m.picked(group.length)} <LocateButton objects={group.map((part) => part.id)} />
      </p>
      {split.hidden.length > 0 && split.visible.length > 0 && (
        <p className="aside parts-hint">{w.mixed(split.hidden.length, split.visible.length)}</p>
      )}
      <span className="relief-object-buttons">
        {offers.map((offer) => (
          <button
            key={offer.direction}
            type="button"
            className={offer.primary ? "small primary" : "small"}
            onClick={() => {
              if (offer.direction === "show") {
                setChoices(decisions.show(split.hidden.map((part) => part.id)));
              } else if (first !== undefined) {
                // Each says it went with the object picked (ADR 0102).
                setChoices(
                  decisions.hide(split.hideable.map((part) => part.id)),
                  togetherNotes(
                    first.id,
                    split.hideable,
                    place === null ? null : { place, interior },
                  ),
                );
              }
            }}
          >
            {offer.direction === "show" ? own.partsShow(offer.count) : own.partsHide(offer.count)}
          </button>
        ))}
      </span>
      {group[0] !== undefined && (
        <ObjectConflicts
          objects={group.map((part) => part.id)}
          except={[group[0].id]}
          subject="parts"
        />
      )}
      {split.tied > 0 && <p className="aside parts-hint">{own.partsSomeTied(split.tied)}</p>}
    </div>
  );
}

/**
 * Hiding an object on its own, or showing it again however it was hidden,
 * after what ties it: nothing for an object the game cannot do without, a
 * warning for one it may miss. With the view's tools, what the magic
 * wand took along with it as well (ADR 0055).
 */
export function FreeObjectActions({
  object,
  place,
  tools,
  interior = false,
  against,
  conflicts: showConflicts = true,
  scanHideable,
}: {
  object: AreaObject;
  /** What the scan says of the part: false withholds hiding where the ties cannot be read. */
  scanHideable?: boolean;
  /** The worldspace or interior cell it is in. */
  place: string | null;
  tools?: PartTools;
  /** Whether `place` is an interior cell. */
  interior?: boolean;
  /** The objects of the other mods it would be moved away from. */
  against?: ObjectRef[];
  /** Whether to list the collisions it is part of; false on the card of a spot that is open itself. */
  conflicts?: boolean;
}) {
  const { t, lang } = useSession();
  const { decisions, setChoices } = useDecisions();
  const own = collisionsTexts[lang];
  const r = useObjectReasonTexts();
  const anchors = useAnchors(place, object.id);
  // Without an answer, the two flags of the placed object decide as before.
  const offer = hideOfferOf(anchors, { anchored: object.anchored, hideable: scanHideable });
  const locked = offer === "locked";
  const careful = offer === "careful";
  const hiding = decisions.hiding(object.id);
  // Why the patch hides, moves or keeps it, first; its actions in the row below,
  // always in the same places: hide or show, move, and the ⓘ at the end (ADR 0102, 0105).
  const reasonWith = (extra?: ReactNode, note?: ReactNode) => (
    <ObjectReason
      object={object.id}
      where={whereaboutsOf(object, place, interior)}
      around={tools?.layer?.area?.objects}
      extra={extra}
      note={note}
    />
  );
  // The collisions and door spots it is part of, and which hiding it decided.
  const conflicts = showConflicts ? (
    <>
      <ObjectConflicts objects={[object.id]} />
      {/* Two doors in one doorway the scan did not find (ADR 0067). */}
      <DoorMergeOffer object={object} place={place} interior={interior} anchors={anchors} />
    </>
  ) : null;
  const together =
    tools === undefined ? null : <PartsTogether tools={tools} place={place} interior={interior} />;
  // Or a little to one side instead (ADR 0060).
  const move = <MoveButtons object={object} tools={tools} against={against} />;
  const movedNote = <MovedNote object={object} />;
  // What a place where characters do something is, and who uses it (ADR 0069).
  const action = (
    <ActionPlaceInfo
      object={object}
      place={place}
      interior={interior}
      around={tools?.layer?.area?.objects}
    />
  );
  const person = <CharacterInfo object={object} area={tools?.layer?.area} />;
  if (hiding !== null) {
    return (
      <div className="relief-object-action">
        {reasonWith()}
        {action}
        {person}
        {conflicts}
        {together}
      </div>
    );
  }
  if (anchors === undefined) {
    return (
      <div className="relief-object-action">
        {reasonWith(
          <>
            {/* Held in the place of the hide button, so that nothing moves when the answer comes. */}
            <button type="button" className="small primary" disabled>
              {t.workObjectHide}
            </button>
            {move}
          </>,
        )}
        {movedNote}
        <div className="card-chips">
          <CardChip tone="neutral">{t.anchorAsking}</CardChip>
        </div>
        {action}
        {person}
        {conflicts}
        {together}
      </div>
    );
  }
  if (locked) {
    return (
      <div className="relief-object-action">
        {reasonWith(
          <>
            <button type="button" className="small primary" disabled title={r.lockedShort}>
              {t.workObjectHide}
            </button>
            {move}
          </>,
        )}
        {movedNote}
        <div className="card-chips">
          <CardChip
            tone="warning"
            icon={<LockIcon />}
            more={
              <>
                <p>{t.anchorLocked}</p>
                {anchors !== null && <AnchorReasons anchors={anchors} />}
              </>
            }
          >
            {r.lockedShort}
          </CardChip>
        </div>
        {action}
        {person}
        {conflicts}
        {together}
      </div>
    );
  }
  // Hiding it stands where showing it again stands for a hidden one.
  const hide = (
    <button
      type="button"
      className="small primary"
      onClick={() =>
        setChoices(
          decisions.hide([object.id]),
          handNotes([object], place === null ? null : { place, interior }),
        )
      }
    >
      {careful ? t.anchorHideAnyway : t.workObjectHide}
    </button>
  );
  return (
    <div className="relief-object-action">
      {reasonWith(
        <>
          {hide}
          {move}
        </>,
        <p>{own.hideHint}</p>,
      )}
      {movedNote}
      <div className="card-chips">
        {careful && anchors !== null && (
          <CardChip
            tone="warning"
            more={
              <>
                <p>{t.anchorCareful}</p>
                <AnchorReasons anchors={anchors} />
              </>
            }
          >
            {r.carefulShort}
          </CardChip>
        )}
        {isGameObject(object) && (
          <CardChip tone="warning" more={<p>{t.workObjectGame}</p>}>
            {r.gameShort}
          </CardChip>
        )}
        <WaitingNote object={object.id} />
      </div>
      {action}
      {person}
      {conflicts}
      {together}
    </div>
  );
}

/**
 * A part of a collision that the scan marked as needed by the game: why,
 * and hiding it on its own where the game can do without it.
 */
export function NeededPart({
  place,
  object,
  name,
}: {
  place: string | null;
  object: ObjectRef;
  name: string;
}) {
  const { t } = useSession();
  const { decisions, setChoices } = useDecisions();
  const anchors = useAnchors(place, object);
  const isHidden = decisions.isHidden(object);
  return (
    <div className="needed-part">
      <strong>{name}</strong>
      <LocateButton objects={[object]} />
      {anchors === undefined ? (
        <span className="aside">{t.anchorAsking}</span>
      ) : anchors === null ? null : (
        <AnchorReasons anchors={anchors} />
      )}
      {anchors != null && (anchors.verdict !== "locked" || isHidden) && (
        <button
          type="button"
          className="small"
          onClick={() =>
            isHidden
              ? setChoices(decisions.show([object]))
              : setChoices(decisions.hide([object]), {
                  [matchKey(object)]: { by: "hand", key: "" },
                })
          }
        >
          {isHidden ? t.workObjectShow : t.anchorHideAnyway}
        </button>
      )}
    </div>
  );
}

/** The spot of a collision an object is part of, if any. */
export function spotOf(spots: Map<string, MapSpot[]>, object: AreaObject): MapSpot | null {
  const key = objectKey(object.id.plugin, object.id.localId);
  for (const found of spots.values()) {
    for (const spot of found) {
      if (
        (spot.parts ?? []).some(
          (part) => objectKey(part.object.plugin, part.object.localId) === key,
        )
      ) {
        return spot;
      }
    }
  }
  return null;
}

/** On the map: decide the object's collision on the collisions' page, or hide it on its own. */
export function MapObjectActions({
  object,
  tools,
  place,
}: {
  object: AreaObject;
  tools: PartTools;
  place: string;
}) {
  const { t, spots, decideSpot } = useSession();
  const { decisions } = useDecisions();
  const spot = spotOf(spots, object);
  const key = spot === null ? null : spotKey(spot);
  // A collision still open can be pinned to solve later (ADR 0050).
  const open = spot !== null && key !== null && decisions.decisionOf(spot) === undefined;
  return (
    <>
      {spot !== null && (
        <button
          type="button"
          className="small primary relief-object-action"
          onClick={() => decideSpot(spot)}
        >
          {t.workDecideHere}
        </button>
      )}
      {open && key !== null && <PinButton keys={[key]} />}
      <FreeObjectActions object={object} tools={tools} place={place} />
    </>
  );
}
