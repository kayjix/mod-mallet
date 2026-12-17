// The signs of the 3D views (ADR 0095, ADR 0121): what is picked and what
// goes along (objects, doors, lights, effects, markers, places where
// characters sit, lean, sleep or work), what a move changes, and the views'
// own tools. Lucide icons (ADR 0121) in the text's colour, so that a badge
// with a count can stand in for a line of words; the words are in each
// sign's tooltip.

import {
  Anchor,
  Armchair,
  ArrowDownToLine,
  ArrowUp,
  ArrowUpDown,
  Bed,
  Circle,
  Columns2,
  Combine,
  DoorOpen,
  Flame,
  Hammer,
  House,
  Lamp,
  Lock,
  MapPin,
  Maximize,
  Move,
  PersonStanding,
  RotateCcw,
  RotateCw,
  Route,
  Ruler,
  Shield,
  Spline,
  Sprout,
  SquareDashedMousePointer,
  TreePine,
  Triangle,
  User,
} from "lucide-react";
import { Icon } from "./icon";

/** A house: placed objects, buildings and their parts. */
export function HouseIcon() {
  return <Icon of={House} className="view-sign" />;
}

/** A door in its frame. */
export function DoorIcon() {
  return <Icon of={DoorOpen} className="view-sign" />;
}

/** A lantern: lights, braziers and candles. */
export function LightIcon() {
  return <Icon of={Lamp} className="view-sign" />;
}

/** A flame: effects such as fire and smoke, which have nothing to pick. */
export function EffectIcon() {
  return <Icon of={Flame} className="view-sign" />;
}

/** A pin: markers, where characters go or things appear. */
export function MarkerIcon() {
  return <Icon of={MapPin} className="view-sign" />;
}

/** A figure: a character placed in the world. */
export function PersonIcon() {
  return <Icon of={User} className="view-sign" />;
}

/** A chair: a place to sit. */
export function SitIcon() {
  return <Icon of={Armchair} className="view-sign" />;
}

/** Someone standing: a place to lean against a wall. */
export function LeanIcon() {
  return <Icon of={PersonStanding} className="view-sign" />;
}

/** A bed: a place to sleep. */
export function SleepIcon() {
  return <Icon of={Bed} className="view-sign" />;
}

/** A hammer: a place to work (an anvil, a woodblock, a mine). */
export function WorkIcon() {
  return <Icon of={Hammer} className="view-sign" />;
}

/** A sprout: plants and grass. */
export function PlantIcon() {
  return <Icon of={Sprout} className="view-sign" />;
}

/** A fir: trees. */
export function TreeIcon() {
  return <Icon of={TreePine} className="view-sign" />;
}

/** A road: paths characters walk on. */
export function RoadIcon() {
  return <Icon of={Route} className="view-sign" />;
}

/** A triangle: one piece of path mesh. */
export function TriangleIcon() {
  return <Icon of={Triangle} className="view-sign" />;
}

/** A curve between two ends: one side of a piece of path. */
export function EdgeIcon() {
  return <Icon of={Spline} className="view-sign" />;
}

/** A padlock: what the game relies on staying where it is. */
export function LockIcon() {
  return <Icon of={Lock} className="view-sign" />;
}

/** An anchor: what ties an object to its place. */
export function AnchorIcon() {
  return <Icon of={Anchor} className="view-sign" />;
}

/** Two boxes into each other: an overlap; apart, two columns that do not touch. */
export function OverlapIcon({ apart = false }: { apart?: boolean }) {
  return <Icon of={apart ? Columns2 : Combine} className="view-sign" />;
}

/** An arrow pointing `degrees` clockwise from up (north on the compass). */
export function HeadingIcon({ degrees }: { degrees: number | null }) {
  if (degrees === null) {
    return <Icon of={Circle} className="view-sign" />;
  }
  return (
    <span className="view-sign-turned" style={{ transform: `rotate(${degrees}deg)` }}>
      <Icon of={ArrowUp} className="view-sign" />
    </span>
  );
}

/** Arrows up and down: height. */
export function UpDownIcon() {
  return <Icon of={ArrowUpDown} className="view-sign" />;
}

/** A turning arrow: a turn, clockwise or (`back`) anticlockwise. */
export function TurnIcon({ back = false }: { back?: boolean }) {
  return <Icon of={back ? RotateCcw : RotateCw} className="view-sign" />;
}

/** A dashed frame with a pointer: what is picked. */
export function PickedIcon() {
  return <Icon of={SquareDashedMousePointer} className="view-sign" />;
}

/** An arrow down onto the ground: looking from above. */
export function FromAboveIcon() {
  return <Icon of={ArrowDownToLine} className="view-sign" />;
}

/** Four corners: everything in view. */
export function FitIcon() {
  return <Icon of={Maximize} className="view-sign" />;
}

/** A ruler: the length of a step. */
export function RulerIcon() {
  return <Icon of={Ruler} className="view-sign" />;
}

/** Four arrows outward: moving. */
export function MoveIcon() {
  return <Icon of={Move} className="view-sign" />;
}

/**
 * The game itself, where its own icon cannot be read: a shield, the sign of
 * the game as it shipped (ADR 0117).
 */
export function GameSignIcon() {
  return <Icon of={Shield} className="view-sign" />;
}
