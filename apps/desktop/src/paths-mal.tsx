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
import {
  buriedCut,
  choiceOfRung,
  hasAnotherRung,
  nextRung,
  type Rung,
  rungsOf,
  rungsWithAround,
  stepsOfRung,
} from "./mal-ladder";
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
import {
  keptWorldChoice,
  pathWorldKey,
  placeKeyOf,
  readWorldChoice,
  withWorldChoice,
} from "./world-choice";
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

/**
 * The check of a place, read once per `scope` (a report) and place. A failed
 * read rejects and is not kept, so that asking again reads again.
 */
export function checkOf(
  api: Api,
  scope: object,
  location: PathLocation,
  stacks: PathStack[],
  style: "minimal" | "thorough" = "minimal",
): Promise<WorldCheck | null> {
  let known = checks.get(scope);
  if (known === undefined) {
    known = new Map();
    checks.set(scope, known);
  }
  const key = `${placeKeyOf(location)}|${style}`;
  let found = known.get(key);
  if (found === undefined) {
    const read = api.worldCheck(location, stacks, style);
    found = read;
    known.set(key, read);
    read.catch(() => {
      if (known.get(key) === read) {
        known.delete(key);
      }
    });
  }
  return found;
}

/** What lies buried in the cells around the places of this scan, read once each. */
const arounds = new WeakMap<object, Map<string, Promise<WorldCheck[]>>>();

/** The cells around a place with buried paths to cut out, read once per `scope` and place; a failed read rejects and is not kept. */
export function aroundOf(api: Api, scope: object, location: PathLocation): Promise<WorldCheck[]> {
  let known = arounds.get(scope);
  if (known === undefined) {
    known = new Map();
    arounds.set(scope, known);
  }
  const key = placeKeyOf(location);
  let found = known.get(key);
  if (found === undefined) {
    const read = api.worldBuriedAround(location);
    found = read;
    known.set(key, read);
    read.catch(() => {
      if (known.get(key) === read) {
        known.delete(key);
      }
    });
  }
  return found;
}

