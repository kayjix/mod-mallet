// What keeps an installed patch working (ADR 0116), said under the patch
// on the patch page and in Step by step: plugins that load after its own,
// and a setup that changed since it was written. Each one sentence with its
// one button and its names behind an (i); a request reaches Vortex only on
// the click.

import { ActionResult, useAction } from "./Actions";
import type { BookPatch } from "./generated/patch-book";
import type { RenderedReport } from "./generated/rendered-report";
import { careOf } from "./patch-care-of.ts";
import { usePatchCareTexts } from "./patch-care-texts.ts";
import { Notice, NoticeGroup } from "./ui/kit";

export { type Care, careOf } from "./patch-care-of.ts";

export function PatchCare({
  report,
  patch,
  onWriteAgain,
  busy,
}: {
  report: RenderedReport;
  patch: BookPatch;
  /** Writes and installs the patch again, as its own button on the patch page does. */
  onWriteAgain: () => void;
  busy: boolean;
}) {
  const c = usePatchCareTexts();
  const action = useAction();
  const care = careOf(report, patch, c);
  if (care.last === null && care.stale === null && !action.touched) {
    return null;
  }
  const { last } = care;
  const count = (care.stale === null ? 0 : 1) + (last === null ? 0 : 1);
  return (
    <div className="patch-care">
      <NoticeGroup count={count} startOpen>
        {care.stale !== null && (
          <Notice
            tone="warning"
            row
            details={care.staleDetails ?? undefined}
            actions={
              <button
                type="button"
                className="small"
                title={c.writeAgainHint}
                disabled={busy}
                onClick={onWriteAgain}
              >
                {c.writeAgain}
              </button>
            }
          >
            <p>{care.stale}</p>
          </Notice>
        )}
        {last !== null && (
          <Notice
            tone="warning"
            row
            details={care.notLastDetails ?? undefined}
            actions={
              <button
                type="button"
                className="small"
                title={c.loadLastHint}
                disabled={busy || action.busy}
                onClick={() => void action.run(last)}
              >
                {c.loadLast}
              </button>
            }
          >
            <p>{care.notLast}</p>
          </Notice>
        )}
      </NoticeGroup>
      <ActionResult state={action} />
    </div>
  );
}
