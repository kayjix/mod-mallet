// Putting one object of the game back as the game had it (ADR 0117), from
// the card of an object picked in a 3D view.
//
// A tower a mod changed often carries cabinets and plates of that mod, and
// stands among the mod's other changes. Bringing back only the tower leaves
// them floating; bringing back the whole place takes too much. So the
// magic wand picks by structure while this is open: the object alone, with
// what of its mod stands on or in it, or with the mod's changes touching
// it. Shift and Ctrl clicks in the view take members in or out as usual. A
// check lists what would float or stand inside a version brought back,
// each with one click to add it. Nothing is decided until "Bring back".

import "./restore-object.css";
import { useEffect, useMemo, useState } from "react";
import { useDecisions, useSession } from "./Actions";
import type { AreaLayer, PlacedBox } from "./area-layer";
import { GameIcon } from "./game-icon";
import { isGamePlugin } from "./game-plugins";
import type { AreaObject } from "./generated/area-objects";
import type { ObjectRef } from "./generated/rendered-report";
import { InfoTip } from "./info-tip";
import { locate } from "./locate";
import { CardChip, modelFile } from "./object-card";
import { chooseObject, matchKey } from "./patch";
import {
  choiceOfLevel,
  entryOf,
  gistOf,
  modOfPlugin,
  RESTORE_CHOICES,
  type RestoreEntry,
  touchedEntries,
} from "./restore-card";
import { useRestoreTexts } from "./restore-texts";
import { type Restore, restoresOf, withRestores } from "./restores";
import type { PickHow } from "./selection";
import { Disclosure } from "./ui/disclosure";
import { Notice, UndoButton } from "./ui/kit";
import { RESTORE_LEVELS } from "./wand-chain";

/** How deep a version brought back must stand in a kept object to name it, in game units (about 35 cm). */
const OVERLAP = 24;

/** How often the check asks again for models that have not arrived (400 ms apart) before it says it cannot tell. */
const BOX_TRIES = 25;

/** The version of `object` the game itself has, as a decision takes it back; null where none is known. */
export function gameRestoreOf(object: AreaObject, cell: string | null): Restore | null {
  const game = object.game;
  if (game === null || game === undefined || (game.plugin ?? "") === "") {
    return null;
  }
  const round = (values: readonly number[], by = 1) =>
    values.map((value) => Math.round(value * by)) as [number, number, number];
  return {
    from: game.plugin ?? "",
    by: object.plugin,
    name: object.name ?? modelFile(object.model),
    model: game.model ?? object.model,
    off: false,
    at: round(game.position),
    rot: round(game.rotation, 1000),
    scale: Math.round(game.scale * 1000),
    now: round(object.position),
    cell,
  };
}

/** What putting the picked objects back does to each: brought back, hidden, or left. */
export function restorePlan(
  members: readonly AreaObject[],
  cell: string | null,
): { back: { object: ObjectRef; restore: Restore; drawn: AreaObject }[]; hide: AreaObject[] } {
  const back: { object: ObjectRef; restore: Restore; drawn: AreaObject }[] = [];
  const hide: AreaObject[] = [];
  for (const member of members) {
    const restore = gameRestoreOf(member, cell);
    if (restore !== null) {
      back.push({ object: member.id, restore, drawn: member });
    } else if (!isGamePlugin(member.id.plugin)) {
      // A mod's own object on what goes back would float: it goes.
      hide.push(member);
    }
  }
  return { back, hide };
}

/** What the view gives the card for putting an object back. */
export interface RestoreView {
  layer: AreaLayer | null;
  /** What is picked, the card's object first. */
  selection: AreaObject[];
  level: number;
  setLevel: (level: number) => void;
  pick: (object: AreaObject, how: PickHow) => void;
  /** The interior cell the view shows, by its editor ID; null outside. */
  cell: string | null;
}

/**
 * The small button on the card of an object of the game a mod changed, and
 * once pressed the panel that puts it back as the game had it.
 */
