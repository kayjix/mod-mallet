// What keeps an installed patch working (ADR 0116), said under the patch
// on the patch page and in Step by step: plugins that load after its own,
// and a setup that changed since it was written. Each with its button; a
// request reaches Vortex only on the click.

import { ActionResult, useAction } from "./Actions";
import type { BookPatch } from "./generated/patch-book";
import type { RenderedReport } from "./generated/rendered-report";
import { someNames, usePatchCareTexts } from "./patch-care-texts";
import { loadedAfter, loadLastAction, staleness } from "./patch-housekeeping";
import { stateOf } from "./patch-names";
import { Notice } from "./ui/kit";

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
  if (patch.off === true || stateOf(report, patch) !== "in-game") {
    return null;
  }
  const after = loadedAfter(report, patch);
  const last = loadLastAction(report, patch);
  const stale = staleness(report, patch);
  if (last === null && stale === null && !action.touched) {
    return null;
  }
  const changes =
    stale === null
      ? []
      : [
          stale.added.length > 0 ? c.staleAdded(stale.added.length) : null,
          stale.removed.length > 0 ? c.staleRemoved(stale.removed.length) : null,
          stale.moved.length > 0 ? c.staleMoved(stale.moved.length) : null,
          ...stale.mods.map((mod) => c.staleMod(mod.name, mod.was, mod.now)),
        ].filter((line): line is string => line !== null);
  return (
    <div className="patch-care">
      {stale !== null && (
        <Notice
          tone="warning"
          actions={
            <button type="button" title={c.writeAgainHint} disabled={busy} onClick={onWriteAgain}>
              {c.writeAgain}
            </button>
          }
        >
          <p>
            {c.stale} {changes.join(" · ")}.
          </p>
        </Notice>
      )}
      {last !== null && (
        <Notice
          tone="warning"
          actions={
            <button
              type="button"
              title={c.loadLastHint}
              disabled={busy || action.busy}
              onClick={() => void action.run(last)}
            >
              {c.loadLast}
            </button>
          }
        >
          <p>{c.notLast(after.length, someNames(after))}</p>
        </Notice>
      )}
      <ActionResult state={action} />
    </div>
  );
}
