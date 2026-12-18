// A long list of rows of fixed heights that draws only the rows in view
// (see `catalogue-window.ts`), so that 25,000 things scroll smoothly.

import { type ReactNode, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { layoutOf, rowScale, scrollToShow, visibleRows } from "./catalogue-window";

/** How many rows are drawn above and below what is in view. */
const OVERSCAN = 6;

export interface WindowRow {
  /** Stable identity of the row. */
  key: string;
  /** Height in pixels; the row's style must give it exactly this height. */
  height: number;
}

export function WindowedList({
  rows,
  render,
  focusKey = null,
  resetKey,
  className,
}: {
  rows: readonly WindowRow[];
  /** The content of the row at an index (an element for the list's `li`). */
  render: (index: number) => ReactNode;
  /** The row to bring into view when this changes. */
  focusKey?: string | null;
  /** When this changes (another tab, arrangement, filter or search), the list starts at the top again. */
  resetKey?: string;
  className?: string;
}) {
  const scroller = useRef<HTMLDivElement>(null);
  const [view, setView] = useState({ top: 0, height: 600 });
  const layout = useMemo(() => layoutOf(rows.map((row) => row.height)), [rows]);

  // The size of the visible part follows the window.
  useLayoutEffect(() => {
    const element = scroller.current;
    if (element === null) {
      return;
    }
    const measure = () =>
      setView((now) =>
        now.height === element.clientHeight && now.top === element.scrollTop
          ? now
          : { top: element.scrollTop, height: element.clientHeight },
      );
    measure();
    if (typeof ResizeObserver === "undefined") {
      return;
    }
    const watcher = new ResizeObserver(measure);
    watcher.observe(element);
    return () => watcher.disconnect();
  }, []);

  // The thing looked at is brought into view when it changes.
  const latest = useRef({ rows, layout, view });
  latest.current = { rows, layout, view };
  useEffect(() => {
    const element = scroller.current;
    if (element === null || focusKey === null) {
      return;
    }
    const { rows: now, layout: placed, view: seen } = latest.current;
    const row = now.findIndex((candidate) => candidate.key === focusKey);
    const target = row < 0 ? null : scrollToShow(placed, row, element.scrollTop, seen.height);
    if (target !== null) {
      element.scrollTop = target;
    }
  }, [focusKey]);

  // Another list of things starts at the top, not part-way down.
  const firstReset = useRef(true);
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs when the key changes only
  useLayoutEffect(() => {
    if (firstReset.current) {
      firstReset.current = false;
      return;
    }
    const element = scroller.current;
    if (element !== null) {
      element.scrollTop = 0;
      setView((now) => (now.top === 0 ? now : { ...now, top: 0 }));
    }
  }, [resetKey]);

  // A list that got shorter cannot stay scrolled past its end.
  useEffect(() => {
    const element = scroller.current;
    if (element !== null && element.scrollTop > Math.max(0, layout.total - element.clientHeight)) {
      element.scrollTop = Math.max(0, layout.total - element.clientHeight);
    }
  }, [layout]);

  const { start, end } = visibleRows(layout, view.top, view.height, OVERSCAN);
  const before = layout.starts[start] ?? 0;
  const after = layout.total - (layout.starts[end] ?? layout.total);
  const shown: ReactNode[] = [];
  for (let at = start; at < end; at += 1) {
    const row = rows[at];
    if (row !== undefined) {
      shown.push(
        <li key={row.key} className="catalogue-window-row" style={{ height: row.height }}>
          {render(at)}
        </li>,
      );
    }
  }
  return (
    <div
      ref={scroller}
      className={className}
      onScroll={(event) => {
        const top = event.currentTarget.scrollTop;
        setView((now) => ({ ...now, top }));
      }}
    >
      <ul className="catalogue-window" style={{ paddingTop: before, paddingBottom: after }}>
        {shown}
      </ul>
    </div>
  );
}

/** The scale for the root font size as the page has it now. */
const readScale = () =>
  rowScale(Number.parseFloat(getComputedStyle(document.documentElement).fontSize));

/**
 * How much taller the rows must be than drawn, for the root font size now
 * (`rowScale`); follows a change of the font size or of the zoom.
 */
export function useRowScale(): number {
  const [scale, setScale] = useState(readScale);
  useEffect(() => {
    const update = () => setScale(readScale());
    window.addEventListener("resize", update);
    const watcher = new MutationObserver(update);
    watcher.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["style", "class"],
    });
    return () => {
      window.removeEventListener("resize", update);
      watcher.disconnect();
    };
  }, []);
  return scale;
}
