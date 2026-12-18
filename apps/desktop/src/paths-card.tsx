// Small parts the cards of the page of paths share: the head with the
// console command (said once), the one-line short form of an open card with the
// full list folded below it, and the filter chips above the list.

import type { ReactNode } from "react";
import { CopyButton } from "./Actions";
import type { PathConflict } from "./generated/rendered-report";
import { InfoTip } from "./info-tip";
import type { PathsBetweenTexts } from "./paths-between-texts";
import { Disclosure } from "./ui/disclosure";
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

/**
 * One line of the short form of an open card (the same for every kind of
 * card): the problem, or what can be done, cut to the width of the card.
 * What does not fit, and everything more there is to say, is the tooltip
 * and, where `more` is given, the ⓘ.
 */
export function CardLine({
  kind,
  text,
  more,
}: {
  kind: "problem" | "suggestion";
  text: string;
  /** The whole explanation, for the ⓘ; the line itself for the tooltip where left out. */
  more?: string;
}) {
  return (
    <p className="paths-line" data-kind={kind}>
      <span className="paths-line-text" title={more ?? text}>
        {text}
      </span>
      {more !== undefined && <InfoTip text={more} />}
    </p>
  );
}

/** Everything that is lost, wrong or buried at a place, folded: the full list stays one click away. */
export function ShowAll({
  title,
  lines,
}: {
  title: string;
  lines: { key: string; text: string }[];
}) {
  return (
    <Disclosure className="paths-problems-fold" title={title}>
      <ul className="paths-lost">
        {lines.map((line) => (
          <li key={line.key}>{line.text}</li>
        ))}
      </ul>
    </Disclosure>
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
