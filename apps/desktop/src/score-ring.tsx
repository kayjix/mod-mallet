import { useOverviewTexts } from "./overview-texts";

/** The score as a ring that fills up to it. */
export function ScoreRing({ score }: { score: number }) {
  const o = useOverviewTexts();
  const radius = 42;
  const length = 2 * Math.PI * radius;
  return (
    <div className="score-ring" role="img" aria-label={`${score} ${o.scoreOf}`}>
      <svg viewBox="0 0 100 100" aria-hidden="true">
        <circle className="score-track" cx="50" cy="50" r={radius} />
        <circle
          className="score-fill"
          cx="50"
          cy="50"
          r={radius}
          strokeDasharray={`${(length * score) / 100} ${length}`}
          transform="rotate(-90 50 50)"
        />
      </svg>
      <span className="score-value">
        <strong>{score}</strong>
        <span>{o.scoreOf}</span>
      </span>
    </div>
  );
}
