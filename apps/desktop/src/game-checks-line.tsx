// The overview's line about the check list for the game (package 9.5): how
// many places of the patch in the game still wait to be looked at, and each
// place that was not fine as a row of its own, with the two ways on: take the
// change back, or look again. Both change the patch's decisions or results
// only, as the list on the patch page does.

import { useSession } from "./Actions";
import { isForeign, withPatch } from "./book";
import { askForCheckList } from "./check-list-intent";
import { useActiveChecks } from "./checked-marks";
import { stateOfRow, summaryOf, withoutCheck, withTakenBack } from "./game-check";
import { testRows } from "./game-check-tests";
import { dayOf, gameCheckTexts } from "./game-check-texts";
import type { RenderedReport } from "./generated/rendered-report";
import { Notice } from "./ui/notice";

/** How many places that were not fine are listed on the overview. */
const SHOWN = 3;

/** The line and the places that were not fine; nothing where there is nothing to look at. */
export function GameChecksLine({ report }: { report: RenderedReport }) {
  const { lang, book, setBook, showPatch } = useSession();
  const g = gameCheckTexts[lang];
  const checks = useActiveChecks(report, "installed");
  if (checks === null || book === null || checks.rows.length === 0) {
    return null;
  }
  const { patch, rows } = checks;
  const summary = summaryOf(rows, patch);
  const notFine = [...rows, ...testRows()].filter(
    (row) => stateOfRow(row, patch).status === "notFine",
  );
  const open = () => {
    askForCheckList();
    showPatch();
  };
  const update = (next: (each: typeof patch) => typeof patch) =>
    setBook(withPatch(book, patch.id, next));
  const editable = !isForeign(patch);
  return (
    <div className="game-checks-line" data-row-scope="">
      {notFine.slice(0, SHOWN).map((row) => {
        const state = stateOfRow(row, patch);
        return (
          <Notice
            key={row.key}
            tone="warning"
            row
            actions={
              <span className="relief-object-buttons">
                {editable && (
                  <button
                    type="button"
                    className="small danger"
                    title={g.takeBackHint(row.decisions.length)}
                    disabled={row.decisions.length === 0}
                    onClick={() => update((each) => withTakenBack(each, row))}
                  >
                    {g.takeBack}
                  </button>
                )}
                <button
                  type="button"
                  className="small"
                  title={g.lookAgainHint}
                  onClick={() => update((each) => withoutCheck(each, row.key))}
                >
                  {g.lookAgain}
                </button>
              </span>
            }
          >
            {g.notFineLine(row.label)}
            {state.status === "notFine" && (
              <span className="aside"> · {g.notFineAt(dayOf(state.check.at, lang))}</span>
            )}
          </Notice>
        );
      })}
      {summary.open > 0 && (
        <Notice
          tone="info"
          row
          actions={
            <button type="button" className="small" onClick={open}>
              {g.openList}
            </button>
          }
        >
          {g.toCheck(summary.open)}
        </Notice>
      )}
    </div>
  );
}
