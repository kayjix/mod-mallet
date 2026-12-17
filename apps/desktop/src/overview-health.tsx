import type { Forecast } from "./forecast";
import type { Health } from "./health";
import { InfoTip } from "./info-tip";
import { usePromiseTexts } from "./overview-promise-texts";
import { useOverviewTexts } from "./overview-texts";
import { ScoreRing } from "./score-ring";

/**
 * The health of the setup, large: the ring with the verdict in words, and
 * under it the forecast ladder (now, after one click, with your help) with
 * at most three sorts of problems in player words, without mod names.
 */
export function OverviewHealth({ health, forecast }: { health: Health; forecast: Forecast }) {
  const o = useOverviewTexts();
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
      {forecast.rows.length === 0 ? (
        <p className="aside">{p.noRows}</p>
      ) : (
        <ul className="home-rows">
          {forecast.rows.map((row) => (
            <li key={row.key}>
              <span className="home-row-title">
                {row.kind === "open-spots"
                  ? p.rowSpots
                  : row.kind === "waiting-spots"
                    ? p.rowWaiting
                    : row.title}
              </span>
              <span className="home-row-count">{p.rowCount(row.now.count, row.after.count)}</span>
              <span className="home-row-points">
                {p.rowPoints(Math.round(row.now.points), Math.round(row.after.points))}
              </span>
            </li>
          ))}
        </ul>
      )}
      {forecast.counts.stubborn > 0 && (
        <p className="home-stubborn">{p.stubborn(forecast.counts.stubborn)}</p>
      )}
    </section>
  );
}
