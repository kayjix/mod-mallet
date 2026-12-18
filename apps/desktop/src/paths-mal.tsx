// Mal on the cards of the page of paths: where the engine finds something
// it could repair at a place (paths buried in the ground, or paths a later
// mod pushed out for no good reason), Mal says so in one sentence on the
// card, and the user answers with "Do it", "Another way" (only where there
// is one) or "Don't ask here again". Ignoring the bubble is the no. Never a
// banner, never over the view of the place: the bubble sits in the card, in
// the list.
//
// "Show me" draws what Mal would change in the view of the place (then
// "Hide" takes it away); "another way" goes up Mal's ladder to the next way
// and never offers one turned down at this place again; "don't ask here
// again" keeps Mal quiet there for good.

import { useEffect, useId, useMemo, useRef, useState } from "react";
import { useDecisions, useSession } from "./Actions";
import type { Api } from "./api";
import type { PathStack } from "./generated/rendered-report";
import type { WorldCheck } from "./generated/world-check";
import type { PathLocation } from "./generated/world-module";
import { InfoTip } from "./info-tip";
import { Hammer } from "./Mallet";
import { choiceOfRung, hasAnotherRung, nextRung, type Rung, rungsOf } from "./mal-ladder";
import {
  acceptanceStale,
  changedSince,
  counts,
  isSilent,
  mayPropose,
  rejectedOf,
  useMalMemory,
  withAcceptance,
  withEnabled,
  withoutRejections,
  withoutSilence,
  withRejected,
  withSilence,
} from "./mal-paths";
import { usePathsMalTexts } from "./paths-mal-texts";
import { pathsWorldTexts } from "./paths-world-texts";
import { Segmented, UndoButton } from "./ui/kit";
import { keptWorldChoice, placeKeyOf, withWorldChoice } from "./world-choice";
import { type WorldDrawn, worldDrawn } from "./world-drawn";
import "./paths-mal.css";

/** The small mallet of Mal's bubble. */
export function MalMark() {
  const clip = useId();
  return (
    <svg viewBox="0 0 512 512" aria-hidden="true" className="mal-mark">
      <defs>
        <clipPath id={clip}>
          <path d="M -122,-56 H 122 A 170 170 0 0 1 122,56 H -122 A 170 170 0 0 1 -122,-56 Z" />
        </clipPath>
      </defs>
      <Hammer clip={clip} />
    </svg>
  );
}

/** What the checks of this scan read, by place, so that opening a card twice reads once. */
const checks = new WeakMap<object, Map<string, Promise<WorldCheck | null>>>();

/** The check of a place, read once per `scope` (a report) and place. */
export function checkOf(
  api: Api,
  scope: object,
  location: PathLocation,
  stacks: PathStack[],
): Promise<WorldCheck | null> {
  let known = checks.get(scope);
  if (known === undefined) {
    known = new Map();
    checks.set(scope, known);
  }
  const key = placeKeyOf(location);
  let found = known.get(key);
  if (found === undefined) {
    found = api.worldCheck(location, stacks).catch(() => null);
    known.set(key, found);
  }
  return found;
}

/**
 * Mal's proposal for a place, in the card that is open: nothing where Mal
 * is switched off, was told to stay away, or has nothing to offer.
 * `onPreview` is given what to draw for the way Mal tries, or null to draw
 * the place as it is.
 */
