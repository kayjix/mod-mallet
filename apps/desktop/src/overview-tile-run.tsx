import { useMemo, useState } from "react";
import { AutomaticRun } from "./automatic-run";
import { type Forecast, type ForecastInput, forecastOf } from "./forecast";
import type { RenderedReport } from "./generated/rendered-report";
import { HomeSheet } from "./home-sheet";
import { InfoTip } from "./info-tip";
import type { Tile } from "./overview-tiles";
import { useTileTexts } from "./overview-tiles-texts";
import { isWorking } from "./run-lifecycle";
import { useRunPanel } from "./run-panel";
import { measuredPlaces } from "./take-suggestions-run";
import { useRunFeedbackTexts } from "./use-run-feedback-texts";

/**
 * "Fix it now" on a tile: first the question with what the run does and what
 * it should bring, then the automatic run limited to that sort of problem,
 * with the same progress and the same one button to take it all back as in
 * Step by step. Nothing is written before the click on "Yes". The panel
 * belongs to the run, not to the tile clicked last: closing it leaves a
 * working run going, and opening it again shows that run (overview-and-tasks
 * R2 and R3).
 */
export function TileRunSheet({
  tile,
  report,
  input,
  onClose,
}: {
  tile: Tile;
  report: RenderedReport;
  /** What the forecast of the overview was made from. */
  input: ForecastInput;
  onClose: () => void;
}) {
  const t = useTileTexts();
  const feedback = useRunFeedbackTexts();
  const panel = useRunPanel();
  // The click on "Yes" starts the run once; a panel opened on a run never does.
  const [asked, setAsked] = useState(false);
  const stage = asked || panel.phase !== "idle" ? "run" : "ask";
  const working = isWorking(panel.phase);
  const scope = tile.scope ?? "patch";
  const scoped: Forecast = useMemo(() => forecastOf({ ...input, scope }), [input, scope]);
  const name = t.name[tile.kind];
  const survey = measuredPlaces.of(report);
  return (
    <HomeSheet
      wide={stage === "run"}
      title={stage === "ask" ? t.askTitle(name) : t.runTitle(name)}
      closeLabel={working ? feedback.closeKeepsRunning : feedback.closeResult}
      onClose={onClose}
    >
      {stage === "ask" ? (
        <div className="tile-ask">
          <p>{t.ask}</p>
          <p>{t.does[scope]}</p>
          <p>{t.brings(scoped.now, scoped.oneClick)}</p>
          <div className="tile-ask-actions">
            <button type="button" className="primary" onClick={() => setAsked(true)}>
              {t.yes}
            </button>
            <InfoTip text={t.undoNote} />
            <button type="button" onClick={onClose}>
              {t.no}
            </button>
          </div>
        </div>
      ) : (
        <AutomaticRun
          report={report}
          survey={survey}
          start={asked}
          scope={scope}
          onStarted={() => {}}
          fromTile
          onGuided={onClose}
        />
      )}
    </HomeSheet>
  );
}
