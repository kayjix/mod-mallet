// Moving placed objects a little instead of hiding them (ADR 0060): in
// the object card of the 3D views, where an object stands moved and the way
// into the view's move mode, which moves everything picked together
// (ADR 0094, `move-mode.tsx`); the checks a move is shown with (the
// collision redone where the move puts it, what ties an object to its
// place, whether characters walk on it); a line in the collisions' spot
// panel; and the plugin of moves on the patch page.

import { useEffect, useMemo, useState } from "react";
import { ActionResult, useAction, useDecisions, useSession } from "./Actions";
import type { Api } from "./api";
import { type AreaLayer, isNature, overlapDepth, ownerOf, type PartTools } from "./area-layer";
import { objectMoves } from "./carried-paths";
import { doorTexts } from "./door-texts";
import { withDoorMoves } from "./doors";
import type { AreaObject } from "./generated/area-objects";
import type { CreatedMoves } from "./generated/created-moves";
import type { MovedPaths } from "./generated/moved-paths";
import type { ObjectAnchors } from "./generated/object-anchors";
import type { ObjectRef, SpotPart } from "./generated/rendered-report";
import { CM_PER_UNIT, type Move, moveOf, movesOf, objectMovesOf, withMoves } from "./moves";
import { useMovesTexts } from "./moves-texts";
import { AnchorReasons } from "./object-actions";
import { keyOf, matchKey, type PatchChoices } from "./patch";
import { SharedValue } from "./shared-value";
import { Note } from "./spot-notes";
import { spotNotesTexts } from "./spot-notes-texts";
import { walkedOn } from "./walkways";
import "./moves.css";
import { IconValue } from "./ui/icon-badge";
import { Note as NoteBox } from "./ui/kit";
import { OverlapIcon } from "./ui/view-icons";

/** The steps a nudge can take, in game units: about 10 cm, 50 cm, 1 m and 5 m. */
export const STEPS = [7, 35, 70, 350];
/** The steps a turn can take, in degrees. */
export const TURNS = [1, 5, 15, 90];
/** The step of the move mode, the same in its panel, the ring of tools and the hint (ADR 0104). */
export const moveStep = new SharedValue<number>(STEPS[1] ?? 35);
/** How far a turn of the move mode goes, shared like {@link moveStep}. */
export const moveTurn = new SharedValue<number>(TURNS[1] ?? 5);
/** A step's length for people, rounded to ten centimetres. */
export function stepLabel(units: number): string {
  const cm = Math.round((units * CM_PER_UNIT) / 10) * 10;
  return cm >= 100 ? `${cm / 100} m` : `${cm} cm`;
}

/** How far around a moved object others are checked, in game units (about 30 m). */
const AROUND = 2048;

/** What is known of the ties of several objects, asked once per place and set. */
const asked = new Map<string, Promise<ObjectAnchors[] | null>>();

function anchorsOf(api: Api, place: string, objects: ObjectRef[]) {
  const key = `${place}|${objects.map(matchKey).sort().join(",")}`;
  let found = asked.get(key);
  if (found === undefined) {
    found = api.objectAnchors(place, objects).catch(() => null);
    asked.set(key, found);
  }
  return found;
}

/** Why the game may rely on each of `objects`: undefined while asking, null where it cannot be told. */
export function useAnchorsOf(place: string | null, objects: AreaObject[]) {
  const { api } = useSession();
  const [found, setFound] = useState<ObjectAnchors[] | null | undefined>(undefined);
  const ids = useMemo(() => objects.map((object) => object.id), [objects]);
  const key = ids.map(matchKey).join(",");
  // biome-ignore lint/correctness/useExhaustiveDependencies: the key stands for the objects.
  useEffect(() => {
    if (place === null || ids.length === 0) {
      setFound(null);
      return;
    }
    let outdated = false;
    setFound(undefined);
    anchorsOf(api, place, ids).then((result) => {
      if (!outdated) {
        setFound(result);
      }
    });
    return () => {
      outdated = true;
    };
  }, [api, place, key]);
  return found;
}

/** How many pieces of path the game uses lie on `objects`; null while asking. */
export function useWalked(place: string | null, interior: boolean, objects: AreaObject[]) {
  const { api } = useSession();
  const [pieces, setPieces] = useState<number | null>(null);
  const key = objects.map((object) => matchKey(object.id)).join(",");
  // biome-ignore lint/correctness/useExhaustiveDependencies: the key stands for the objects.
  useEffect(() => {
    const first = objects[0];
    if (place === null || first === undefined) {
      setPieces(0);
      return;
    }
    let outdated = false;
    setPieces(null);
    walkedOn(
      api,
      place,
      interior ? null : [first.position[0], first.position[1]],
      objects.map((object) => ({ id: object.id, position: object.position })),
    )
      .then((found) => {
        if (!outdated) {
          setPieces([...found.values()].reduce((sum, count) => sum + count, 0));
        }
      })
      .catch(() => setPieces(0));
    return () => {
      outdated = true;
    };
  }, [api, place, interior, key]);
  return pieces;
}

