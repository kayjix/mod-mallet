// Where the game's own ground may replace the coarser land: only over a
// block of cells that is whole. A cell the ground could not show (no land
// of its own, heights that could not be read) would otherwise be a hole,
// because the coarser land is left out over the whole block.

/** A cell of the land by its column and row. */
export interface LandSpot {
  x: number;
  y: number;
}

/**
 * The biggest rectangle of cells that are all there, as west, south, east
 * and north edges in cells (the east and north edges are one past the last
 * cell); null for no cells. Where every cell of the bounding box is there,
 * that is the box.
 */
export function completeRect(cells: readonly LandSpot[]): [number, number, number, number] | null {
  if (cells.length === 0) {
    return null;
  }
  const present = new Set(cells.map((cell) => `${cell.x}.${cell.y}`));
  const xs = cells.map((cell) => cell.x);
  const ys = cells.map((cell) => cell.y);
  const west = Math.min(...xs);
  const south = Math.min(...ys);
  const columns = Math.max(...xs) - west + 1;
  const rows = Math.max(...ys) - south + 1;
  let best: [number, number, number, number] = [west, south, west, south];
  let bestArea = 0;
  // How many cells in a column, counting up from the row being looked at.
  const heights = new Array<number>(columns).fill(0);
  for (let row = 0; row < rows; row += 1) {
    for (let column = 0; column < columns; column += 1) {
      const there = present.has(`${west + column}.${south + row}`);
      heights[column] = there ? (heights[column] ?? 0) + 1 : 0;
    }
    for (let from = 0; from < columns; from += 1) {
      let shortest = Number.POSITIVE_INFINITY;
      for (let to = from; to < columns; to += 1) {
        shortest = Math.min(shortest, heights[to] ?? 0);
        if (shortest === 0) {
          break;
        }
        const area = shortest * (to - from + 1);
        if (area > bestArea) {
          bestArea = area;
          best = [west + from, south + row - shortest + 1, west + to + 1, south + row + 1];
        }
      }
    }
  }
  return bestArea === 0 ? null : best;
}
