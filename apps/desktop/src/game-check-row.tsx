// One row of the check list for the game: the place, what the patch did
// there, the console command, and the way to say fine or not fine.

import { useState } from "react";
import { CopyButton, useSession } from "./Actions";
import { type CheckRow, stateOfRow } from "./game-check";
import { dayOf, gameCheckTexts } from "./game-check-texts";
import type { BookPatch } from "./generated/patch-book";
import { InfoTip } from "./info-tip";

/** A row. `test` is set for a test place: its name, and what to look for there. */
export function CheckRowView({
  row,
  patch,
  onResult,
  onAgain,
  test,
}: {
  row: CheckRow;
  patch: BookPatch;
  onResult: (fine: boolean, note: string) => void;
  onAgain: () => void;
  test?: { name: string; look: string };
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
          {test === undefined ? row.label : test.name}
        </strong>
        {test !== undefined && <InfoTip text={test.look} />}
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
      {state.status === "notFine" && test !== undefined && (
        <p className="game-check-result" data-result="notFine">
          ✗ {g.notFineAt(dayOf(state.check.at, lang))}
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
