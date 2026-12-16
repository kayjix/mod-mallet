// The small controls every page shares (ADR 0121): the dropdown, the icon
// button with its tooltip, and the badge with a count. Pages build from
// these instead of a bare `<select>`, a glyph in a button or a hand-made pill.

import { ChevronDown } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";
import { Icon, type LucideIcon } from "./icon";
import type { Tone } from "./ui-texts";

/**
 * A dropdown: a native list underneath, so that the keyboard, a screen
 * reader and the system's own list work, drawn with the app's frame and its
 * chevron. It takes what a `<select>` takes, `<option>` and `<optgroup>`
 * included.
 */
export function Select({ className, children, ...rest }: ComponentProps<"select">) {
  return (
    <span className="select">
      <select className={className} {...rest}>
        {children}
      </select>
      <Icon of={ChevronDown} className="select-mark" size={14} />
    </span>
  );
}

/**
 * A button that is only a sign. Its `label` is its name for a screen
 * reader and its tooltip; `keys` goes after it in the tooltip.
 */
export function IconButton({
  icon,
  label,
  keys,
  pressed,
  small = true,
  className,
  ...rest
}: Omit<ComponentProps<"button">, "children" | "title" | "aria-label"> & {
  icon: LucideIcon;
  label: string;
  /** The keys that do the same, as the user's bindings say them. */
  keys?: string;
  /** Whether it is a switch that is on. */
  pressed?: boolean;
  small?: boolean;
}) {
  const own = ["icon-button", "quiet", small ? "small" : "", className ?? ""]
    .filter((part) => part !== "")
    .join(" ");
  const tip = keys === undefined || keys === "" ? label : `${label} (${keys})`;
  return (
    <button
      type="button"
      {...rest}
      className={own}
      title={tip}
      aria-label={label}
      aria-pressed={pressed}
    >
      <Icon of={icon} />
    </button>
  );
}

/** A short number or word in a pill, tinted by its tone: how many wait, how many there are. */
export function Badge({
  tone = "neutral",
  title,
  children,
}: {
  tone?: Tone;
  /** What it counts, in a tooltip. */
  title?: string;
  children: ReactNode;
}) {
  return (
    <span className="badge" data-tone={tone} title={title}>
      {children}
    </span>
  );
}

/** A count in a badge; nothing where it is zero, unless `zero` asks for it. */
export function Count({
  value,
  tone,
  title,
  zero = false,
}: {
  value: number | null | undefined;
  tone?: Tone;
  title?: string;
  zero?: boolean;
}) {
  if (value === null || value === undefined || (value <= 0 && !zero)) {
    return null;
  }
  return (
    <Badge tone={tone} title={title}>
      {value}
    </Badge>
  );
}
