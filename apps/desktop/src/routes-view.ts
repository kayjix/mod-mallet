// The ways characters walk between the places that matter (ADR 0106), as
// the paths mode draws them in the 3D views outside the edit target
// "Paths": lines on the ground, coloured by what they lead to, with what
// the current choices do to them. Pure, so that a script can test it
// without a view.

import type { AreaRoute, AreaRoutes, RouteStop } from "./generated/area-routes";

/** What a way leads to, for its colour. */
export type RouteStyle = "between" | "sleep" | "sit" | "work" | "other" | "patrol";

/** The styles in the order the legend lists them. */
export const ROUTE_STYLES: RouteStyle[] = ["between", "sleep", "sit", "work", "other", "patrol"];

/**
 * The colours of the ways, from the Okabe–Ito palette; patrols are dashed
 * as well, so that they differ without colour.
 */
export const ROUTE_COLOURS: Record<RouteStyle, string> = {
  between: "#f7f7f7",
  sleep: "#56b4e9",
  sit: "#f0e442",
  work: "#e69f00",
  other: "#bbbbbb",
  patrol: "#cc79a7",
};

/** The colours of what the choices do: broken in vermilion, new in bluish green. */
export const STATE_COLOURS = {
  broken: "#d55e00",
  new: "#009e73",
  before: "rgb(200 200 200 / 80%)",
  casing: "rgb(20 20 20 / 85%)",
} as const;

/** The dashes of a patrol and of a way as it was, in CSS pixels. */
const PATROL_DASH = [9, 6];
const BEFORE_DASH = [6, 5];

/** How far over the triangles the lines are drawn, in game units. */
const LIFT = 8;

/** What a way leads to, by what it joins and where it ends. */
export function routeStyle(route: AreaRoute, stops: RouteStop[]): RouteStyle {
  if (route.kind === "between") {
    return "between";
  }
  if (route.kind === "patrol") {
    return "patrol";
  }
  switch (stops[route.to]?.kind) {
    case "sleep":
      return "sleep";
    case "sit":
      return "sit";
    case "work":
      return "work";
    default:
      return "other";
  }
}

/** How many ways of each style and state there are. */
export interface RouteCounts {
  styles: Record<RouteStyle, number>;
  longer: number;
  broken: number;
  new: number;
}

/** Counts the ways of `routes` by style and by what the choices do to them. */
export function countRoutes(routes: AreaRoutes): RouteCounts {
  const counts: RouteCounts = {
    styles: { between: 0, sleep: 0, sit: 0, work: 0, other: 0, patrol: 0 },
    longer: 0,
    broken: 0,
    new: 0,
  };
  for (const route of routes.routes) {
    counts.styles[routeStyle(route, routes.stops)] += 1;
    if (route.state === "longer") {
      counts.longer += 1;
    } else if (route.state === "broken") {
      counts.broken += 1;
    } else if (route.state === "new") {
      counts.new += 1;
    }
  }
  return counts;
}

/** The ways to draw, with which style is lit and how opaque they are. */
export interface RoutesShown {
  routes: AreaRoutes;
  /** A style the legend points at: the others step back. */
  lit: RouteStyle | null;
  /** How opaque the lines are, from 0 to 1. */
  opacity: number;
  /** The badge on a way that gets longer, such as "+40 m". */
  longerBy: (metres: number) => string;
}

type Point = [number, number, number];
type ToScreen = (point: Point) => { x: number; y: number } | null;

/** The point halfway along `lines`, in game units, or null for no line. */
export function halfway(lines: Point[][]): Point | null {
  let total = 0;
  for (const line of lines) {
    for (let index = 1; index < line.length; index++) {
      total += distance(line[index - 1], line[index]);
    }
  }
  let left = total / 2;
  for (const line of lines) {
    for (let index = 1; index < line.length; index++) {
      const from = line[index - 1];
      const to = line[index];
      if (from === undefined || to === undefined) {
        continue;
      }
      const step = distance(from, to);
      if (step >= left && step > 0) {
        const share = left / step;
        return [
          from[0] + (to[0] - from[0]) * share,
          from[1] + (to[1] - from[1]) * share,
          from[2] + (to[2] - from[2]) * share,
        ];
      }
      left -= step;
    }
  }
  return lines.find((line) => line.length > 0)?.[0] ?? null;
}

function distance(a: Point | undefined, b: Point | undefined): number {
  if (a === undefined || b === undefined) {
    return 0;
  }
  return Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
}

/** Traces `lines` on the screen, broken where a point is out of sight. */
function trace(context: CanvasRenderingContext2D, toScreen: ToScreen, lines: Point[][]) {
  context.beginPath();
  for (const line of lines) {
    let started = false;
    for (const point of line) {
      const shown = toScreen(point);
      if (shown === null) {
        started = false;
        continue;
      }
      if (started) {
        context.lineTo(shown.x, shown.y);
      } else {
        context.moveTo(shown.x, shown.y);
        started = true;
      }
    }
  }
}

