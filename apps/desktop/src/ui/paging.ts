// Cutting a long list into pages and into "the first few" (ADR 0121): the
// arithmetic the pager and the capped list share, apart from any screen.

/** Where one page of a list lies. */
export interface PageSlice {
  /** The page shown, counted from 0 and kept inside the list. */
  page: number;
  /** How many pages there are; at least one. */
  pages: number;
  /** The index of its first item. */
  start: number;
  /** The index after its last item. */
  end: number;
}

/** The page `wanted` of `total` items cut into pages of `size`, kept inside the list. */
export function pageSlice(total: number, wanted: number, size: number): PageSlice {
  const each = Math.max(1, Math.floor(size));
  const pages = Math.max(1, Math.ceil(total / each));
  const page = Math.min(Math.max(0, Math.floor(wanted)), pages - 1);
  const start = Math.min(page * each, Math.max(0, total));
  return { page, pages, start, end: Math.min(total, start + each) };
}

/** The page of `items` that holds the item at `index`, to open a list at it. */
export function pageOfIndex(index: number, size: number): number {
  return index < 0 ? 0 : Math.floor(index / Math.max(1, Math.floor(size)));
}

/** The items to show of a list that is capped unless `all`, and how many are left out. */
export function capped<T>(
  items: readonly T[],
  all: boolean,
  size: number,
): { shown: T[]; left: number } {
  if (all || items.length <= size) {
    return { shown: [...items], left: 0 };
  }
  return { shown: items.slice(0, size), left: items.length - size };
}
