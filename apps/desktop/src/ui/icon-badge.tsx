// Signs that stand in for words in the 3D views (ADR 0095): a badge is a
// sign with a small count in its lower right corner (a house and 3: three
// objects), an icon toggle is a switch that is only its sign. The words
// are in the tooltip and for screen readers, so the views stay quiet and
// nothing moves when a count changes.

import "./icon-badge.css";
import type { ReactNode } from "react";

/**
 * A sign with a count in its lower right corner, saying `label` in its
 * tooltip. With `onClick` it is a button that opens what it stands for,
 * `open` while it shows. `tone` marks a warning by its outline as well as
 * its colour.
 */
export function IconBadge({
  icon,
  count,
  label,
  tone,
  onClick,
  open,
}: {
  icon: ReactNode;
  /** The number in the corner; none for a sign alone. */
  count?: number | string;
  /** What the badge says, in words: the tooltip and what a screen reader reads. */
  label: string;
  tone?: "warning" | "ok";
  onClick?: () => void;
  open?: boolean;
}) {
  const inner = (
    <>
      {icon}
      {count !== undefined && <span className="icon-badge-count">{count}</span>}
    </>
  );
  if (onClick !== undefined) {
    return (
      <button
        type="button"
        className="icon-badge"
        data-tone={tone}
        title={label}
        aria-label={label}
        aria-expanded={open}
        onClick={onClick}
      >
        {inner}
      </button>
    );
  }
  return (
    <span className="icon-badge" data-tone={tone} title={label} role="img" aria-label={label}>
      {inner}
    </span>
  );
}

/**
 * A switch that is one sign: on it is filled and underlined, off it is
 * plain, so that on and off read without the colour. `count` sits in its
 * corner like a badge's.
 */
export function IconToggle({
  icon,
  on,
  onChange,
  label,
  count,
  disabled = false,
}: {
  icon: ReactNode;
  on: boolean;
  onChange: (on: boolean) => void;
  /** What it switches, in words: the tooltip and what a screen reader reads. */
  label: string;
  count?: number;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      className="icon-toggle"
      aria-pressed={on}
      title={label}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!on)}
    >
      {icon}
      {count !== undefined && <span className="icon-badge-count">{count}</span>}
    </button>
  );
}

/** A button that is one sign, its words in the tooltip. */
export function IconButton({
  icon,
  label,
  onClick,
  disabled = false,
}: {
  icon: ReactNode;
  label: string;
  onClick: () => void;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      className="icon-toggle icon-button"
      title={label}
      aria-label={label}
      disabled={disabled}
      onClick={onClick}
    >
      {icon}
    </button>
  );
}

/** A row of badges that keeps its height, so that what is below it stays in place. */
export function BadgeRow({ children, label }: { children: ReactNode; label?: string }) {
  return (
    <fieldset className="badge-row" aria-label={label}>
      {children}
    </fieldset>
  );
}

/**
 * A sign with a short value beside it, such as a length or an angle,
 * which keeps its width while the value changes; the words in its tooltip.
 */
export function IconValue({
  icon,
  value,
  label,
  tone,
  width = 6,
}: {
  icon: ReactNode;
  value: string;
  label: string;
  tone?: "warning" | "ok";
  /** How many characters wide the value stays. */
  width?: number;
}) {
  return (
    <span className="icon-value" data-tone={tone} title={label} role="img" aria-label={label}>
      {icon}
      {value !== "" && (
        <span className="icon-value-text" style={{ minWidth: `${width}ch` }}>
          {value}
        </span>
      )}
    </span>
  );
}
