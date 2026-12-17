import {
  ClipboardCheck,
  Files,
  Hammer,
  MapPinned,
  Route,
  Search,
  TriangleAlert,
} from "lucide-react";
import type { ReactNode } from "react";
import { useSession } from "./Actions";
import type { Forecast } from "./forecast";
import { promisesMore } from "./forecast";
import { testPlaceTexts } from "./game-check-tests-texts";
import { usePromiseTexts } from "./overview-promise-texts";
import { Icon } from "./ui/icon";
import { useOverviewHomeTexts } from "./use-home-texts";

/** The two promises of the overview: fix everything with one click, or just one thing. */
export function PromiseCards({
  forecast,
  continueAt,
  onFixMine,
  onFixOne,
  onContinue,
}: {
  forecast: Forecast;
  /** The step Step by step stands at, where a run is under way. */
  continueAt: string | null;
  onFixMine: () => void;
  onFixOne: () => void;
  onContinue: () => void;
}) {
  const p = usePromiseTexts();
  const h = useOverviewHomeTexts();
  return (
    <div className="home-promises">
      <div className="home-promise-column">
        <button
          type="button"
          className="home-promise"
          data-primary="true"
          title={h.fixMineHint}
          onClick={onFixMine}
        >
          <Icon of={Hammer} size={28} />
          <span className="home-promise-text">
            <strong>{h.fixMine}</strong>
            <span>
              {p.fixMineBody(forecast.now, promisesMore(forecast) ? forecast.oneClick : null)}
            </span>
          </span>
        </button>
        {continueAt !== null && (
          <button type="button" className="quiet small" onClick={onContinue}>
            {p.continueAt(continueAt)}
          </button>
        )}
      </div>
      <button type="button" className="home-promise" title={h.fixOneHint} onClick={onFixOne}>
        <Icon of={Search} size={28} />
        <span className="home-promise-text">
          <strong>{h.fixOne}</strong>
          <span>{p.fixOneBody}</span>
        </span>
      </button>
    </div>
  );
}

/** What waits for the user, as tiles; only what there is to do. */
export interface Wait {
  id: "spots" | "files" | "paths" | "checks" | "notFine";
  count: number;
  onOpen: () => void;
}

const ICONS: Record<Wait["id"], ReactNode> = {
  spots: <Icon of={MapPinned} size={22} />,
  files: <Icon of={Files} size={22} />,
  paths: <Icon of={Route} size={22} />,
  checks: <Icon of={ClipboardCheck} size={22} />,
  notFine: <Icon of={TriangleAlert} size={22} />,
};

/** The tiles of what waits for the user, each leading to its page, and the quiet way to everything. */
export function WaitTiles({ waits, onEverything }: { waits: Wait[]; onEverything: () => void }) {
  const p = usePromiseTexts();
  const { lang } = useSession();
  const label: Record<Wait["id"], string> = {
    spots: p.waitSpots,
    files: p.waitFiles,
    paths: p.waitPaths,
    checks: p.waitChecks,
    notFine: testPlaceTexts[lang].waitNotFine,
  };
  const shown = waits.filter((wait) => wait.count > 0);
  return (
    <section className="panel home-waits" aria-label={p.waitsTitle}>
      <div className="home-waits-head">
        <h3>{p.waitsTitle}</h3>
        <button type="button" className="quiet small home-everything" onClick={onEverything}>
          {p.everything}
        </button>
      </div>
      {shown.length === 0 ? (
        <p className="aside">{p.waitsNothing}</p>
      ) : (
        <div className="home-wait-tiles">
          {shown.map((wait) => (
            <button
              type="button"
              key={wait.id}
              className="home-wait"
              title={label[wait.id]}
              onClick={wait.onOpen}
            >
              {ICONS[wait.id]}
              <strong>{wait.count}</strong>
              <span>{label[wait.id]}</span>
            </button>
          ))}
        </div>
      )}
    </section>
  );
}
