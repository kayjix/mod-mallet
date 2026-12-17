// The two small parts that frame the worklist of Map collisions (package
// 7.3): the thin bar of how far the list is decided, at its head, and the
// buttons that step through its spots, below it, where the objects are.

import { ChevronLeft, ChevronRight, ChevronsRight } from "lucide-react";
import { useSession } from "./Actions";
import { collisionsBarTexts } from "./collisions-bar-texts";
import { pageKeyHints, useKeyBindings } from "./key-settings";
import { useKeyTexts } from "./key-texts";
import { IconButton } from "./ui/controls";

/**
 * How far the list is decided, as a thin bar. Its figures are said once, in
 * the tooltip and to a screen reader: no sentence repeats them on the page.
 */
export function ListProgress({
  decided,
  total,
  aside,
}: {
  decided: number;
  total: number;
  /** What the figures leave out, such as open spots of kinds switched off. */
  aside?: string | null;
}) {
  const { lang } = useSession();
  const said = collisionsBarTexts[lang].progress(decided, total);
  return (
    <div className="work-progress" title={said}>
      <div
        className="work-meter"
        role="progressbar"
        aria-label={said}
        aria-valuemin={0}
        aria-valuemax={total}
        aria-valuenow={decided}
      >
        <span style={{ width: `${total === 0 ? 0 : (decided / total) * 100}%` }} />
      </div>
      {aside !== undefined && aside !== null && aside !== "" && <p className="aside">{aside}</p>}
    </div>
  );
}

/** The buttons below the list that go to the previous, the next and the next open spot. */
export function ListFooter({
  onPrevious,
  onNext,
  onNextOpen,
}: {
  onPrevious: () => void;
  onNext: () => void;
  onNextOpen: () => void;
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
    </div>
  );
}
