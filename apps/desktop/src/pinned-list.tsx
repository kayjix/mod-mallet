// The pinned list (package 6): where the spots the user pinned to solve
// later are shown, so that they are found again without the filter of the
// collisions page. One list, three places: the pinned page the sidebar
// opens, the top bar's pin button and the overview's section.

import { useEffect, useMemo, useRef, useState } from "react";
import { useSession } from "./Actions";
import { InfoTip } from "./info-tip";
import { pinsOf, setPins } from "./patch";
import { type PinnedSpot, pinnedSpots } from "./pinned";
import { pinnedTexts } from "./pinned-texts";
import { PinIcon } from "./pins";
import { Badge } from "./ui/controls";
import { PageHeader } from "./ui/kit";
import "./pinned.css";

/** The pinned spots of the window, in order; `[]` without a scan. */
export function usePinned(): PinnedSpot[] {
  const { patchChoices, spots } = useSession();
  return useMemo(
    () => pinnedSpots(pinsOf(patchChoices ?? {}), [...(spots?.values() ?? [])].flat()),
    [patchChoices, spots],
  );
}

/** The pinned spots as a list, each opened with one click; `limit` shows the first few. */
export function PinnedList({ limit, onOpened }: { limit?: number; onOpened?: () => void }) {
  const { lang, decideSpot, showOnMap, openPlace, patchChoices, setPatchChoices, showPinList } =
    useSession();
  const p = pinnedTexts[lang];
  const pinned = usePinned();
  if (pinned.length === 0) {
    return <p className="aside">{p.empty}</p>;
  }
  const shown = limit === undefined ? pinned : pinned.slice(0, limit);
  return (
    <>
      <ul className="pinned-list">
        {shown.map((entry) => (
          <li key={entry.key} className="pinned-row">
            <button
              type="button"
              className="pinned-open"
              title={p.open}
              onClick={() => {
                decideSpot(entry.spot);
                onOpened?.();
              }}
            >
              <PinIcon />
              <span className="pinned-name">
                <strong>{entry.objects}</strong>
                <span className="aside">{entry.place}</span>
              </span>
            </button>
            {limit === undefined && (
              <span className="pinned-actions">
                <button type="button" className="small quiet" onClick={() => showOnMap(entry.spot)}>
                  {p.showOnMap}
                </button>
                <button
                  type="button"
                  className="small quiet"
                  onClick={() => openPlace?.(entry.spot.location)}
                >
                  {p.placeFile}
                </button>
                <button
                  type="button"
                  className="small quiet"
                  onClick={() => setPatchChoices(setPins(patchChoices, [entry.key], false))}
                >
                  {p.unpin}
                </button>
              </span>
            )}
          </li>
        ))}
      </ul>
      {limit !== undefined && pinned.length > limit && (
        <button
          type="button"
          className="small quiet"
          onClick={() => {
            showPinList?.();
            onOpened?.();
          }}
        >
          {p.more(pinned.length - limit)}
        </button>
      )}
    </>
  );
}

/** The page of pinned spots. */
export function PinnedPage() {
  const { lang } = useSession();
  const p = pinnedTexts[lang];
  const pinned = usePinned();
  return (
    <>
      <PageHeader
        status={
          <>
            <Badge>{pinned.length}</Badge>
            <InfoTip text={p.intro} />
          </>
        }
      />
      <div className="pinned-page">
        <PinnedList />
        {pinned.length === 0 && <p className="aside">{p.emptyHint}</p>}
      </div>
    </>
  );
}

/** The top bar's pin button with its count; it opens a short list. Nothing where nothing is pinned. */
export function PinnedButton() {
  const { lang } = useSession();
  const p = pinnedTexts[lang];
  const pinned = usePinned();
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) {
      return;
    }
    const close = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    const onEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setOpen(false);
      }
    };
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", onEscape);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", onEscape);
    };
  }, [open]);
  if (pinned.length === 0) {
    return null;
  }
  return (
    <div className="pinned-menu" ref={root}>
      <button
        type="button"
        className="pinned-button"
        aria-expanded={open}
        title={p.title}
        onClick={() => setOpen(!open)}
      >
        <PinIcon />
        {p.button(pinned.length)}
      </button>
      {open && (
        <div className="pinned-pop" role="dialog" aria-label={p.title}>
          <h3>{p.title}</h3>
          <PinnedList limit={8} onOpened={() => setOpen(false)} />
        </div>
      )}
    </div>
  );
}

/** The overview's section of pinned spots; nothing where none is pinned. */
export function PinnedSection() {
  const { lang } = useSession();
  const p = pinnedTexts[lang];
  const pinned = usePinned();
  if (pinned.length === 0) {
    return null;
  }
  return (
    <section className="panel pinned-section" aria-label={p.overview}>
      <h3>
        {p.overview} <Badge>{pinned.length}</Badge>
      </h3>
      <PinnedList limit={5} />
    </section>
  );
}