/** Strokes `lines` in `colour` over a dark casing, so that they read on any ground. */
function stroke(
  context: CanvasRenderingContext2D,
  toScreen: ToScreen,
  lines: Point[][],
  style: { colour: string; width: number; dash?: number[]; casing?: string; casingWidth?: number },
) {
  trace(context, toScreen, lines);
  context.setLineDash([]);
  context.strokeStyle = style.casing ?? STATE_COLOURS.casing;
  context.lineWidth = style.width + (style.casingWidth ?? 2.5);
  context.stroke();
  context.setLineDash(style.dash ?? []);
  context.strokeStyle = style.colour;
  context.lineWidth = style.width;
  context.stroke();
}

/** A small label with a dark background at `at`, such as "+40 m". */
function badge(context: CanvasRenderingContext2D, at: { x: number; y: number }, text: string) {
  context.setLineDash([]);
  context.font = "600 11px system-ui, sans-serif";
  const width = context.measureText(text).width + 10;
  context.fillStyle = STATE_COLOURS.casing;
  context.beginPath();
  context.roundRect(at.x - width / 2, at.y - 9, width, 18, 9);
  context.fill();
  context.fillStyle = "#ffffff";
  context.textAlign = "center";
  context.textBaseline = "middle";
  context.fillText(text, at.x, at.y + 0.5);
}

/** A cross at `at`, where a way breaks. */
function cross(context: CanvasRenderingContext2D, at: { x: number; y: number }) {
  context.setLineDash([]);
  context.lineCap = "round";
  for (const [colour, width] of [
    [STATE_COLOURS.casing, 7],
    [STATE_COLOURS.broken, 3.5],
  ] as const) {
    context.strokeStyle = colour;
    context.lineWidth = width;
    context.beginPath();
    context.moveTo(at.x - 6, at.y - 6);
    context.lineTo(at.x + 6, at.y + 6);
    context.moveTo(at.x + 6, at.y - 6);
    context.lineTo(at.x - 6, at.y + 6);
    context.stroke();
  }
}

/**
 * Paints the ways of `shown` over a view: those the choices leave as
 * they are first, then longer, new and broken ones on top, each marked.
 */
export function paintRoutes(
  context: CanvasRenderingContext2D,
  onScreen: ToScreen,
  shown: RoutesShown | null | undefined,
) {
  if (shown === null || shown === undefined || shown.routes.routes.length === 0) {
    return;
  }
  const { routes, lit, opacity } = shown;
  // A little over the triangles, as the paths layer draws them.
  const toScreen: ToScreen = (point) => onScreen([point[0], point[1], point[2] + LIFT]);
  context.save();
  context.lineJoin = "round";
  context.lineCap = "round";
  const order = { same: 0, longer: 1, new: 2, broken: 3 } as const;
  const sorted = [...routes.routes].sort((a, b) => order[a.state] - order[b.state]);
  for (const route of sorted) {
    const style = routeStyle(route, routes.stops);
    const faded = lit !== null && style !== lit;
    context.globalAlpha = opacity * (faded ? 0.2 : 1);
    const colour = ROUTE_COLOURS[style];
    const width = style === "between" ? 4 : 3;
    const dash = style === "patrol" ? PATROL_DASH : undefined;
    const before = route.lines as Point[][];
    const after = (route.after ?? []) as Point[][];
    switch (route.state) {
      case "same":
        stroke(context, toScreen, before, { colour, width, dash });
        break;
      case "longer": {
        stroke(context, toScreen, before, {
          colour: STATE_COLOURS.before,
          width: 2,
          dash: BEFORE_DASH,
          casingWidth: 2,
        });
        stroke(context, toScreen, after, { colour, width, dash });
        const middle = halfway(after);
        const at = middle === null ? null : toScreen(middle);
        if (at !== null && !faded) {
          badge(context, at, shown.longerBy((route.afterMetres ?? route.metres) - route.metres));
        }
        break;
      }
      case "new":
        stroke(context, toScreen, after, {
          colour,
          width,
          dash,
          casing: STATE_COLOURS.new,
          casingWidth: 5,
        });
        break;
      case "broken": {
        stroke(context, toScreen, before, {
          colour: STATE_COLOURS.broken,
          width,
          dash: BEFORE_DASH,
        });
        const middle = halfway(before);
        const at = middle === null ? null : toScreen(middle);
        if (at !== null && !faded) {
          cross(context, at);
        }
        break;
      }
    }
  }
  context.restore();
}

/** The ways the choices change, the broken first, for the legend to name. */
export function changedRoutes(routes: AreaRoutes): AreaRoute[] {
  const order = { broken: 0, longer: 1, new: 2, same: 3 } as const;
  return routes.routes
    .filter((route) => route.state !== "same")
    .sort((a, b) => order[a.state] - order[b.state]);
}
