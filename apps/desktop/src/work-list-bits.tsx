// The two small parts that frame the worklist of Map collisions (package
// 7.3): the thin bar of how far the list is decided, at its head, and the
// buttons that step through its spots, below it, where the objects are.

import { ChevronLeft, ChevronRight, ChevronsRight, FastForward } from "lucide-react";
import { useSession } from "./Actions";
import { collisionsBarTexts } from "./collisions-bar-texts";
import { InfoTip } from "./info-tip";
import { keysHint, pageKeyHints, useKeyBindings } from "./key-settings";
import { useKeyTexts } from "./key-texts";
import { IconButton } from "./ui/controls";

/**
 * How far the list is decided, as a thin bar. Its figures are said once, in
 * the tooltip and to a screen reader: no sentence repeats them on the page.
 * What they leave out, such as open spots of kinds switched off, is a small
 * counter beside the bar with the sentence behind an ⓘ.
 */
export function ListProgress({
  decided,
  total,
  aside,
  asideCount = 0,
}: {
  decided: number;
  total: number;
  /** What the figures leave out, said in the ⓘ beside the counter. */
  aside?: string | null;
  /** How many the figures leave out. */
  asideCount?: number;
}) {
  const { lang } = useSession();
  const said = collisionsBarTexts[lang].progress(decided, total);
  return (
    <div className="work-progress">
      <div
        className="work-meter"
        title={said}
        role="progressbar"
        aria-label={said}
        aria-valuemin={0}
        aria-valuemax={total}
        aria-valuenow={decided}
      >
        <span style={{ width: `${total === 0 ? 0 : (decided / total) * 100}%` }} />
      </div>
      {aside !== undefined && aside !== null && aside !== "" && (
        <span className="work-progress-more">
          <span className="work-progress-count" aria-hidden="true">
            +{asideCount}
          </span>
          <InfoTip text={aside} />
        </span>
      )}
    </div>
  );
}

/**
 * The buttons below the list that go to the previous, the next and the next
 * open spot, and the switch that goes on by itself after a decision.
 */
export function ListFooter({
  onPrevious,
  onNext,
  onNextOpen,
  advance,
}: {
  onPrevious: () => void;
  onNext: () => void;
  onNextOpen: () => void;
  /** Fast forward: whether it is on, what it is called and how to switch it. */
  advance: { on: boolean; label: string; hint: string; onChange: (on: boolean) => void };
}) {
  const { lang } = useSession();
  const b = collisionsBarTexts[lang];
  const k = useKeyTexts();
  const [bindings] = useKeyBindings();
  const keys = pageKeyHints(bindings, k);
  return (
    <div className="work-list-footer">
      <IconButton
        icon={ChevronLeft}
        label={b.previousTip}
        keys={keys.previous}
        onClick={onPrevious}
      />
      <IconButton icon={ChevronRight} label={b.nextTip} keys={keys.next} onClick={onNext} />
      <IconButton
        icon={ChevronsRight}
        label={b.nextOpenTip}
        keys={keys.nextOpen}
        onClick={onNextOpen}
      />
      <span className="work-footer-gap" aria-hidden="true" />
      <IconButton
        icon={FastForward}
        label={`${advance.label}: ${advance.hint}`}
        keys={keysHint(bindings, "spots.fastForward", k)}
        pressed={advance.on}
        onClick={() => advance.onChange(!advance.on)}
      />
    </div>
  );
}
