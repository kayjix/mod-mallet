// The signs of the 3D views (ADR 0095): what is picked and what goes along
// (objects, doors, lights, effects, markers, places where characters sit,
// lean, sleep or work), what a move changes, and the views' own tools.
// Simple strokes in the text's colour like the kit's signs (ADR 0077), so
// that a badge with a count can stand in for a line of words; the words
// are in each sign's tooltip.

import type { ReactNode } from "react";

function Sign({ children, className = "view-sign" }: { children: ReactNode; className?: string }) {
  return (
    <svg
      className={className}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

/** A house: placed objects, buildings and their parts. */
export function HouseIcon() {
  return (
    <Sign>
      <path d="M3.5 11.5 12 4l8.5 7.5" />
      <path d="M6 10v10h12V10" />
      <path d="M10 20v-5h4v5" />
    </Sign>
  );
}

/** A door in its frame. */
export function DoorIcon() {
  return (
    <Sign>
      <path d="M6 21V4.5A1.5 1.5 0 0 1 7.5 3h9A1.5 1.5 0 0 1 18 4.5V21" />
      <path d="M3 21h18" />
      <path d="M14.5 12.5v.1" />
    </Sign>
  );
}

/** A lantern: lights, braziers and candles. */
export function LightIcon() {
  return (
    <Sign>
      <path d="M12 2.5v2.5" />
      <path d="M9 5h6" />
      <path d="M8 8h8l-1 10H9z" />
      <path d="M7 21h10" />
      <path d="M12 11v4" />
    </Sign>
  );
}

/** A flame: effects such as fire and smoke, which have nothing to pick. */
export function EffectIcon() {
  return (
    <Sign>
      <path d="M12 3c1 3.5 5.5 5.5 5.5 10.5a5.5 5.5 0 0 1-11 0c0-2.7 1.6-4.4 2.7-5.4 0 2 1 3.4 2.3 3.4 0-3.2-1-5.8.5-8.5z" />
    </Sign>
  );
}

/** A pin: markers, where characters go or things appear. */
export function MarkerIcon() {
  return (
    <Sign>
      <path d="M12 21s-6.5-5.6-6.5-11a6.5 6.5 0 0 1 13 0c0 5.4-6.5 11-6.5 11z" />
      <circle cx="12" cy="10" r="2.2" />
    </Sign>
  );
}

/** A chair from the side: a place to sit. */
export function SitIcon() {
  return (
    <Sign>
      <path d="M7 3v18" />
      <path d="M7 13h10v8" />
      <path d="M7 9h7" />
    </Sign>
  );
}

/** Someone leaning against a wall. */
export function LeanIcon() {
  return (
    <Sign>
      <path d="M20 3v18" />
      <circle cx="13" cy="5" r="2" />
      <path d="M13 8.5l-1 6 3.5 6.5" />
      <path d="M12 14.5 9 21" />
      <path d="M12.8 10l4.2 3" />
    </Sign>
  );
}

/** A bed: a place to sleep. */
export function SleepIcon() {
  return (
    <Sign>
      <path d="M3 6v13" />
      <path d="M3 14h18v5" />
      <path d="M8 14v-3h8.5a3 3 0 0 1 3 3" />
      <circle cx="5.8" cy="11.5" r="1.3" />
    </Sign>
  );
}

/** A hammer: a place to work (an anvil, a woodblock, a mine). */
export function WorkIcon() {
  return (
    <Sign>
      <path d="M4 20.5 13 11.5" />
      <path d="M11.5 7l3.5-3.5 5.5 5.5-3.5 3.5z" />
    </Sign>
  );
}

/** Two leaves: plants and grass. */
export function PlantIcon() {
  return (
    <Sign>
      <path d="M12 21V11" />
      <path d="M12 14c-4 0-6.5-3-6.5-7 4 0 6.5 3 6.5 7z" />
      <path d="M12 11.5c0-4 2.5-6.5 6.5-6.5 0 4-2.5 6.5-6.5 6.5z" />
    </Sign>
  );
}

/** A fir: trees. */
export function TreeIcon() {
  return (
    <Sign>
      <path d="M12 2.5 17.5 10h-3.5l4.5 7h-13l4.5-7H6.5z" />
      <path d="M12 17v4.5" />
    </Sign>
  );
}

/** A road seen from above: paths characters walk on. */
export function RoadIcon() {
  return (
    <Sign>
      <path d="M8.5 21 10.5 3M15.5 21l-2-18" />
      <path d="M12 18.5v-2M12 12.5v-2M12 6.5v-1" />
    </Sign>
  );
}

/** A triangle of a path mesh with its corners: one piece of path. */
export function TriangleIcon() {
  return (
    <Sign>
      <path d="M4 19 12 5l8 14z" />
      <circle cx="4" cy="19" r="1.3" />
      <circle cx="12" cy="5" r="1.3" />
      <circle cx="20" cy="19" r="1.3" />
    </Sign>
  );
}

/** An edge between two corners: one side of a piece of path. */
export function EdgeIcon() {
  return (
    <Sign>
      <path d="M4 19 12 5l8 14" strokeDasharray="2 2.5" />
      <path d="M4 19h16" strokeWidth="2.8" />
    </Sign>
  );
}

/** A padlock: what the game relies on staying where it is. */
export function LockIcon() {
  return (
    <Sign>
      <rect x="5" y="11" width="14" height="10" rx="2" />
      <path d="M8 11V8a4 4 0 0 1 8 0v3" />
    </Sign>
  );
}

/** An anchor: what ties an object to its place. */
export function AnchorIcon() {
  return (
    <Sign>
      <circle cx="12" cy="5" r="2" />
      <path d="M12 7v14" />
      <path d="M5 13a7 7 0 0 0 14 0" />
      <path d="M8.5 10.5h7" />
    </Sign>
  );
}

/** Two boxes into each other: an overlap; apart, nothing touches. */
export function OverlapIcon({ apart = false }: { apart?: boolean }) {
  return apart ? (
    <Sign>
      <rect x="2.5" y="7" width="8" height="10" rx="1" />
      <rect x="13.5" y="7" width="8" height="10" rx="1" />
    </Sign>
  ) : (
    <Sign>
      <rect x="3" y="3" width="12" height="12" rx="1" />
      <rect x="9" y="9" width="12" height="12" rx="1" />
      <path d="M9 13l2 2M11 9l4 4" />
    </Sign>
  );
}

/** An arrow pointing `degrees` clockwise from up (north on the compass). */
export function HeadingIcon({ degrees }: { degrees: number | null }) {
  return (
    <Sign>
      {degrees === null ? (
        <circle cx="12" cy="12" r="2" />
      ) : (
        <g transform={`rotate(${degrees} 12 12)`}>
          <path d="M12 20V4" />
          <path d="M6.5 9.5 12 4l5.5 5.5" />
        </g>
      )}
    </Sign>
  );
}

/** Arrows up and down: height. */
export function UpDownIcon() {
  return (
    <Sign>
      <path d="M12 3v18" />
      <path d="M8 7l4-4 4 4M8 17l4 4 4-4" />
    </Sign>
  );
}

/** A turning arrow: a turn, clockwise or (`back`) anticlockwise. */
export function TurnIcon({ back = false }: { back?: boolean }) {
  return (
    <Sign>
      <g transform={back ? "matrix(-1 0 0 1 24 0)" : undefined}>
        <path d="M19.5 12a7.5 7.5 0 1 1-2.6-5.7" />
        <path d="M17.5 2.5v4.2h-4.2" />
      </g>
    </Sign>
  );
}

/** A dashed frame with a pointer: what is picked. */
export function PickedIcon() {
  return (
    <Sign>
      <path d="M4 9V5a1 1 0 0 1 1-1h4M15 4h4a1 1 0 0 1 1 1v4M4 15v4a1 1 0 0 0 1 1h4" />
      <path d="M12.5 12.5l8 3-3.3 1.2-1.2 3.3z" />
    </Sign>
  );
}

/** An arrow down onto the ground: looking from above. */
export function FromAboveIcon() {
  return (
    <Sign>
      <path d="M12 2.5V12" />
      <path d="M8.5 8.5 12 12l3.5-3.5" />
      <path d="M3 17.5 7.5 15h9l4.5 2.5-4.5 2.5h-9z" />
    </Sign>
  );
}

/** Four corners: everything in view. */
export function FitIcon() {
  return (
    <Sign>
      <path d="M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5" />
    </Sign>
  );
}

/** A circle with its radius: how far around something reaches. */
export function RadiusIcon() {
  return (
    <Sign>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M12 12h8.5" />
      <circle cx="12" cy="12" r="1" />
    </Sign>
  );
}

/** A key cap: keys of the keyboard. */
export function KeyIcon() {
  return (
    <Sign>
      <rect x="3" y="6" width="18" height="12" rx="2" />
      <path d="M7 10h.1M11 10h.1M15 10h.1M8 14h8" />
    </Sign>
  );
}

/** A ruler: the length of a step. */
export function RulerIcon() {
  return (
    <Sign>
      <path d="M3.5 15.5 15.5 3.5l5 5-12 12z" />
      <path d="M7 12l2 2M10 9l1.5 1.5M13 6l2 2" />
    </Sign>
  );
}

/** Four arrows outward: moving. */
export function MoveIcon() {
  return (
    <Sign>
      <path d="M12 3v18M3 12h18" />
      <path d="M9 6l3-3 3 3M9 18l3 3 3-3M6 9l-3 3 3 3M18 9l3 3-3 3" />
    </Sign>
  );
}
