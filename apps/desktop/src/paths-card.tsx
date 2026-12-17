// Small parts the cards of the page of paths share: the head with the
// console command (said once), a sentence clamped with "more", and the filter
// chips above the list.

import { type ReactNode, useState } from "react";
import { CopyButton } from "./Actions";
import type { PathConflict } from "./generated/rendered-report";
import type { PathsBetweenTexts } from "./paths-between-texts";
import { clamp } from "./paths-clamp";
import "./paths-repair.css";

/** The console command that takes the player to a place, from where it lies. */
export function consoleOf(location: PathConflict["location"]): string {
  return location.type === "exterior"
    ? `cow ${location.world} ${location.x} ${location.y}`
    : `coc ${location.cell}`;
}

/** The head of an open card: the console command, once, with its copy button. */
export function CardHead({ command, t }: { command: string; t: PathsBetweenTexts }) {
  return (
    <div className="paths-card-head console" title={t.copyHint}>
      <code className="command">{command}</code>
      <CopyButton text={command} />
    </div>
  );
}

/** A sentence of about {@link CLAMP} characters; "more" shows the rest. */
export function ClampedText({ text, t }: { text: string; t: PathsBetweenTexts }) {
  const [open, setOpen] = useState(false);
  const short = clamp(text);
  return (
    <p className="paths-clamped">
      {open ? text : short}
      {short !== text && (
        <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? t.less : t.more}
        </button>
      )}
    </p>
  );
}

/** One chip of the filters above the list. */
export interface FilterChip<T extends string> {
  id: T;
  label: string;
  count: number;
  hint?: string;
}

/** Counts that choose which group of places the list shows. */
export function FilterChips<T extends string>({
  chips,
  value,
  onChange,
  t,
}: {
  chips: FilterChip<T>[];
  value: T;
  onChange: (next: T) => void;
  t: PathsBetweenTexts;
}): ReactNode {
  return (
    <fieldset className="paths-filters" aria-label={t.filterLabel}>
      {chips.map((chip) => (
        <button
          type="button"
          key={chip.id}
          aria-pressed={value === chip.id}
          title={chip.hint}
          onClick={() => onChange(chip.id)}
        >
          {chip.label}
          <span className="count">{chip.count.toLocaleString()}</span>
        </button>
      ))}
    </fieldset>
  );
}
