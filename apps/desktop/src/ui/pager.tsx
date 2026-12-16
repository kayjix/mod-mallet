// The pager and the capped list (ADR 0121): how a long list is kept short.
// The pager turns pages of a list that is searched and picked from; the
// capped list shows the first few and a button for the rest.

import { ChevronLeft, ChevronRight } from "lucide-react";
import type { ReactNode } from "react";
import { useState } from "react";
import { useSession } from "../Actions";
import { IconButton } from "./controls";
import { capped, type PageSlice } from "./paging";
import { uiTexts } from "./ui-texts";
import "./pager.css";

/** Previous and next, and where the page lies. Nothing for a list of one page. */
export function Pager({
  slice,
  total,
  onPage,
}: {
  slice: PageSlice;
  total: number;
  onPage: (page: number) => void;
}) {
  const { lang } = useSession();
  const u = uiTexts[lang];
  if (slice.pages <= 1) {
    return null;
  }
  return (
    <nav className="pager" aria-label={u.pager}>
      <IconButton
        icon={ChevronLeft}
        label={u.previousPage}
        disabled={slice.page === 0}
        onClick={() => onPage(slice.page - 1)}
      />
      <span className="aside">{u.range(slice.start + 1, slice.end, total)}</span>
      <IconButton
        icon={ChevronRight}
        label={u.nextPage}
        disabled={slice.page >= slice.pages - 1}
        onClick={() => onPage(slice.page + 1)}
      />
    </nav>
  );
}

/**
 * A list that shows its first `size` items and a button for the rest.
 * `render` returns one `<li>` per item.
 */
export function CappedList<T>({
  items,
  size = 8,
  className,
  render,
}: {
  items: readonly T[];
  size?: number;
  className?: string;
  render: (item: T, index: number) => ReactNode;
}) {
  const { lang } = useSession();
  const u = uiTexts[lang];
  const [all, setAll] = useState(false);
  const { shown, left } = capped(items, all, size);
  return (
    <>
      <ul className={className}>{shown.map(render)}</ul>
      {(left > 0 || (all && items.length > size)) && (
        <button type="button" className="small quiet show-more" onClick={() => setAll(!all)}>
          {all ? u.showFewer : u.showMore(left)}
        </button>
      )}
    </>
  );
}
