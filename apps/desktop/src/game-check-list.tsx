// The check list for the game on the patch page (package 9.1): one row per
// place the patch changes, with the console command, what to look for and
// a way to say whether it was fine. Compact and collapsible; folded into one section that opens
// on its own right after the patch was written, or while a place is not fine.

import { useEffect, useMemo, useState } from "react";
import { CopyButton, useSession } from "./Actions";
import { takeCheckListIntent } from "./check-list-intent";
import {
  type CheckRow,
  checkListOf,
  stateOfRow,
  summaryOf,
  withCheck,
  withoutCheck,
  withTakenBack,
} from "./game-check";
import { dayOf, gameCheckTexts } from "./game-check-texts";
import type { BookPatch, PatchBook } from "./generated/patch-book";
import type { Patch, RenderedReport } from "./generated/rendered-report";
import { InfoTip } from "./info-tip";
import { withPatch } from "./patch-book";
import { modNamer } from "./patch-entries";
import { Disclosure } from "./ui/disclosure";
import { Notice } from "./ui/kit";
import { CappedList } from "./ui/pager";

/**
 * The list of a patch. `offered` is set when the patch was just written:
 * the list then opens and says so. `editable` is false for a patch by
 * someone else, whose decisions are never changed here.
 */
export function GameCheck({
  report,
  book,
  patch,
  written,
  ticked,
  offered,
  editable,
  bare = false,
  onChange,
}: {
  report: RenderedReport;
  book: PatchBook;
  patch: BookPatch;
  written: Patch;
  ticked: Record<string, string | null>;
  offered: boolean;
  editable: boolean;
  /** Just the list, with no fold of its own: the patch page names it with a tile. */
  bare?: boolean;
  onChange: (next: PatchBook) => void;
}) {
  const { lang } = useSession();
  const g = gameCheckTexts[lang];
  const modOf = useMemo(() => modNamer(report), [report]);
  const rows = useMemo(
    () => checkListOf(report, written, ticked, modOf),
    [report, written, ticked, modOf],
  );
  const summary = summaryOf(rows, patch);
  const [open, setOpen] = useState(offered || summary.notFine > 0);
  useEffect(() => {
    if (!bare && takeCheckListIntent()) {
      setOpen(true);
    }
  }, [bare]);
  useEffect(() => {
    if (offered) {
      setOpen(true);
    }
  }, [offered]);
  if (rows.length === 0) {
    return null;
  }
  const update = (next: (each: BookPatch) => BookPatch) =>
    onChange(withPatch(book, patch.id, next));
  const notFine = rows.filter((row) => stateOfRow(row, patch).status === "notFine");
  const inner = (
    <>
      {offered && (
        <Notice tone="info">
          <p>{g.offer}</p>
        </Notice>
      )}
      {notFine.map((row) => {
        const state = stateOfRow(row, patch);
        return (
          <Notice tone="warning" key={row.key} role="alert">
            <p>
              <strong>{g.notFineHeading(row.label)}</strong>{" "}
              {state.status === "notFine" && (
                <span className="aside">{g.notFineAt(dayOf(state.check.at, lang))}</span>
              )}
            </p>
            {state.status === "notFine" && state.check.note && <p>{state.check.note}</p>}
            <span className="relief-object-buttons">
              {editable && (
                <button
                  type="button"
                  className="danger"
                  title={g.takeBackHint(row.decisions.length)}
                  disabled={row.decisions.length === 0}
                  onClick={() => update((each) => withTakenBack(each, row))}
                >
                  {g.takeBack}
                </button>
              )}
              <button
                type="button"
                title={g.lookAgainHint}
                onClick={() => update((each) => withoutCheck(each, row.key))}
              >
                {g.lookAgain}
              </button>
            </span>
          </Notice>
        );
      })}
      <p className="game-check-tip">
        <InfoTip text={g.intro} />
      </p>
      <CappedList
        className="game-check-rows"
        items={rows}
        size={8}
        render={(row) => (
          <CheckRowView
            key={row.key}
            row={row}
            patch={patch}
            onResult={(fine, note) =>
              update((each) => withCheck(each, row, fine, note, Date.now()))
            }
            onAgain={() => update((each) => withoutCheck(each, row.key))}
          />
        )}
      />
    </>
  );
  if (bare) {
    return <div className="game-check-bare">{inner}</div>;
  }
  return (
    <section className="game-check" aria-label={g.title}>
      <Disclosure
        title={<strong>{g.title}</strong>}
        aside={g.summary(summary.total, summary.fine, summary.notFine)}
        open={open}
        onToggle={setOpen}
      >
        {inner}
      </Disclosure>
    </section>
  );
}

function CheckRowView({
  row,
  patch,
  onResult,
  onAgain,
}: {
  row: CheckRow;
  patch: BookPatch;
  onResult: (fine: boolean, note: string) => void;
  onAgain: () => void;
}) {
  const { lang } = useSession();
  const g = gameCheckTexts[lang];
  const state = stateOfRow(row, patch);
  const [note, setNote] = useState("");
  const decided = state.status === "fine" || state.status === "notFine";
  return (
    <li className="game-check-row" data-state={state.status}>
      <div className="game-check-place">
        <strong title={row.place.type === "unplaced" ? g.unplacedHint : undefined}>
          {row.label}
        </strong>
        <ul className="game-check-did">
          {row.changes.map((change) => (
            <li key={change.kind}>
              {g.did(change.kind, change.count)}{" "}
              <InfoTip
                text={`${g.look(change.kind)} ${g.beforeLabel}: ${g.before(change.kind, change.count)}. ${g.afterLabel}: ${g.after(change.kind)}.`}
              />
            </li>
          ))}
        </ul>
      </div>
      {row.command !== "" && (
        <div className="console">
          <span className="aside">{g.inGame}</span> <code className="command">{row.command}</code>
          <CopyButton text={row.command} />
        </div>
      )}
      {state.status === "fine" && (
        <p className="game-check-result">
          ✓ {g.checkedOn(dayOf(state.check.at, lang))}
          {state.check.note ? ` · ${state.check.note}` : ""}{" "}
          <button type="button" className="small" title={g.lookAgainHint} onClick={onAgain}>
            {g.lookAgain}
          </button>
        </p>
      )}
      {state.status === "stale" && <p className="aside">{g.stale(dayOf(state.check.at, lang))}</p>}
      {!decided && (
        <form
          className="game-check-form"
          onSubmit={(event) => {
            event.preventDefault();
          }}
        >
          <input
            value={note}
            onChange={(event) => setNote(event.target.value)}
            placeholder={g.notePlaceholder}
            aria-label={g.noteLabel}
          />
          <button
            type="button"
            className="small primary"
            onClick={() => {
              onResult(true, note);
              setNote("");
            }}
          >
            {g.fine}
          </button>
          <button
            type="button"
            className="small danger"
            onClick={() => {
              onResult(false, note);
              setNote("");
            }}
          >
            {g.notFine}
          </button>
        </form>
      )}
    </li>
  );
}
