// The kit's signs (ADR 0077, ADR 0121): Lucide icons in the text's colour. A
// tone always has its own shape, so that a state reads without its colour.

import {
  ArrowDownWideNarrow,
  ArrowUpNarrowWide,
  Check,
  ChevronRight,
  Circle,
  CircleCheck,
  File,
  Folder,
  Info,
  OctagonX,
  Search,
  TriangleAlert,
  Undo2,
} from "lucide-react";
import { Icon } from "./icon";
import type { Tone } from "./ui-texts";

/** The sign of a tone: i in a circle, a tick, ! in a triangle, × in an octagon. */
export function ToneIcon({ tone, className = "tone-icon" }: { tone: Tone; className?: string }) {
  switch (tone) {
    case "ok":
      return <Icon of={CircleCheck} className={className} />;
    case "warning":
      return <Icon of={TriangleAlert} className={className} />;
    case "danger":
      return <Icon of={OctagonX} className={className} />;
    case "neutral":
      return <Icon of={Circle} className={className} />;
    default:
      return <Icon of={Info} className={className} />;
  }
}

/** A magnifier, in front of a search field. */
export function SearchIcon() {
  return <Icon of={Search} className="search-icon" />;
}

/** A bent arrow back: taking a change back. */
export function UndoIcon() {
  return <Icon of={Undo2} className="undo-icon" />;
}

/** A tick, inside a toggle chip that is on. */
export function TickIcon() {
  return <Icon of={Check} className="tick-icon" strokeWidth={2.4} />;
}

/** Bars getting shorter (or longer, `up`) with an arrow: the order of a list. */
export function SortIcon({ up }: { up: boolean }) {
  return <Icon of={up ? ArrowUpNarrowWide : ArrowDownWideNarrow} className="sort-icon" />;
}

/** A chevron that turns down when what it opens is open. */
export function ChevronIcon() {
  return <Icon of={ChevronRight} className="chevron-icon" />;
}

/** A folder: a button that picks a folder. */
export function FolderIcon() {
  return <Icon of={Folder} className="folder-icon" />;
}

/** A sheet with a folded corner: a button that picks a file. */
export function FileIcon() {
  return <Icon of={File} className="file-icon" />;
}
