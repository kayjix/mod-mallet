// The parts Step by step is made of as a wizard: a bar of its
// steps with how far the user is, and large cards to choose between. They
// know nothing about patches or places.

import { Check } from "lucide-react";
import type { ReactNode } from "react";
import { Icon, type LucideIcon } from "./ui/icon";
import { useWizardTexts } from "./use-home-texts";
import "./wizard.css";

/** One step of a bar. */
export interface WizardStep {
  id: string;
  label: string;
  /** Shown beside the label, such as how many are open. */
  note?: string;
  done: boolean;
}

/**
 * The bar of steps: each with its number or a tick, the current one marked,
 * and under them a line that fills as steps are done. Clicking a step goes
 * there where `onGo` is given.
 */
export function WizardBar({
  steps,
  current,
  onGo,
}: {
  steps: readonly WizardStep[];
  current: string;
  onGo?: (id: string) => void;
}) {
  const w = useWizardTexts();
  const at = Math.max(
    0,
    steps.findIndex((step) => step.id === current),
  );
  const done = steps.filter((step) => step.done).length;
  const fraction = steps.length === 0 ? 0 : Math.max(done, at) / steps.length;
  return (
    <nav className="wizard-bar" aria-label={w.barLabel}>
      <ol>
        {steps.map((step, index) => (
          <li key={step.id}>
            <button
              type="button"
              className="wizard-step"
              data-done={step.done}
              aria-current={step.id === current ? "step" : undefined}
              disabled={onGo === undefined}
              onClick={() => onGo?.(step.id)}
            >
              <span className="wizard-step-number">
                {step.done ? <Icon of={Check} size={14} /> : index + 1}
              </span>
              <span className="wizard-step-label">{step.label}</span>
              {step.note !== undefined && <span className="wizard-step-note">{step.note}</span>}
            </button>
          </li>
        ))}
      </ol>
      <div
        className="wizard-progress"
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={steps.length}
        aria-valuenow={Math.max(done, at)}
        aria-label={w.stepOf(at + 1, steps.length)}
      >
        <span style={{ width: `${Math.round(fraction * 100)}%` }} />
      </div>
    </nav>
  );
}

/** A progress line for a batch: a bar that fills and what it is doing. */
export function BatchProgress({
  done,
  total,
  label,
}: {
  done: number;
  total: number;
  label: string;
}) {
  return (
    <div className="batch-progress" role="status">
      <progress max={Math.max(total, 1)} value={done} aria-label={label} />
      <span>{label}</span>
    </div>
  );
}

/**
 * A large card to choose, with a picture (an icon) and one sentence. It
 * is a button; `selected` marks the chosen one of several.
 */
export function ChoiceCard({
  icon,
  title,
  line,
  selected = false,
  onChoose,
  children,
}: {
  icon: LucideIcon;
  title: string;
  line: string;
  selected?: boolean;
  onChoose: () => void;
  children?: ReactNode;
}) {
  const w = useWizardTexts();
  return (
    <div className="choice-card" data-selected={selected}>
      <button type="button" className="choice-card-main" aria-pressed={selected} onClick={onChoose}>
        <span className="choice-card-art" aria-hidden="true">
          <Icon of={icon} size={44} />
        </span>
        <span className="choice-card-title">{title}</span>
        <span className="choice-card-line">{line}</span>
        <span className="choice-card-mark">{selected ? w.chosen : w.choose}</span>
      </button>
      {children}
    </div>
  );
}
