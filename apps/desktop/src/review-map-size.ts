// How high the world map of Step by step may be, so that the step fits the
// window without scrolling. Pure, so that a test can run it.

/** The least and most height of the map, in pixels. */
export const MAP_HEIGHTS = { least: 320, most: 560 };

/** What the rest of the step needs below the map's top in a window: the bar, the tabs and the line under the map. */
const MAP_ROOM = 390;

/** The highest the map may be in a window of this height. */
export function mapMost(windowHeight: number): number {
  return Math.min(MAP_HEIGHTS.most, Math.max(MAP_HEIGHTS.least, windowHeight - MAP_ROOM));
}
