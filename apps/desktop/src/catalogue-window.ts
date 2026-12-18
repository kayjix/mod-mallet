// Which rows of a long list of fixed-height rows are on screen. The
// Assets page lists up to some 25,000 things; only the rows in view (and a
// few around them) are drawn.

/** Where each row starts, and the height of all of them. */
export interface Layout {
  /** `starts[i]` is the offset of row `i`; one longer than the rows, the last is the total. */
  starts: Float64Array;
  total: number;
}

/** The layout of rows with the given heights, one after the other. */
export function layoutOf(heights: readonly number[]): Layout {
  const starts = new Float64Array(heights.length + 1);
  let at = 0;
  for (let i = 0; i < heights.length; i += 1) {
    starts[i] = at;
    at += heights[i] ?? 0;
  }
  starts[heights.length] = at;
  return { starts, total: at };
}

/** The first row that ends below `offset`; the number of rows if none does. */
export function rowAt(layout: Layout, offset: number): number {
  const rows = layout.starts.length - 1;
  let low = 0;
  let high = rows;
  while (low < high) {
    const middle = (low + high) >> 1;
    if ((layout.starts[middle + 1] ?? 0) <= offset) {
      low = middle + 1;
    } else {
      high = middle;
    }
  }
  return low;
}

/**
 * The rows to draw for a view `height` tall scrolled to `scrollTop`: the
 * ones in view and `overscan` rows on each side. `end` is exclusive.
 */
export function visibleRows(
  layout: Layout,
  scrollTop: number,
  height: number,
  overscan: number,
): { start: number; end: number } {
  const rows = layout.starts.length - 1;
  const first = rowAt(layout, Math.max(0, scrollTop));
  const last = rowAt(layout, Math.max(0, scrollTop) + Math.max(0, height));
  return {
    start: Math.max(0, first - overscan),
    end: Math.min(rows, last + 1 + overscan),
  };
}

/**
 * Where to scroll so that row `row` is in view, or `null` if it already is.
 * A row out of view is put a little below the top.
 */
export function scrollToShow(
  layout: Layout,
  row: number,
  scrollTop: number,
  height: number,
): number | null {
  const top = layout.starts[row];
  const bottom = layout.starts[row + 1];
  if (top === undefined || bottom === undefined) {
    return null;
  }
  if (top >= scrollTop && bottom <= scrollTop + height) {
    return null;
  }
  return Math.max(0, top - Math.min(48, height / 4));
}

/** The font size the row heights were drawn for, in pixels. */
export const BASE_FONT_PX = 16;

/**
 * How much taller than drawn the rows must be for a root font size of
 * `rootPx` pixels: their text is set in rem, so a larger font would cut
 * the text of a row of fixed height. Never below 1 (the rows keep their
 * padding), never absurd, and 1 for a size that cannot be read.
 */
export function rowScale(rootPx: number): number {
  if (!Number.isFinite(rootPx) || rootPx <= 0) {
    return 1;
  }
  return Math.min(3, Math.max(1, rootPx / BASE_FONT_PX));
}

/** A drawn row height, in pixels, for the given scale (whole pixels). */
export function scaledHeight(height: number, scale: number): number {
  return Math.ceil(height * scale);
}