/** Whether a kept choice only cuts out what lies buried: what Mal keeps for a cell beside a place. */
const onlyCuts = (choice: { steps: { type: string }[] } | null) =>
  choice !== null && choice.steps.length === 1 && choice.steps[0]?.type === "dissolve";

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
  style = "minimal",
  onPreview,
}: {
  /** What the checks belong to: the report of the scan. */
  scope: object;
  location: PathLocation;
  stacks: PathStack[];
  /** The style the place was looked at in: the thorough one also offers paths laid anew. */
  style?: "minimal" | "thorough";
  onPreview: (drawn: WorldDrawn | null) => void;
}) {
  const { api, game, lang } = useSession();
  const { decisions, setChoices } = useDecisions();
  const t = usePathsMalTexts();
  const w = pathsWorldTexts[lang];
  const [memory, setMemory] = useMalMemory(game);
  const key = placeKeyOf(location);
  // Read from the text kept, so that it is the same object while nothing changes.
  const keptText = decisions.choices[pathWorldKey(location)] ?? null;
  const kept = useMemo(() => readWorldChoice(keptText), [keptText]);
  const [check, setCheck] = useState<WorldCheck | null | undefined>(undefined);
  // The cells beside the place with buried paths: the view shows them too.
  const [around, setAround] = useState<WorldCheck[] | undefined>(undefined);
  const [tried, setTried] = useState(false);
  const [left, setLeft] = useState(false);
  // Whether reading the place failed (unknown, not "nothing to offer"), and how often it was asked again.
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);
  // Looking only while Mal is on. A place Mal stays away from is read only to see
  // whether it changed since, for the quiet line; Mal makes no proposal there.
  const reads = memory.enabled;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new card or scan reads anew
  useEffect(() => {
    setCheck(undefined);
    setAround(undefined);
    setTried(false);
    setLeft(false);
    setFailed(false);
    if (!reads) {
      return;
    }
    let current = true;
    const lost = () => {
      if (current) {
        setFailed(true);
      }
    };
    checkOf(api, scope, location, stacks, style).then((found) => {
      if (current) {
        setCheck(found);
      }
    }, lost);
    aroundOf(api, scope, location).then((found) => {
      if (current) {
        setAround(found);
      }
    }, lost);
    return () => {
      current = false;
    };
  }, [api, scope, key, reads, style, attempt]);

  // The cells beside the place: those Mal's cut is kept for, and those still to cut.
  const besideKept = useMemo(
    () =>
      (around ?? []).filter((beside) =>
        onlyCuts(keptWorldChoice(decisions.choices, beside.location)),
      ),
    [around, decisions.choices],
  );
  const besideOpen = useMemo(
    () =>
      (around ?? []).filter(
        (beside) => keptWorldChoice(decisions.choices, beside.location) === null,
      ),
    [around, decisions.choices],
  );
  const rungsHere = useMemo(() => rungsOf(check ?? null), [check]);
  const rungs = useMemo(() => rungsWithAround(rungsHere, besideOpen), [rungsHere, besideOpen]);
  const rejected =
    check === null || check === undefined ? [] : rejectedOf(memory, key, check.fingerprint);
  const rung: Rung | null = nextRung(rungs, rejected);
  // Nothing of the place itself is kept, yet its cut in the cells beside it is, and nothing is left to offer.
  const doneBeside =
    kept === null && rungsHere.length === 0 && besideKept.length > 0 && besideOpen.length === 0;
  const drawn = useMemo(() => {
    if (check === null || check === undefined) {
      return null;
    }
    if (kept !== null || doneBeside) {
      // What the patch keeps stays drawn, so that "Repaired" shows what was cut and where.
      const shown = worldDrawn(check, kept?.steps ?? [], w, besideKept);
      return shown === null ? null : { ...shown, kept: true };
    }
    return rung !== null && tried
      ? worldDrawn(check, rung.elsewhere === true ? [] : stepsOfRung(rung), w, rung.around)
      : null;
  }, [check, rung, tried, w, kept, doneBeside, besideKept]);
  // The view follows the way Mal tries; it is drawn as it is when Mal is not trying.
  // The callback is read through a ref: one that is new on every render must not redraw in a loop.
  const preview = useRef(onPreview);
  preview.current = onPreview;
  useEffect(() => {
    preview.current(drawn);
    return () => preview.current(null);
  }, [drawn]);
  // What was accepted but was taken back in the patch, or no longer fits the place, is forgotten.
  const stale = acceptanceStale(
    memory,
    key,
    kept?.fingerprint ?? (doneBeside ? (check?.fingerprint ?? null) : null),
    check?.fingerprint ?? null,
  );
  useEffect(() => {
    if (stale) {
      setMemory(withoutSilence(memory, key));
    }
  }, [stale, memory, key, setMemory]);
  if (stale) {
    return null;
  }
  if (kept !== null || doneBeside) {
    return (
      <div className="mal-proposal" data-state="done">
        <MalMark />
        <span className="mal-says">{t.accepted}</span>
        <UndoButton
          label={t.undo}
          onClick={() => {
            // The cut in the cells beside the place goes with it.
            let next = withWorldChoice(decisions.choices, location, null);
            for (const beside of besideKept) {
              next = withWorldChoice(next, beside.location, null);
            }
            setChoices(next);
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
  if (reads && failed && mayPropose(memory, key) && !left) {
    return (
      <div className="mal-proposal" data-state="failed">
        <MalMark />
        <span className="mal-says">{t.failed}</span>
        <button type="button" className="small" onClick={() => setAttempt(attempt + 1)}>
          {t.retry}
        </button>
      </div>
    );
  }
  if (
    !mayPropose(memory, key) ||
    left ||
    check === undefined ||
    check === null ||
    around === undefined ||
    rungs.length === 0
  ) {
    return null;
  }
  const fingerprint = check.fingerprint;
  const hasAnother = hasAnotherRung(rungs, rejected, rung);
  const finding = rung?.finding ?? rungs[0]?.finding ?? "buried";
  const sentence =
    finding === "buried"
      ? t.buried
      : finding === "slits"
        ? t.slits
        : finding === "relay"
          ? (rung?.extra?.length ?? 0) > 0
            ? t.relay
            : t.relayAlone
          : t.displaced;
  const tip =
    finding === "buried"
      ? t.buriedTip(buriedCut(check, rung))
      : finding === "slits"
        ? t.slitsTip(check.slits?.closed ?? 0)
        : finding === "relay"
          ? t.relayTip(
              check.relay?.check.takenOut ?? 0,
              check.relay?.check.laid ?? 0,
              check.relay?.check.lost.length ?? 0,
            )
          : t.displacedTip(
              check.grafts.flatMap((graft) =>
                graft.fix.type === "graft" ? [graft.fix.loser] : [],
              ),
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
                  let next =
                    rung.elsewhere === true
                      ? decisions.choices
                      : withWorldChoice(decisions.choices, location, choiceOfRung(check, rung));
                  // What lies buried in the cells the view shows beside the place is cut out too.
                  for (const beside of rung.around ?? []) {
                    if (beside.choice != null) {
                      next = withWorldChoice(next, beside.location, beside.choice);
                    }
                  }
                  setChoices(next);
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