/** An object's name for people. */
const nameOf = (object: AreaObject) =>
  object.name ??
  object.model
    .split(/[\\/]/)
    .pop()
    ?.replace(/\.nif$/i, "") ??
  object.model;

/**
 * What a move does to the collision: the deepest overlap with another
 * mod's object before and after, by the models' boxes. The objects of
 * `moved` count as one group: the others are those outside it of none of
 * its mods, or those of `against` where given.
 */
function collisionAfter(
  layer: AreaLayer | null,
  moved: AreaObject[],
  choices: PatchChoices,
  against: ObjectRef[] | undefined,
): { name: string; before: number; now: number } | "nothing" | null {
  // An invisible marker has no model to collide with (ADR 0069).
  const group = moved.filter((object) => object.model !== "");
  const first = group[0];
  if (layer === null || first === undefined) {
    return null;
  }
  const inGroup = new Set(group.map((object) => matchKey(object.id)));
  const owners = new Set(group.map(ownerOf));
  const wanted = against === undefined ? null : new Set(against.map(matchKey));
  const others = layer
    .objectsNear(first.position, AROUND)
    .filter((other) =>
      wanted !== null
        ? wanted.has(matchKey(other.id)) && !inGroup.has(matchKey(other.id))
        : !inGroup.has(matchKey(other.id)) && !owners.has(ownerOf(other)) && !isNature(other.model),
    );
  let worst: { name: string; before: number; now: number } | null = null;
  for (const object of group) {
    const was = layer.boxOf(object, null);
    const is = layer.boxOf(object, moveOf(choices, object.id));
    if (was === null || is === null) {
      continue;
    }
    for (const other of others) {
      const box = layer.boxOf(other, moveOf(choices, other.id));
      if (box === null) {
        continue;
      }
      const before = overlapDepth(was, box);
      const now = overlapDepth(is, box);
      if (before <= 0 && now <= 0) {
        continue;
      }
      // What overlaps now counts first, then what overlapped before.
      const rank = (found: { before: number; now: number }) =>
        found.now > 0 ? 1e9 + found.now : found.before;
      const candidate = { name: nameOf(other), before, now };
      if (worst === null || rank(candidate) > rank(worst)) {
        worst = candidate;
      }
    }
  }
  return worst ?? "nothing";
}

/** What a move of `moved` (where `choices` put them) does to what they touched: null where it cannot be told. */
export function useCollisionAfter(
  layer: AreaLayer | null,
  moved: AreaObject[],
  choices: PatchChoices,
  against: ObjectRef[] | undefined,
) {
  return useMemo(
    () => collisionAfter(layer, moved, choices, against),
    [layer, moved, choices, against],
  );
}

/** What a move does to what the objects touched, in words, with how the boxes were compared. */
export function collisionText(
  m: ReturnType<typeof useMovesTexts>,
  collision: Exclude<ReturnType<typeof collisionAfter>, null>,
): string {
  const said =
    collision === "nothing"
      ? m.touchesNothing
      : collision.now <= 0
        ? m.noLongerTouches(collision.name)
        : collision.before > 0
          ? m.stillOverlaps(collision.name, Math.round(collision.now * CM_PER_UNIT))
          : m.nowOverlaps(collision.name, Math.round(collision.now * CM_PER_UNIT));
  return `${said} ${m.boxesNote}`;
}

/**
 * What a move does to what the objects touched, as a badge (ADR 0095):
 * two boxes apart where nothing overlaps any more, into each other with
 * how deep where something still does; the words in its tooltip.
 */
export function CollisionBadge({ collision }: { collision: ReturnType<typeof collisionAfter> }) {
  const m = useMovesTexts();
  if (collision === null) {
    return null;
  }
  const clear = collision === "nothing" || collision.now <= 0;
  const label = collisionText(m, collision);
  return (
    <IconValue
      icon={<OverlapIcon apart={clear} />}
      value={
        collision === "nothing" || clear ? "" : `${Math.round(collision.now * CM_PER_UNIT)} cm`
      }
      label={label}
      tone={clear ? "ok" : "warning"}
    />
  );
}

