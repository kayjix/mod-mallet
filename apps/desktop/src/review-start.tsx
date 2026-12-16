// The start of Step by step (ADR 0116): a wizard of two large
// cards each: which patch to work on, the current one or a new one, and
// then how, guided or automatic after a warning the user has to tick.

import { FilePenLine, FilePlus2, Footprints, Wand2 } from "lucide-react";
import { useState } from "react";
import { useSession } from "./Actions";
import { activePatch, withNewPatch } from "./book";
import type { BookPatch } from "./generated/patch-book";
import type { RenderedReport } from "./generated/rendered-report";
import { InfoTip } from "./info-tip";
import { PatchCare } from "./patch-care";
import { stateOf } from "./patch-names";
import { type StepModesTexts, useStepModesTexts } from "./step-modes-texts";
import { Notice } from "./ui/kit";
import { useWizardTexts } from "./use-home-texts";
import { ChoiceCard, WizardBar } from "./wizard";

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

/** What a user asked for on the overview, and Step by step reads once when it opens. */
const intent: { mode: ReviewMode | null } = { mode: null };

/** "Fix my Skyrim": the next time Step by step opens it starts over and offers Automatic first. */
export function askForAutomatic(): void {
  intent.mode = "automatic";
}

/** The mode asked for, once; null if none was asked for. */
export function takeReviewIntent(): ReviewMode | null {
  const wanted = intent.mode;
  intent.mode = null;
  return wanted;
}

/** The bar of the start: patch, how, go; `at` is the one the user is at. */
function StartBar({ at }: { at: "patch" | "mode" }) {
  const w = useWizardTexts();
  return (
    <WizardBar
      current={at}
      steps={[
        { id: "patch", label: w.startSteps.patch, done: at === "mode" },
        { id: "mode", label: w.startSteps.mode, done: false },
        { id: "go", label: w.startSteps.go, done: false },
      ]}
    />
  );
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
  const w = useWizardTexts();
  const { book, setBook, showPatch } = useSession();
  if (book === null) {
    return null;
  }
  const current = activePatch(book);
  const state = current === undefined ? null : stateOf(report, current);
  return (
    <section className="wizard-stage" aria-label={s.patchTitle}>
      <StartBar at="patch" />
      <h2>
        {s.patchTitle} <InfoTip text={s.patchIntro} />
      </h2>
      <div className="choice-cards">
        {current !== undefined && (
          <ChoiceCard
            icon={FilePenLine}
            title={s.current(current.name)}
            line={`${w.continueLine} ${holdsText(s, current)} ${
              state === "in-game"
                ? s.stateInGame
                : state === "switched-off"
                  ? s.stateSwitchedOff
                  : s.stateNotInstalled
            }`}
            onChoose={onChosen}
          >
            <PatchCare
              report={report}
              patch={current}
              busy={false}
              onWriteAgain={() => showPatch()}
            />
          </ChoiceCard>
        )}
        <ChoiceCard
          icon={FilePlus2}
          title={s.newPatch}
          line={w.newLine}
          onChoose={() => {
            setBook(withNewPatch(book, s.newPatchName).book);
            onChosen();
          }}
        />
      </div>
    </section>
  );
}

/**
 * How to go through it: two large cards, guided or automatic. Automatic
 * opens the warning, which has to be ticked before the run can start.
 */
export function ModeChoice({
  onMode,
  onBack,
  initial = null,
}: {
  onMode: (mode: ReviewMode) => void;
  onBack?: () => void;
  /** The card that is chosen when the page opens. */
  initial?: ReviewMode | null;
}) {
  const s = useStepModesTexts();
  const w = useWizardTexts();
  const [picked, setPicked] = useState<ReviewMode | null>(initial);
  const [understood, setUnderstood] = useState(false);
  return (
    <section className="wizard-stage" aria-label={s.modeTitle}>
      <StartBar at="mode" />
      <h2>{s.modeTitle}</h2>
      <div className="choice-cards">
        <ChoiceCard
          icon={Footprints}
          title={s.guided}
          line={w.guidedLine}
          selected={picked === "guided"}
          onChoose={() => setPicked("guided")}
        />
        <ChoiceCard
          icon={Wand2}
          title={s.automatic}
          line={w.automaticLine}
          selected={picked === "automatic"}
          onChoose={() => setPicked("automatic")}
        />
      </div>
      {picked === "automatic" && (
        <div className="review-start-card">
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
            {s.understood} <InfoTip text={s.automaticText} />
          </label>
        </div>
      )}
      <div className="wizard-actions">
        {onBack !== undefined && (
          <button type="button" className="quiet" onClick={onBack}>
            {w.back}
          </button>
        )}
        <span className="spacer" />
        {picked === "guided" && (
          <button
            type="button"
            className="primary"
            title={s.guidedText}
            onClick={() => onMode("guided")}
          >
            {s.guidedStart}
          </button>
        )}
        {picked === "automatic" && (
          <button
            type="button"
            className="primary"
            disabled={!understood}
            onClick={() => onMode("automatic")}
          >
            {s.automaticStart}
          </button>
        )}
      </div>
    </section>
  );
}
