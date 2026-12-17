// Where the arcs of the dependency diagram lie, and which one a pointer is
// on. Pure, so that it can be tested without a canvas.

/** Space left and right of the first and last plugin, in CSS pixels. */
export const PAD = 10;

/** Half the thickness of the line the plugins sit on. */
export const AXIS = 2;

/** Where the line and the arcs sit on the canvas, for the drawing and for finding what is pointed at. */
export interface Layout {
  count: number;
  step: number;
  axis: number;
  up: number;
  down: number;
  roomUp: number;
  roomDown: number;
}

export function layoutOf(width: number, height: number, compact: boolean, count: number): Layout {
  const axis = Math.round(height * (compact ? 0.56 : 0.6));
  const up = axis - AXIS - 1;
  const down = axis + AXIS + 1;
  return {
    count,
    step: count > 1 ? (width - 2 * PAD) / (count - 1) : 0,
    axis,
    up,
    down,
    roomUp: up - 4,
    roomDown: height - down - 4,
  };
}

/** The half ellipse of the arc between two plugins: its middle on the line, its width and its height. */
export interface Shape {
  left: number;
  radius: number;
  base: number;
  tall: number;
}

export function shapeOf(layout: Layout, from: number, to: number, below: boolean): Shape {
  const left = PAD + Math.min(from, to) * layout.step;
  const right = PAD + Math.max(from, to) * layout.step;
  const radius = (right - left) / 2;
  const room = below ? layout.roomDown : layout.roomUp;
  // Short links are round, long ones flatten so that they stay inside.
  const distance = Math.abs(to - from);
  const tall = Math.max(
    2,
    Math.min(radius, room * Math.min(1, Math.sqrt(distance / Math.max(1, layout.count)) * 1.3)),
  );
  return { left, radius, base: below ? layout.down : layout.up, tall };
}

/** An arc that is drawn with emphasis: a plugin (to) needs another (from). */
export interface ArcLink {
  /** The plugin that is needed. */
  from: number;
  /** The plugin that needs it. */
  to: number;
  below: boolean;
}

/** How close, in CSS pixels, the pointer has to be to an arc to be on it. */
export const ARC_REACH = 5;

/** The arc nearest to a point of the canvas, if one is within reach. */
export function arcAt(layout: Layout, arcs: ArcLink[], x: number, y: number): number | null {
  let best: number | null = null;
  let bestDistance = ARC_REACH;
  arcs.forEach((link, index) => {
    const shape = shapeOf(layout, link.from, link.to, link.below);
    const rx = Math.max(shape.radius, 0.5);
    const dy = y - shape.base;
    // Only the half of the ellipse the arc is.
    if (link.below ? dy < -ARC_REACH : dy > ARC_REACH) {
      return;
    }
    const angle = Math.atan2(dy / shape.tall, (x - (shape.left + shape.radius)) / rx);
    const clamped = link.below
      ? Math.min(Math.max(angle, 0), Math.PI)
      : Math.max(Math.min(angle, 0), -Math.PI);
    const onX = shape.left + shape.radius + rx * Math.cos(clamped);
    const onY = shape.base + shape.tall * Math.sin(clamped);
    const distance = Math.hypot(x - onX, y - onY);
    if (distance < bestDistance) {
      bestDistance = distance;
      best = index;
    }
  });
  return best;
}