/** The ties of objects the game may miss where they stand, as a warning. */
export function AnchorList({ careful }: { careful: ObjectAnchors[] }) {
  const m = useMovesTexts();
  return (
    <>
      <p className="aside relief-object-warning">{m.careful}</p>
      {careful.map((found) => (
        <AnchorReasons key={matchKey(found.object)} anchors={found} />
      ))}
    </>
  );
}

/**
 * The buttons of moving, for the actions row of a picked object's card:
 * the way into the view's move mode for everything picked (ADR 0094), and
 * putting what is picked back where its mods put it.
 */
export function MoveButtons({
  object,
  tools,
  against,
}: {
  object: AreaObject;
  tools?: PartTools;
  /** The other mod's parts at the spot looked at, checked instead of everything around. */
  against?: ObjectRef[];
}) {
  const { decisions, setChoices } = useDecisions();
  const m = useMovesTexts();
  const group = tools?.selection ?? [object];
  const moved = group.filter((part) => decisions.moveOf(part.id) !== null);
  const start = tools?.startMove;
  return (
    <>
      {start !== undefined && (
        <button
          type="button"
          className="small"
          title={`${m.moveHint} ${m.moveModeHint}`}
          onClick={() => start(against)}
        >
          {m.startMove(group.length)}
        </button>
      )}
      {moved.length > 0 && (
        <button
          type="button"
          className="small"
          onClick={() =>
            setChoices(decisions.move(moved.map((part) => ({ object: part.id, move: null }))))
          }
        >
          {m.back}
        </button>
      )}
    </>
  );
}

/** Where an object stands moved, in numbers; nothing for one that is not. */
export function MovedNote({ object }: { object: AreaObject }) {
  const { decisions } = useDecisions();
  const m = useMovesTexts();
  const own = decisions.moveOf(object.id);
  return own === null ? null : <p className="aside">{m.moved(own.dx, own.dy, own.dz, own.rz)}</p>;
}

/** Moving, as a block of its own: its buttons and where the object stands moved. */
export function MoveControls(props: Parameters<typeof MoveButtons>[0]) {
  return (
    <div className="move-controls">
      <span className="relief-object-buttons">
        <MoveButtons {...props} />
      </span>
      <MovedNote object={props.object} />
    </div>
  );
}

/** In a collision's spot panel: which of its parts are moved, and how to move one. */
export function SpotMoves({ parts }: { parts: SpotPart[] }) {
  const { patchChoices: choices, setPatchChoices, lang } = useSession();
  const m = useMovesTexts();
  const moved = parts.filter((part) => moveOf(choices, part.object) !== null);
  if (moved.length === 0) {
    return (
      <Note tone="info" summary={spotNotesTexts[lang].moveInstead} hint={m.spotHint}>
        <p className="aside move-spot">{m.spotHint}</p>
      </Note>
    );
  }
  return (
    <p className="aside move-spot" data-moved>
      {m.spotMoved(moved.length)}{" "}
      <button
        type="button"
        className="small"
        onClick={() =>
          setPatchChoices(
            withMoves(
              choices,
              moved.map((part) => ({ object: part.object, move: null })),
            ),
          )
        }
      >
        {m.back}
      </button>
    </p>
  );
}

/** On the patch page: the moved objects, and the plugin that carries them into the game. */
/**
 * The moves, and the doors that merged doors lead elsewhere. On the patch
 * page (ADR 0070) it lists those of one patch, given as `inPatch`, whose
 * archive brings them: it then writes and installs nothing of its own.
 */
