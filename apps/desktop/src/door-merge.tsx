// Merging two doors into one by hand (ADR 0067): from the object card of a
// door, pick the other door in the 3D view, see what keeping each of them
// means (the teleports of both sides, the door triangles of the paths, the
// door hidden), and keep one. The pair is kept with the settings and the
// next scan finds it as stacked doors; until then the other door is hidden
// on its own, which the scan's group then reads as its decision. Doors the
// game cannot do with one of are refused with the reason.

import { useEffect, useState } from "react";
import { useDecisions, useSession } from "./Actions";
import { errorText } from "./action-run";
import { actionTexts } from "./action-texts";
import { readAnchorsAnswer } from "./anchor-lookup";
import { doorMergeTexts } from "./door-merge-texts";
import { DoorPanel } from "./doors";
import type { AreaObject } from "./generated/area-objects";
import type { DoorPreview } from "./generated/door-preview";
import type { ObjectAnchors } from "./generated/object-anchors";
import type { DoorMerge, ObjectRef } from "./generated/rendered-report";
import { worldOrCell } from "./map-places";
import { objectHex } from "./plugin-names";
import "./doors.css";
import { matchKey, sameObject } from "./patch";
import { handNotes } from "./provenance";
import { SharedValue } from "./shared-value";
import { useShared } from "./use-shared";

/** The door a merge by hand starts from, while the user picks the other one. */
interface MergeStart {
  object: ObjectRef;
  /** Its name, to say which door the other is merged with. */
  name: string;
  /** The worldspace or interior cell it is in. */
  place: string;
}

/** The door picked first, the same in every view and card. */
const mergeStart = new SharedValue<MergeStart | null>(null);

/** Whether the ties of an object make it a door that leads somewhere. */
const leadsSomewhere = (anchors: ObjectAnchors | null | undefined) =>
  anchors?.reasons.some((reason) => reason.kind === "teleport-door") === true;

/** Whether a quest names the object, so that it must stay. */
const questDoor = (anchors: ObjectAnchors | undefined) =>
  anchors?.reasons.some((reason) => reason.kind === "quest-alias") === true;

/**
 * On the object card of a door: "Merge with another door…", then, with
 * another door picked, what merging them means.
 */
export function DoorMergeOffer({
  object,
  place,
  interior,
  anchors,
}: {
  object: AreaObject;
  place: string | null;
  interior: boolean;
  /** The object's ties, as the card asked for them. */
  anchors: ObjectAnchors | null | undefined;
}) {
  const { lang } = useSession();
  const m = doorMergeTexts[lang];
  const [start, setStart] = useShared(mergeStart);
  if (place === null) {
    return null;
  }
  const picking = start !== null && start.place === place;
  if (picking && sameObject(start.object, object.id)) {
    return (
      <p className="door-merge-pick aside">
        {m.pickOther}{" "}
        <button type="button" className="small quiet" onClick={() => setStart(null)}>
          {m.cancel}
        </button>
      </p>
    );
  }
  if (picking) {
    return (
      <MergePreview
        first={start}
        second={object}
        place={place}
        interior={interior}
        onDone={() => setStart(null)}
      />
    );
  }
  if (!leadsSomewhere(anchors)) {
    return null;
  }
  return (
    <button
      type="button"
      className="small quiet door-merge-start"
      title={m.startHint}
      onClick={() => setStart({ object: object.id, name: nameOf(object), place })}
    >
      {m.start}
    </button>
  );
}

const nameOf = (object: AreaObject) => object.name ?? object.model.split(/[\\/]/).pop() ?? "";

