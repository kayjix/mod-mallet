// One button for the filters of a list (ADR 0121, package 7.3): it opens a
// small panel of checkboxes, and a badge on the button says how many of
// them narrow the list now. Replaces a row of chips that took the room of
// the list itself.

import { ListFilter } from "lucide-react";
import { type CSSProperties, type ReactNode, useEffect, useId, useRef, useState } from "react";
import { Badge } from "./controls";
import { Icon } from "./icon";

/** One checkbox of the panel. */
export interface FilterOption {
  id: string;
  label: ReactNode;
  /** What it does, in a tooltip. */
  hint?: string;
  /** The colour of what it shows, such as a kind of collision. */
  colour?: string;
  /** How many the list has of it. */
  count?: number;
  /** A sign before the label. */
  icon?: ReactNode;
  on: boolean;
  onChange: (on: boolean) => void;
}

/**
 * The filter button with its panel. `groups` are lines of options with a
 * thin rule between them; `active` is how many of them narrow the list,
 * shown on the button where it is more than none.
 */
export function FilterMenu({
  label,
  groups,
  active,
  activeHint,
}: {
  label: string;
  groups: FilterOption[][];
  active: number;
  /** What the badge counts, in a tooltip. */
  activeHint?: string;
}) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const panel = useId();
  useEffect(() => {
    if (!open) {
      return;
    }
    const close = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: Escape inside the panel closes it.
    <div
      className="filter-menu"
      ref={root}
      onKeyDown={(event) => {
        if (open && event.key === "Escape") {
          event.stopPropagation();
          setOpen(false);
          button.current?.focus();
        }
      }}
    >
      <button
        type="button"
        ref={button}
        className="small filter-menu-button"
        aria-expanded={open}
        aria-controls={open ? panel : undefined}
        onClick={() => setOpen(!open)}
      >
        <Icon of={ListFilter} />
        {label}
        {active > 0 && (
          <Badge tone="info" title={activeHint}>
            {active}
          </Badge>
        )}
      </button>
      {open && (
        <div className="filter-menu-panel" id={panel}>
          {groups.map((options, index) => (
            <div className="filter-menu-group" key={options[0]?.id ?? index}>
              {options.map((option) => (
                <label
                  className="filter-menu-option"
                  key={option.id}
                  title={option.hint}
                  style={
                    option.colour === undefined
                      ? undefined
                      : ({ "--chip-colour": option.colour } as CSSProperties)
                  }
                >
                  <input
                    type="checkbox"
                    checked={option.on}
                    onChange={(event) => option.onChange(event.target.checked)}
                  />
                  {option.colour !== undefined && <span className="chip-dot" aria-hidden="true" />}
                  {option.icon}
                  <span className="filter-menu-label">{option.label}</span>
                  {option.count !== undefined && (
                    <span className="filter-menu-count">{option.count}</span>
                  )}
                </label>
              ))}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
