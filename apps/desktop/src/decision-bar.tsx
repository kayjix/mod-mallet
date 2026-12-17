// The one bar a decision is made with (package 7.4 of the plan), the same on
// every page that asks one: Map collisions, a passage, stacked doors and
// Step by step. One row names what stays: [Keep mod A] [Both] [the game's
// icon: Original game, where it applies] [Keep mod B]; a spot lays it out
// as a duel (collisions.css). What
// the choice touches is listed below it, the ways around it (move a part
// aside, hide it in the passage, the wand) are a second row, and taking
// the decision back is a small link. The number keys stay as they were;
// the bar only shows them.

import { Undo2 } from "lucide-react";
import type { ReactNode } from "react";
import { Icon } from "./ui/icon";
import "./decision-bar.css";

/** One segment of the bar. */
export interface DecisionChoice {
  id: string;
  /** What it says on the segment: "Keep House Mod", "Both". */
  label: ReactNode;
  /** What it does, in a tooltip. */
  hint?: string;
  /** Whether it is what is decided now. */
  pressed: boolean;
  disabled?: boolean;
  /** The key that does the same, as a small cap. */
  keycap?: string;
  /** A sign before the label, such as the game's icon. */
  icon?: ReactNode;
  /** A small word after the label, such as "suggested". */
  mark?: ReactNode;
  onPick: () => void;
  /** Told when the pointer or the focus comes or goes, to show what it would do. */
  onHover?: (hovering: boolean) => void;
}

/** The bar with what belongs to it. */
export function DecisionBar({
  label,
  choices,
  undecide = null,
  affected,
  more,
  className,
  hint,
}: {
  /** What it chooses, for a screen reader. */
  label: string;
  choices: DecisionChoice[];
  /** The small link that takes the decision back, shown where there is one to take back. */
  undecide?: {
    label: string;
    onClick: () => void;
    /** Shown as a small icon button inside the segmented control, not as a link beside it. */
    inside?: boolean;
  } | null;
  /** The objects the choices touch, listed below. */
  affected?: ReactNode;
  /** The second row: the ways around the choice. */
  more?: ReactNode;
  className?: string;
  /** What the keys do, in a tooltip over the whole bar. */
  hint?: string;
}) {
  return (
    <div
      className={className === undefined ? "decision-bar" : `decision-bar ${className}`}
      title={hint}
    >
      <div className="decision-bar-row">
        <fieldset className="segmented decision-segments" aria-label={label}>
          {choices.map((choice) => (
            <button
              type="button"
              key={choice.id}
              aria-pressed={choice.pressed}
              disabled={choice.disabled}
              title={choice.hint}
              data-choice={choice.id}
              onClick={choice.onPick}
              onMouseEnter={() => choice.onHover?.(true)}
              onMouseLeave={() => choice.onHover?.(false)}
              onFocus={() => choice.onHover?.(true)}
              onBlur={() => choice.onHover?.(false)}
            >
              {choice.icon}
              <span className="decision-label">{choice.label}</span>
              {choice.mark !== undefined && (
                <span
                  className="decision-mark"
                  title={typeof choice.mark === "string" ? choice.mark : undefined}
                >
                  {choice.mark}
                </span>
              )}
              {choice.keycap !== undefined && choice.keycap !== "" && <kbd>{choice.keycap}</kbd>}
            </button>
          ))}
          {undecide !== null && undecide.inside === true && (
            <button
              type="button"
              className="decision-undecide-icon"
              title={undecide.label}
              aria-label={undecide.label}
              onClick={undecide.onClick}
            >
              <Icon of={Undo2} />
            </button>
          )}
        </fieldset>
        {undecide !== null && undecide.inside !== true && (
          <button
            type="button"
            className="link-button decision-undecide"
            onClick={undecide.onClick}
          >
            {undecide.label}
          </button>
        )}
      </div>
      {affected !== undefined && affected !== null && affected !== false && (
        <div className="decision-affected">{affected}</div>
      )}
      {more !== undefined && more !== null && more !== false && (
        <div className="decision-more">{more}</div>
      )}
    </div>
  );
}
