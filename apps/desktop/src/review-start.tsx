// The start of Step by step (ADR 0116): which patch to work on, the
// current one or a new one, and then how: guided, or automatic after a
// warning the user has to tick.

import { useState } from "react";
import { useSession } from "./Actions";
import { activePatch, withNewPatch } from "./book";
import type { BookPatch } from "./generated/patch-book";
import type { RenderedReport } from "./generated/rendered-report";
import { PatchCare } from "./patch-care";
import { stateOf } from "./patch-names";
import { type StepModesTexts, useStepModesTexts } from "./step-modes-texts";
import { Notice } from "./ui/kit";

/** How Step by step goes through the setup. */
export type ReviewMode = "guided" | "automatic";

/** What a patch holds, by the kinds of its decisions' keys. */
export function holdingsOf(patch: BookPatch): {
  spots: number;
  objects: number;
  moves: number;
  paths: number;
  files: number;
} {
  const counts = { spots: 0, objects: 0, moves: 0, paths: 0, files: 0 };
  for (const key of Object.keys(patch.decisions)) {
    if (key.startsWith("object:")) {
      counts.objects += 1;
    } else if (key.startsWith("move:")) {
      counts.moves += 1;
    } else if (/^(repair|pathfix|pathedit):/.test(key)) {
      counts.paths += 1;
    } else if (key.startsWith("duel:")) {
      counts.files += 1;
    } else if (!key.startsWith("pin:") && !key.startsWith("norepair:")) {
      counts.spots += 1;
    }
  }
  return counts;
}

function holdsText(s: StepModesTexts, patch: BookPatch): string {
  const held = holdingsOf(patch);
  return Object.values(held).some((count) => count > 0) ? s.holds(held) : s.holdsNothing;
}

/** Which patch to work on: the one being edited, or a new one. */
export function PatchChoice({
  report,
  onChosen,
}: {
  report: RenderedReport;
  onChosen: () => void;
}) {
  const s = useStepModesTexts();
  const { book, setBook, showPatch } = useSession();
  if (book === null) {
    return null;
  }
  const current = activePatch(book);
  const state = current === undefined ? null : stateOf(report, current);
  return (
    <section className="review-start" aria-label={s.patchTitle}>
      <h2>{s.patchTitle}</h2>
      <p className="aside">{s.patchIntro}</p>
      {current !== undefined && (
        <div className="review-start-card">
          <h3>{s.current(current.name)}</h3>
          <p>
            {holdsText(s, current)}{" "}
            {state === "in-game"
              ? s.stateInGame
              : state === "switched-off"
                ? s.stateSwitchedOff
                : s.stateNotInstalled}
          </p>
          <PatchCare
            report={report}
            patch={current}
            busy={false}
            onWriteAgain={() => showPatch()}
          />
          <button type="button" className="primary" title={s.workOnHint} onClick={onChosen}>
            {s.workOn(current.name)}
          </button>
        </div>
      )}
      <div className="review-start-card">
        <h3>{s.newPatch}</h3>
        <p>{s.newPatchHint}</p>
        <button
          type="button"
          className={current === undefined ? "primary" : undefined}
          onClick={() => {
            setBook(withNewPatch(book, s.newPatchName).book);
            onChosen();
          }}
        >
          {s.newPatch}
        </button>
      </div>
    </section>
  );
}

/** How to go through it: guided, or automatic once the warning is ticked. */
export function ModeChoice({ onMode }: { onMode: (mode: ReviewMode) => void }) {
  const s = useStepModesTexts();
  const [understood, setUnderstood] = useState(false);
  return (
    <section className="review-start" aria-label={s.modeTitle}>
      <h2>{s.modeTitle}</h2>
      <div className="review-start-modes">
        <div className="review-start-card">
          <h3>{s.guided}</h3>
          <p>{s.guidedText}</p>
          <button type="button" className="primary" onClick={() => onMode("guided")}>
            {s.guidedStart}
          </button>
        </div>
        <div className="review-start-card">
          <h3>{s.automatic}</h3>
          <p>{s.automaticText}</p>
          <Notice tone="warning" role="alert">
            <p>
              <strong>{s.warningTitle}</strong>
            </p>
            <ol className="review-start-warning">
              <li>{s.warningLook}</li>
              <li>{s.warningProblems}</li>
            </ol>
            <p>{s.warningUntried}</p>
            <p>{s.warningUndo}</p>
          </Notice>
          <label className="review-start-tick">
            <input
              type="checkbox"
              checked={understood}
              onChange={(event) => setUnderstood(event.target.checked)}
            />
            {s.understood}
          </label>
          <button
            type="button"
            className="primary"
            disabled={!understood}
            onClick={() => onMode("automatic")}
          >
            {s.automaticStart}
          </button>
        </div>
      </div>
    </section>
  );
}