export function MalProposal({
  scope,
  location,
  stacks,
  onPreview,
}: {
  /** What the checks belong to: the report of the scan. */
  scope: object;
  location: PathLocation;
  stacks: PathStack[];
  onPreview: (drawn: WorldDrawn | null) => void;
}) {
  const { api, game, lang } = useSession();
  const { decisions, setChoices } = useDecisions();
  const t = usePathsMalTexts();
  const w = pathsWorldTexts[lang];
  const [memory, setMemory] = useMalMemory(game);
  const key = placeKeyOf(location);
  const kept = keptWorldChoice(decisions.choices, location);
  const [check, setCheck] = useState<WorldCheck | null | undefined>(undefined);
  const [tried, setTried] = useState(false);
  const [left, setLeft] = useState(false);
  // Looking only while Mal is on. A place Mal stays away from is read only to see
  // whether it changed since, for the quiet line; Mal makes no proposal there.
  const reads = memory.enabled;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new card or scan reads anew
  useEffect(() => {
    setCheck(undefined);
    setTried(false);
    setLeft(false);
    if (!reads) {
      return;
    }
    let current = true;
    void checkOf(api, scope, location, stacks).then((found) => {
      if (current) {
        setCheck(found);
      }
    });
    return () => {
      current = false;
    };
  }, [api, scope, key, reads]);

  const rungs = useMemo(() => rungsOf(check ?? null), [check]);
  const rejected =
    check === null || check === undefined ? [] : rejectedOf(memory, key, check.fingerprint);
  const rung: Rung | null = nextRung(rungs, rejected);
  const drawn = useMemo(
    () =>
      check !== null && check !== undefined && rung !== null && tried
        ? worldDrawn(check, [rung.step], w)
        : null,
    [check, rung, tried, w],
  );
  // The view follows the way Mal tries; it is drawn as it is when Mal is not trying.
  // The callback is read through a ref: one that is new on every render must not redraw in a loop.
  const preview = useRef(onPreview);
  preview.current = onPreview;
  useEffect(() => {
    preview.current(drawn);
    return () => preview.current(null);
  }, [drawn]);
  // What was accepted but was taken back in the patch, or no longer fits the place, is forgotten.
  const stale = acceptanceStale(memory, key, kept?.fingerprint ?? null, check?.fingerprint ?? null);
  useEffect(() => {
    if (stale) {
      setMemory(withoutSilence(memory, key));
    }
  }, [stale, memory, key, setMemory]);
  if (stale) {
    return null;
  }
  if (kept !== null) {
    return (
      <div className="mal-proposal" data-state="done">
        <MalMark />
        <span className="mal-says">{t.accepted}</span>
        <UndoButton
          label={t.undo}
          onClick={() => {
            setChoices(withWorldChoice(decisions.choices, location, null));
            setMemory(withoutSilence(memory, key));
          }}
        />
      </div>
    );
  }
  if (isSilent(memory, key)) {
    // "Don't ask here again": Mal stays away, and says only whether the place changed since.
    if (!memory.enabled) {
      return null;
    }
    const changed =
      check !== undefined && check !== null && changedSince(memory, key, check.fingerprint);
    return (
      <div className="mal-proposal" data-state="silent">
        <MalMark />
        <span className="mal-says">{changed ? `${t.silent} · ${t.changedSince}` : t.silent}</span>
        <UndoButton label={t.undo} onClick={() => setMemory(withoutSilence(memory, key))} />
      </div>
    );
  }
  if (
    !mayPropose(memory, key) ||
    left ||
    check === undefined ||
    check === null ||
    rungs.length === 0
  ) {
    return null;
  }
  const fingerprint = check.fingerprint;
  const hasAnother = hasAnotherRung(rungs, rejected, rung);
  const finding = rung?.finding ?? rungs[0]?.finding ?? "buried";
  const sentence = finding === "buried" ? t.buried : finding === "slits" ? t.slits : t.displaced;
  const tip =
    finding === "buried"
      ? t.buriedTip(check.buried.reduce((sum, count) => sum + count.dissolved, 0))
      : finding === "slits"
        ? t.slitsTip(check.slits?.closed ?? 0)
        : t.displacedTip(
            check.grafts.flatMap((graft) => (graft.fix.type === "graft" ? [graft.fix.loser] : [])),
          );
  const notHere = (
    <button
      type="button"
      className="small quiet"
      title={t.notHereHint}
      onClick={() => {
        setMemory(withSilence(memory, key, fingerprint));
        onPreview(null);
      }}
    >
      {t.notHere}
    </button>
  );
  return (
    <section className="mal-proposal" aria-label={t.label} data-state={tried ? "tried" : "offer"}>
      <MalMark />
      <div className="mal-bubble">
        {rung === null ? (
          <p className="mal-says">{t.noIdeas}</p>
        ) : (
          <p className="mal-says">
            {sentence} <InfoTip text={tip} />
          </p>
        )}
        <div className="mal-answers">
          {rung === null ? (
            <button type="button" className="small" onClick={() => setLeft(true)}>
              {t.leave}
            </button>
          ) : (
            <>
              <button
                type="button"
                className="small"
                title={tried ? t.hideHint : t.showHint}
                onClick={() => setTried(!tried)}
              >
                {tried ? t.hide : t.show}
              </button>
              <button
                type="button"
                className="small primary"
                title={t.acceptHint}
                onClick={() => {
                  setChoices(
                    withWorldChoice(decisions.choices, location, choiceOfRung(check, rung)),
                  );
                  setMemory(withAcceptance(memory, key, fingerprint));
                }}
              >
                {t.accept}
              </button>
              {hasAnother && (
                <button
                  type="button"
                  className="small"
                  title={t.anotherHint}
                  onClick={() => setMemory(withRejected(memory, key, fingerprint, rung.id))}
                >
                  {t.another}
                </button>
              )}
            </>
          )}
          {notHere}
        </div>
      </div>
    </section>
  );
}

/** The switch of the settings: whether Mal makes proposals about paths, kept per game. */
export function MalPathsSetting() {
  const { game } = useSession();
  const t = usePathsMalTexts();
  const [memory, setMemory] = useMalMemory(game);
  return (
    <Segmented
      label={t.setting}
      items={[
        { id: "on", label: t.on },
        { id: "off", label: t.off },
      ]}
      value={memory.enabled ? "on" : "off"}
      onChange={(next) => setMemory(withEnabled(memory, next === "on"))}
    />
  );
}

/** What Mal was told for this game, and the way to forget what was turned down. */
export function MalPathsMemory() {
  const { game } = useSession();
  const t = usePathsMalTexts();
  const [memory, setMemory] = useMalMemory(game);
  const found = counts(memory);
  return (
    <>
      <span className="mal-counter">{t.counter(found.silent, found.rejected)}</span>
      <button
        type="button"
        disabled={found.rejected === 0}
        onClick={() => setMemory(withoutRejections(memory))}
      >
        {t.forget}
      </button>
    </>
  );
}
