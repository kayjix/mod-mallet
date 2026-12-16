// What Mal the Rubber Mallet says besides the favourites it learned
// (ADR 0107): short nudges about what is still open, a way to hide Mal,
// and the switch in the settings. The mallet and its panel live in
// `preference-offer.tsx`; this file holds what the panel shows for the
// open items, and reads them from the report and the decisions.

import { useEffect, useMemo, useRef, useState } from "react";
import { useSession } from "./Actions";
import type { RenderedReport } from "./generated/rendered-report";
import { initialLive } from "./i18n";
import { MAL_MODES, type MalMode, setMalMode, useMalMode } from "./mal-mode";
import { type MalTexts, useMalTexts } from "./mal-texts";
import { itemKey, type OpenItem, openItemsOf, shownOf, sizeOf } from "./open-items";
import { pairsOf } from "./patch";
import { installedObjectsOf, stateOf } from "./patch-book";
import { Segmented } from "./ui/kit";
import "./mal.css";

/** How often the window looks whether the setup changed, in milliseconds. */
const WATCH_EVERY = 10_000;

/**
 * Whether the setup changed since the report was made, for those who
 * switched live scanning off: with it on, the window scans by itself and
 * has nothing to advise.
 */
function useSetupChanged(report: RenderedReport | null): boolean {
  const { api } = useSession();
  const [changed, setChanged] = useState(false);
  const baseline = useRef<string | null>(null);
  const askedAtStart = useRef(false);
  useEffect(() => {
    setChanged(false);
    baseline.current = null;
    let outdated = false;
    api
      .setupFingerprint()
      .then((found) => {
        if (!outdated) {
          baseline.current = found;
        }
      })
      .catch(() => {});
    // A report the window opened with is from before a change made while
    // the app was closed: its time tells. Later reports are fresh.
    if (report !== null && !askedAtStart.current && !initialLive()) {
      askedAtStart.current = true;
      api
        .setupChangedSince(report.scannedAt)
        .then((changedSince) => {
          if (!outdated && changedSince) {
            setChanged(true);
          }
        })
        .catch(() => {});
    }
    const timer = window.setInterval(async () => {
      if (document.hidden || baseline.current === null || initialLive()) {
        return;
      }
      const now = await api.setupFingerprint().catch(() => null);
      if (!outdated && now !== null && now !== baseline.current) {
        setChanged(true);
      }
    }, WATCH_EVERY);
    return () => {
      outdated = true;
      window.clearInterval(timer);
    };
  }, [api, report]);
  return changed;
}

/** What is open, and what the user put aside for now. */
export interface Nudges {
  /** The few things Mal names now. */
  shown: OpenItem[];
  /** Puts one aside until it gets bigger or the window starts again. */
  putAside: (item: OpenItem) => void;
}

/** The open items of the report and the decisions, without those put aside. */
export function useNudges(report: RenderedReport | null): Nudges {
  const { book, patchChoices, ignored } = useSession();
  const setupChanged = useSetupChanged(report);
  const [aside, setAside] = useState<ReadonlyMap<string, number>>(new Map());
  const pairs = useMemo(() => (report === null ? [] : pairsOf(report, ignored)), [report, ignored]);
  const items = useMemo(
    () =>
      report === null
        ? []
        : openItemsOf({
            report,
            book,
            choices: patchChoices,
            ignored,
            pairs,
            stateOf: (patch) => stateOf(report, patch),
            installedObjects: (patch) => installedObjectsOf(report, patch),
            setupChanged,
          }),
    [report, book, patchChoices, ignored, pairs, setupChanged],
  );
  const shown = useMemo(() => shownOf(items, aside), [items, aside]);
  return {
    shown,
    putAside: (item) => setAside(new Map([...aside, [itemKey(item), sizeOf(item)]])),
  };
}

/** One nudge in a sentence, with the way to it and a way to put it aside. */
function sentenceOf(item: OpenItem, m: MalTexts): string {
  switch (item.kind) {
    case "paths":
      return m.paths(item.places);
    case "patch":
      return item.state === "not-installed"
        ? m.patchNew(item.name, item.patches)
        : m.patchBehind(item.name, item.missing, item.patches);
    case "rescan":
      return m.rescan;
  }
}

/** The things Mal names, one sentence each, never blocking. */
export function MalNudges({
  nudges,
  onGo,
}: {
  nudges: Nudges;
  /** Called before a nudge's own way is taken, so that the panel can fold away. */
  onGo: () => void;
}) {
  const session = useSession();
  const m = useMalTexts();
  if (nudges.shown.length === 0) {
    return null;
  }
  const go = (item: OpenItem) => {
    onGo();
    if (item.kind === "paths") {
      session.showPaths?.(item.at);
    } else if (item.kind === "patch") {
      session.openPatch({ patch: item.id, entry: null, label: item.name });
    } else {
      session.rescan();
    }
  };
  const label = (item: OpenItem) =>
    item.kind === "paths" ? m.pathsGo : item.kind === "patch" ? m.patchGo : m.rescanGo;
  return (
    <ul className="mal-nudges">
      {nudges.shown.map((item) => (
        <li key={itemKey(item)} className="mal-nudge" data-kind={item.kind}>
          <p>{sentenceOf(item, m)}</p>
          <span className="mal-nudge-actions">
            {(item.kind !== "paths" || session.showPaths !== undefined) && (
              <button type="button" className="small" onClick={() => go(item)}>
                {label(item)}
              </button>
            )}
            <button type="button" className="small quiet" onClick={() => nudges.putAside(item)}>
              {m.later}
            </button>
          </span>
        </li>
      ))}
    </ul>
  );
}

/** The question behind "Hide Mal…": only with something to say, or not at all. */
export function MalHide({ onDone }: { onDone: () => void }) {
  const m = useMalTexts();
  const choose = (mode: MalMode) => {
    setMalMode(mode);
    onDone();
  };
  return (
    <section className="mal-hide" aria-labelledby="mal-hide-title">
      <strong id="mal-hide-title">{m.hideTitle}</strong>
      <button type="button" className="small" onClick={() => choose("needed")}>
        {m.hideNeeded}
      </button>
      <button type="button" className="small" onClick={() => choose("hidden")}>
        {m.hideAll}
      </button>
      <button type="button" className="small quiet" onClick={onDone}>
        {m.hideCancel}
      </button>
      <p className="aside">{m.hideNote}</p>
    </section>
  );
}

/** The switch of the settings: how present Mal is. */
export function MalSetting() {
  const m = useMalTexts();
  const mode = useMalMode();
  return (
    <Segmented
      label={m.setting}
      items={MAL_MODES.map((id) => ({ id, label: m.mode[id] }))}
      value={mode}
      onChange={setMalMode}
    />
  );
}
