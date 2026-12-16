// The way back (ADR 0070, ADR 0121): back and forward through the places the
// user went, as in a browser, and back to the entry of a patch a page was
// opened from. They sit at the left of the shell's top bar.

import { ArrowLeft, ArrowRight } from "lucide-react";
import type { PatchAt } from "./Actions";
import type { Lang } from "./i18n";
import { topBarTexts } from "./topbar-texts";
import { IconButton } from "./ui/controls";
import { Icon } from "./ui/icon";
import "./nav-bar.css";

interface NavStepsProps {
  lang: Lang;
  canBack: boolean;
  canForward: boolean;
  onBack: () => void;
  onForward: () => void;
  /** The entry of a patch this page was opened from. */
  from: PatchAt | null;
  onReturn: (at: PatchAt) => void;
}

/** Back and forward, and the way back to a patch's entry. */
export function NavSteps({
  lang,
  canBack,
  canForward,
  onBack,
  onForward,
  from,
  onReturn,
}: NavStepsProps) {
  const t = topBarTexts[lang];
  return (
    <div className="nav-steps">
      <IconButton
        icon={ArrowLeft}
        label={t.back}
        keys="Alt+Left"
        small={false}
        className="nav-step"
        disabled={!canBack}
        onClick={onBack}
      />
      <IconButton
        icon={ArrowRight}
        label={t.forward}
        keys="Alt+Right"
        small={false}
        className="nav-step"
        disabled={!canForward}
        onClick={onForward}
      />
      {from !== null && (
        <button
          type="button"
          className="small nav-return"
          title={t.backTo(from.label)}
          onClick={() => onReturn(from)}
        >
          <Icon of={ArrowLeft} /> {t.backTo(from.label)}
        </button>
      )}
    </div>
  );
}