export function RestoreObject({ object, view }: { object: AreaObject; view: RestoreView }) {
  const s = useRestoreTexts();
  const { decisions, setChoices } = useDecisions();
  const { patchChoices } = useSession();
  const [open, setOpen] = useState(false);
  const [after, setAfter] = useState(false);
  const [notInView, setNotInView] = useState(false);
  const [done, setDone] = useState<{
    before: typeof patchChoices;
    back: number;
    hidden: number;
  } | null>(null);
  const [levelBefore, setLevelBefore] = useState<number | null>(null);
  const { layer, selection, level, setLevel, pick, cell } = view;

  // The wand picks by structure while the panel is open.
  useEffect(() => {
    layer?.setRestoreWand(open);
    return () => layer?.setRestoreWand(false);
  }, [layer, open]);

  const plan = useMemo(() => restorePlan(selection, cell), [selection, cell]);
  // The check: what would float, and what would stand inside a version brought back.
  const [boxesKnown, setBoxesKnown] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: models arriving are counted in boxesKnown.
  const check = useMemo(() => {
    if (!open || layer === null) {
      return { floating: [], inside: [], waiting: false };
    }
    const changed = [...plan.back.map(({ drawn }) => drawn), ...plan.hide];
    const keys = new Set(selection.map((member) => matchKey(member.id)));
    const floating = layer.standingOn(changed).filter((other) => !keys.has(matchKey(other.id)));
    const boxes: PlacedBox[] = [];
    let waiting = false;
    for (const { drawn, restore } of plan.back) {
      const box = layer.boxOfModel({
        ...drawn,
        model: restore.model,
        position: restore.at,
        rotation: restore.rot.map((value) => value / 1000) as [number, number, number],
        scale: restore.scale / 1000,
      });
      if (box === null) {
        waiting = true;
      } else {
        boxes.push(box);
      }
    }
    const inside = layer.overlapping(boxes, selection, OVERLAP);
    return { floating, inside, waiting };
  }, [open, layer, plan, selection, boxesKnown]);
  // A new selection asks again from the start.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only a new plan resets the count.
  useEffect(() => {
    setBoxesKnown(0);
  }, [plan]);
  // The models of the game's versions arrive a little later; after a while the check says it cannot tell.
  const unavailable = check.waiting && boxesKnown >= BOX_TRIES;
  useEffect(() => {
    if (!check.waiting || boxesKnown >= BOX_TRIES) {
      return;
    }
    const timer = window.setTimeout(() => setBoxesKnown((count) => count + 1), 400);
    return () => window.clearTimeout(timer);
  }, [check, boxesKnown]);

  // Before and after: the game's version drawn in place of what goes back,
  // the mod's objects that go as ghosts; what is picked stays as it was.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the preview is made once per switch.
  useEffect(() => {
    if (layer === null || !open || !after) {
      return;
    }
    layer.freezeRestoreWand(selection);
    const drawn = new Map(restoresOf(decisions.choices));
    for (const { object, restore } of plan.back) {
      drawn.set(matchKey(object), { object, restore });
    }
    layer.setRestores(drawn);
    layer.setGone(plan.hide.map((member) => matchKey(member.id)));
    return () => {
      layer.freezeRestoreWand(null);
      layer.setRestores(restoresOf(decisions.choices));
      layer.setGone([]);
    };
  }, [layer, open, after]);

  if (object.game === null || object.game === undefined) {
    return null;
  }
  const already = restoresOf(decisions.choices).has(matchKey(object.id));
  if (!open) {
    return (
      <div className="restore-object">
        {done !== null && (
          <Notice
            tone="ok"
            role="status"
            row
            actions={
              <UndoButton
                onClick={() => {
                  setChoices(done.before);
                  setDone(null);
                }}
              />
            }
          >
            <p>{s.done(done.back, done.hidden)}</p>
          </Notice>
        )}
        {already ? (
          <button
            type="button"
            className="small"
            onClick={() =>
              setChoices(withRestores(decisions.choices, [{ object: object.id, restore: null }]))
            }
          >
            {s.takeBackAgain(modOfPlugin(object.plugin))}
          </button>
        ) : (
          <button
            type="button"
            className="small restore-open"
            title={s.openHint}
            onClick={() => {
              setDone(null);
              setLevelBefore(level);
              setLevel(RESTORE_LEVELS.standing);
              setOpen(true);
            }}
          >
            <GameIcon />
            {s.open}
          </button>
        )}
      </div>
    );
  }
  const close = () => {
    setAfter(false);
    setOpen(false);
    if (levelBefore !== null) {
      setLevel(levelBefore);
    }
  };
  const apply = () => {
    const before = decisions.choices;
    let next = withRestores(
      before,
      plan.back.map(({ object: id, restore }) => ({ object: id, restore })),
    );
    for (const member of plan.hide) {
      next = chooseObject(next, member.id, true);
    }
    setChoices(next);
    setDone({ before, back: plan.back.length, hidden: plan.hide.length });
    close();
  };
  const game = gameRestoreOf(object, cell);
  const gist = game === null ? null : gistOf(object, game.model);
  const touched = touchedEntries(
    plan.back.map(({ drawn }) => drawn),
    plan.hide,
  );
  const addAll = (objects: AreaObject[]) => {
    for (const one of objects) {
      pick(one, "add");
    }
  };
  const gistText =
    gist === null
      ? s.gistPlain
      : gist.kind === "swapped"
        ? s.gistSwapped(gist.game, gist.mod, gist.modName)
        : s.gistMoved(gist.game, gist.modName);
  const chosen = choiceOfLevel(level);
  const choiceText = { 2: s.choiceWith, 1: s.choiceOnly } as const;
  const choiceHint = { 2: s.choiceWithHint, 1: s.choiceOnlyHint } as const;
  return (
    <div className="restore-object" data-open="true">
      <p className="restore-head">
        <GameIcon />
        <strong>{s.title}</strong>
      </p>
      <p className="restore-gist">{gistText}</p>
      <p className="restore-count">
        <span>{s.touched(touched.count)}</span>
        <InfoTip text={`${s.clickHint} ${s.pathsTold}`} />
        <button
          type="button"
          className="small quiet"
          title={s.highlightHint}
          onClick={() => {
            const all = [...touched.back, ...touched.hide];
            setNotInView(
              !locate(
                all.map((entry) => entry.id),
                all[0]?.at,
              ),
            );
          }}
        >
          {s.highlightAll}
        </button>
        {notInView && <span className="aside">{s.notInView}</span>}
      </p>
      <fieldset className="segmented restore-levels" data-size="small" aria-label={s.levelsHint}>
        {RESTORE_CHOICES.map((at) => (
          <button
            type="button"
            key={at}
            aria-pressed={chosen === at}
            title={choiceHint[at]}
            onClick={() => setLevel(at)}
          >
            {choiceText[at]}
          </button>
        ))}
      </fieldset>
      <div className="card-chips">
        {check.floating.length > 0 && (
          <CardChip
            tone="warning"
            more={
              <p>
                {s.floatingWhy}{" "}
                <button type="button" className="small" onClick={() => addAll(check.floating)}>
                  {s.addAll}
                </button>
              </p>
            }
          >
            {s.floatingChip(check.floating.length)}
          </CardChip>
        )}
        {check.inside.length > 0 && (
          <CardChip
            tone="warning"
            more={
              <p>
                {s.insideWhy}{" "}
                <button type="button" className="small" onClick={() => addAll(check.inside)}>
                  {s.addAll}
                </button>
              </p>
            }
          >
            {s.insideChip(check.inside.length)}
          </CardChip>
        )}
        {check.waiting && (
          <CardChip tone={unavailable ? "warning" : "neutral"} more={<p>{s.unavailable}</p>}>
            {unavailable ? s.unavailableShort : s.checking}
          </CardChip>
        )}
        {!check.waiting && check.floating.length === 0 && check.inside.length === 0 && (
          <CardChip tone="ok">{s.checkedShort}</CardChip>
        )}
      </div>
      <Disclosure title={s.details} hint={s.touched(touched.count)} className="restore-details">
        <EntryGroup title={s.groupBack} entries={touched.back} />
        <EntryGroup title={s.groupHidden} entries={touched.hide} />
        <EntryGroup
          title={s.groupFloating}
          entries={check.floating.map(entryOf)}
          onAdd={() => addAll(check.floating)}
        />
        <EntryGroup
          title={s.groupInside}
          entries={check.inside.map(entryOf)}
          onAdd={() => addAll(check.inside)}
        />
      </Disclosure>
      <div className="restore-actions">
        <button
          type="button"
          className="small quiet"
          aria-pressed={after}
          title={s.after}
          onClick={() => setAfter(!after)}
        >
          {s.preview}
        </button>
        <span className="spacer" />
        <button type="button" className="small" onClick={close}>
          {s.cancel}
        </button>
        <button
          type="button"
          className="small primary"
          disabled={plan.back.length === 0}
          onClick={apply}
        >
          {s.apply}
        </button>
      </div>
    </div>
  );
}

/** How many entries of a group the details list before they say how many more there are. */
const LISTED = 40;

/** One group of the details: each object a button that lights it in the view. */
function EntryGroup({
  title,
  entries,
  onAdd,
}: {
  title: string;
  entries: RestoreEntry[];
  onAdd?: () => void;
}) {
  const s = useRestoreTexts();
  if (entries.length === 0) {
    return null;
  }
  return (
    <div className="restore-group">
      <p className="restore-group-title">
        <strong>
          {title} ({entries.length})
        </strong>
        {onAdd !== undefined && (
          <button type="button" className="small quiet" onClick={onAdd}>
            {s.addAll}
          </button>
        )}
      </p>
      <ul>
        {entries.slice(0, LISTED).map((entry) => (
          <li key={`${entry.id.plugin}|${entry.id.localId}`}>
            <button
              type="button"
              className="restore-entry"
              title={s.entryHint}
              onClick={() => locate([entry.id], entry.at)}
            >
              <span className="restore-entry-name">{entry.name}</span>
              <span className="aside">{entry.mod}</span>
            </button>
          </li>
        ))}
      </ul>
      {entries.length > LISTED && <p className="aside">{s.more(entries.length - LISTED)}</p>}
    </div>
  );
}
