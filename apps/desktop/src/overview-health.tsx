import { useMemo } from "react";
import type { Forecast } from "./forecast";
import type { Health } from "./health";
import { InfoTip } from "./info-tip";
import { usePromiseTexts } from "./overview-promise-texts";
import { useOverviewTexts } from "./overview-texts";
import { TileGrid } from "./overview-tile-grid";
import { type Tile, tilesOf } from "./overview-tiles";
import { ScoreRing } from "./score-ring";

/**
 * The health of the setup, large: the ring with the verdict in words, and
 * under it the forecast ladder (now, after one click, with your help) and
 * the tiles of the sorts of problems in player words, without mod names,
 * each with its two ways on.
 */
export function OverviewHealth({
  health,
  forecast,
  canFixNow,
  onFixNow,
  onFixYourself,
}: {
  health: Health;
  forecast: Forecast;
  /** Whether a run could write anywhere: it needs the patch being edited. */
  canFixNow: boolean;
  onFixNow: (tile: Tile) => void;
  onFixYourself: (tile: Tile) => void;
}) {
  const o = useOverviewTexts();
  const tiles = useMemo(
    () => tilesOf(forecast.rows).map((tile) => (canFixNow ? tile : { ...tile, scope: null })),
    [forecast.rows, canFixNow],
  );
  const p = usePromiseTexts();
  const notes = [
    health.incomplete ? o.incomplete : null,
    health.setAside > 0 ? o.setAside(health.setAside) : null,
    health.advice > 0 ? o.adviceNotCounted(health.advice) : null,
  ].filter((note): note is string => note !== null);
  const steps: { id: string; label: string; value: string; faded: boolean }[] = [
    { id: "now", label: p.ladderNow, value: String(forecast.now), faded: false },
    {
      id: "click",
      label: p.ladderClick,
      value: p.about(forecast.oneClick),
      faded: forecast.oneClick === forecast.now,
    },
    {
      id: "help",
      label: p.ladderHelp,
      value: p.about(forecast.withHelp),
      faded: forecast.withHelp === forecast.oneClick,
    },
  ];
  return (
    <section className="panel home-health" data-verdict={health.verdict}>
      <div className="home-health-top">
        <ScoreRing score={health.score} />
        <div className="home-health-words">
          <h2 className="home-verdict">
            {o.verdict[health.verdict]}{" "}
            <InfoTip text={[o.verdictNote[health.verdict], o.howCountedText, ...notes].join(" ")} />
          </h2>
          <ol className="home-ladder" aria-label={p.forecastNote}>
            {steps.map((step) => (
              <li key={step.id} data-step={step.id} data-faded={step.faded}>
                <span className="home-ladder-label">{step.label}</span>
                <strong>{step.value}</strong>
              </li>
            ))}
            <li className="home-ladder-tip">
              <InfoTip text={p.forecastNote} />
            </li>
          </ol>
        </div>
      </div>
      {tiles.length === 0 ? (
        <p className="aside">{p.noRows}</p>
      ) : (
        <TileGrid tiles={tiles} onFixNow={onFixNow} onFixYourself={onFixYourself} />
      )}
      {forecast.counts.stubborn > 0 && (
        <p className="home-stubborn">{p.stubborn(forecast.counts.stubborn)}</p>
      )}
    </section>
  );
}
