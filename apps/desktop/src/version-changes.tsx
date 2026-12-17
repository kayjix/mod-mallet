import { useState } from "react";
import { useSession } from "./Actions";
import type { RenderedReport } from "./generated/rendered-report";
import { InfoTip } from "./info-tip";
import { versionChangeLines } from "./version-change-lines";
import { versionChangesTexts } from "./version-changes-texts";
import "./version-changes.css";

/** Where the change the banner was put away for is kept, per viewer and per game. */
const DISMISSED_KEY = "mod-mallet.version-changes.dismissed";

function storageKeyOf(game: string): string {
  return `${DISMISSED_KEY}.${game}`;
}

function dismissedKey(game: string): string | null {
  try {
    return window.localStorage.getItem(storageKeyOf(game));
  } catch {
    return null;
  }
}

function rememberDismissed(game: string, key: string) {
  try {
    window.localStorage.setItem(storageKeyOf(game), key);
  } catch {
    // Only a convenience: the banner comes back on the next start.
  }
}

/**
 * What a game or mod update changed since the last scan, and what of it no
 * longer fits, as one line under the overview's head (ADR 0079). Nothing is
 * decided here: the tasks say what to do about each plugin.
 */
export function VersionChanges({
  report,
  onTasks,
}: {
  report: RenderedReport;
  onTasks: () => void;
}) {
  const { lang, game } = useSession();
  const v = versionChangesTexts[lang];
  const changes = report.versionChanges;
  const key =
    changes == null
      ? null
      : `${changes.noticed}:${changes.game?.to ?? ""}:${(changes.unfit ?? []).join(",")}`;
  const [dismissed, setDismissed] = useState(() => dismissedKey(game));

  if (changes == null || key === null || dismissed === key) {
    return null;
  }

  const lines = versionChangeLines(report);
  const date =
    changes.since === 0
      ? null
      : new Date(changes.since * 1000).toLocaleDateString(lang, {
          day: "numeric",
          month: "long",
        });
  const what = [
    changes.game == null ? null : v.game(changes.game.from, changes.game.to),
    changes.extender == null ? null : v.extender(changes.extender.from, changes.extender.to),
    (changes.plugins ?? []).length > 0 ? v.plugins((changes.plugins ?? []).length) : null,
    (changes.mods ?? []).length > 0 ? v.mods((changes.mods ?? []).length) : null,
  ].filter((part): part is string => part !== null);
  const broken = lines.broken;

  // One line in player words; the names are in the drawer with everything that is open.
  const tip = [
    broken ? v.waitNote : null,
    lines.foundation.length > 0 ? v.foundation(lines.foundation.length) : null,
    lines.unfit.length > 0 ? v.unfit(lines.unfit.length) : null,
  ]
    .filter((line): line is string => line !== null)
    .join(" ");

  return (
    <div className="version-changes" data-tone={broken ? "error" : "ok"} role="status">
      <span className="version-changes-text">
        {v.since(date)}: {what.join(", ")}.{!broken && ` ${v.allFit}`}
      </span>
      {tip !== "" && <InfoTip text={tip} />}
      <span className="version-changes-actions">
        {broken && (
          <button type="button" className="small quiet" onClick={onTasks}>
            {v.toTasks}
          </button>
        )}
        <button
          type="button"
          className="small quiet"
          onClick={() => {
            rememberDismissed(game, key);
            setDismissed(key);
          }}
        >
          {v.dismiss}
        </button>
      </span>
    </div>
  );
}