export function MovesPanel({
  inPatch,
}: {
  inPatch?: { choices: PatchChoices; note: string };
} = {}) {
  const session = useSession();
  const { t, api, lang, setPatchChoices, spots } = session;
  const everything = session.patchChoices;
  const choices = inPatch?.choices ?? everything;
  const d = doorTexts[lang];
  const hex = (object: ObjectRef) => object.localId.toString(16).padStart(6, "0").toUpperCase();
  const m = useMovesTexts();
  const action = useAction();
  const moves = movesOf(choices);
  // With the doors that merged doors lead elsewhere (ADR 0067), which the
  // door decisions say.
  const all = withDoorMoves(objectMovesOf(choices), choices, spots);
  const signature = JSON.stringify(all);
  const [written, setWritten] = useState<{ result: CreatedMoves; signature: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  if (all.length === 0 && written === null) {
    return null;
  }
  const upToDate = written !== null && written.signature === signature;
  const create = async () => {
    setBusy(true);
    setError(null);
    try {
      const result = await api.createMoves({ moves: all });
      setWritten({ result, signature });
    } catch (failure: unknown) {
      setError(String(failure));
    } finally {
      setBusy(false);
    }
  };
  const reason = (refused: CreatedMoves["refused"][number]) =>
    refused.reason.type === "unknown-field"
      ? m.reasons["unknown-field"](refused.reason.field)
      : m.reasons[refused.reason.type];
  return (
    <section className="moves-panel">
      <h3>{m.title}</h3>
      <div className="patch-bar">
        <strong>{m.summary(all.length)}</strong>
        <span className="spacer" />
        {inPatch === undefined && (
          <>
            <button type="button" disabled={all.length === 0 || busy} onClick={create}>
              {busy ? m.creating : m.create}
            </button>
            <button
              type="button"
              className="primary"
              disabled={!upToDate || action.busy || (written?.result.moved ?? 0) === 0}
              title={m.installHint}
              onClick={() => action.run({ type: "move-objects", moves: { moves: all } })}
            >
              {m.install}
            </button>
          </>
        )}
        <button
          type="button"
          disabled={moves.size === 0}
          onClick={() =>
            setPatchChoices(
              withMoves(
                everything,
                [...moves.values()].map(({ object }) => ({ object, move: null })),
              ),
            )
          }
        >
          {m.putAllBack}
        </button>
      </div>
      <ul className="moves-list">
        {all.map(({ object, offset, turn, teleport }) => (
          <li key={keyOf(object)}>
            <span>
              {object.plugin}{" "}
              <code>{object.localId.toString(16).padStart(6, "0").toUpperCase()}</code>
            </span>{" "}
            <span className="aside">
              {offset.every((value) => value === 0) && turn % 360 === 0
                ? ""
                : m.moved(offset[0], offset[1], offset[2], turn)}
              {teleport ? ` ${d.ledTo(`${teleport.door.plugin} ${hex(teleport.door)}`)}` : ""}
            </span>
          </li>
        ))}
      </ul>
      {written !== null && (
        <div className={upToDate ? "patch-file" : "patch-file stale"}>
          {written.result.moved === 0 ? (
            <span>{m.nothingWritten}</span>
          ) : (
            <span>
              {upToDate
                ? m.written(written.result.moved, written.result.masters.join(", "))
                : m.outdated}{" "}
              {upToDate && written.result.light && m.writtenLight}{" "}
              {upToDate && <code>{written.result.path}</code>}
            </span>
          )}
          <button type="button" onClick={() => api.openFolder("patches")}>
            {t.openFolder}
          </button>
        </div>
      )}
      {written !== null && written.result.refused.length > 0 && (
        <div className="moves-refused">
          <p>{m.refusedTitle(written.result.refused.length)}</p>
          <ul>
            {written.result.refused.map((refused) => (
              <li key={keyOf(refused.object)}>
                {refused.object.plugin}{" "}
                <code>{refused.object.localId.toString(16).padStart(6, "0").toUpperCase()}</code>:{" "}
                {reason(refused)}
              </li>
            ))}
          </ul>
        </div>
      )}
      {error !== null && (
        <NoteBox tone="danger" role="alert">
          <p>{error}</p>
        </NoteBox>
      )}
      <ActionResult state={action} />
      {inPatch !== undefined && <p className="aside">{inPatch.note}</p>}
      <p className="aside">{m.limits}</p>
    </section>
  );
}

/** How long a move must rest before the engine is asked about its paths, in milliseconds. */
const REST_MS = 600;

/**
 * What `changes` do to the paths in `place` (a worldspace, or an interior
 * cell when `interior`): undefined while asking or while nothing moves,
 * null where it cannot be told.
 */
export function useCarriedPaths(
  place: string | null,
  interior: boolean,
  changes: { object: ObjectRef; move: Move }[],
): MovedPaths | null | undefined {
  const { api } = useSession();
  const moves = objectMoves(changes);
  const key = JSON.stringify(moves);
  const [found, setFound] = useState<{ key: string; paths: MovedPaths | null } | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the key stands for the moves.
  useEffect(() => {
    const first = moves[0];
    if (place === null || first === undefined) {
      return;
    }
    let outdated = false;
    const timer = setTimeout(() => {
      const [x, y] = interior ? [null, null] : [first.from[0], first.from[1]];
      api
        .movedWalkways(place, x, y, moves, [])
        .then((paths) => {
          if (!outdated) {
            setFound({ key, paths });
          }
        })
        .catch(() => {
          if (!outdated) {
            setFound({ key, paths: null });
          }
        });
    }, REST_MS);
    return () => {
      outdated = true;
      clearTimeout(timer);
    };
  }, [api, place, interior, key]);
  if (moves.length === 0 || found === null || found.key !== key) {
    return undefined;
  }
  return found.paths;
}