/** What merging the door picked first with `second` means, and keeping one of them. */
function MergePreview({
  first,
  second,
  place,
  interior,
  onDone,
}: {
  first: MergeStart;
  second: AreaObject;
  place: string;
  interior: boolean;
  onDone: () => void;
}) {
  const { lang, api, rescan } = useSession();
  const m = doorMergeTexts[lang];
  const { decisions, setChoices } = useDecisions();
  const [preview, setPreview] = useState<DoorPreview | null | undefined>(undefined);
  const [anchors, setAnchors] = useState<Map<string, ObjectAnchors>>(new Map());
  const [anchorsUnknown, setAnchorsUnknown] = useState<string[] | null>(null);
  const [refusedPlan, setRefusedPlan] = useState<string | null>(null);
  const a = first.object;
  const b = second.id;
  // biome-ignore lint/correctness/useExhaustiveDependencies: the doors are compared by their keys.
  useEffect(() => {
    let outdated = false;
    setPreview(undefined);
    api
      .doorMerge(a, b)
      .then(async (found) => {
        if (outdated) {
          return;
        }
        setPreview(found);
        // Which of the doors quests name, so that they are not hidden.
        const doors = found?.spot?.doors?.doors.map((door) => door.object) ?? [];
        const read =
          doors.length === 0
            ? { anchors: [] as ObjectAnchors[], plugins: [] as string[] }
            : readAnchorsAnswer(await api.objectAnchorsAnswer(place, doors));
        if (!outdated) {
          // Where the ties are not known, no door is merged: a quest may name one.
          setAnchorsUnknown(read.anchors === null ? read.plugins : null);
          setAnchors(new Map((read.anchors ?? []).map((tie) => [matchKey(tie.object), tie])));
        }
      })
      .catch(() => {
        if (!outdated) {
          setPreview(null);
        }
      });
    return () => {
      outdated = true;
    };
  }, [api, matchKey(a), matchKey(b), place]);

  const head = (
    <p className="door-merge-head">
      <strong>{m.heading(first.name, nameOf(second))}</strong>{" "}
      <button type="button" className="small quiet" onClick={onDone}>
        {m.cancel}
      </button>
    </p>
  );
  if (preview === undefined) {
    return (
      <div className="door-merge">
        {head}
        <p className="aside">{m.asking}</p>
      </div>
    );
  }
  if (preview === null) {
    return (
      <div className="door-merge">
        {head}
        <p className="door-apart">{m.noScan}</p>
      </div>
    );
  }
  const spot = preview.spot ?? null;
  const group = spot?.doors ?? null;
  if (preview.refused != null || spot === null || group === null) {
    return (
      <div className="door-merge">
        {head}
        <p className="door-apart door-lost">{m.refused[preview.refused ?? "missing"]}</p>
      </div>
    );
  }
  const keep = async (plan: DoorMerge) => {
    if (anchorsUnknown !== null) {
      const said = actionTexts[lang].unknown;
      setRefusedPlan(
        anchorsUnknown.length === 0
          ? said.ties
          : `${said.ties} ${said.unreadable(anchorsUnknown.join(", "))}`,
      );
      return;
    }
    const quest = plan.hide.find((door) => questDoor(anchors.get(matchKey(door))));
    if (quest !== undefined) {
      setRefusedPlan(m.questDoor(`${quest.plugin} ${objectHex(quest)}`));
      return;
    }
    setRefusedPlan(null);
    try {
      await api.setDoorMerge(a, b, true);
    } catch (error: unknown) {
      // Nothing was stored, so nothing is hidden and nothing is scanned again.
      setRefusedPlan(actionTexts[lang].failed(errorText(error)));
      return;
    }
    // Until the next scan groups them, the others are hidden on their own:
    // the group then reads that as keeping this door, with its plan.
    const shown = decisions.whatIf(decisions.show([plan.keep]));
    const placed = plan.hide.map((door) => ({
      id: door,
      position: group.doors.find((each) => sameObject(each.object, door))?.position ?? [0, 0, 0],
    }));
    setChoices(shown.hide(plan.hide), handNotes(placed, { place, interior }));
    onDone();
    rescan();
  };
  const location = spot.location;
  return (
    <div className="door-merge">
      {head}
      <p className="aside">{m.explain}</p>
      {refusedPlan !== null && <p className="door-apart door-lost">{refusedPlan}</p>}
      <DoorPanel
        group={{ ...group, byHand: false }}
        hidden={() => false}
        keptAll={false}
        onMerge={(plan) => void keep(plan)}
        onKeepAll={onDone}
        place={worldOrCell(location)}
        centre={
          location.type === "interior" || spot.position == null
            ? null
            : [spot.position[0], spot.position[1]]
        }
        notesOf={(door) =>
          questDoor(anchors.get(matchKey(door.object))) ? (
            <p className="aside door-lost">{m.questShort}</p>
          ) : null
        }
      />
    </div>
  );
}

/** A record's number in its plugin, as xEdit shows it without the load order's byte. */
