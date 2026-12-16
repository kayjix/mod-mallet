import { useState } from "react";
import { useSession } from "./Actions";
import type { RenderedFinding, RenderedReport } from "./generated/rendered-report";
import { Disclosure } from "./ui/disclosure";
import { versionChangesTexts } from "./version-changes-texts";
import "./version-changes.css";

/** The kinds that say one script extender plugin no longer fits (ADR 0079). */
const PLUGIN_KINDS = new Set([
  "versions.plugin-wrong-game",
  "versions.plugin-needs-newer-game",
  "versions.plugin-before-anniversary",
  "versions.plugin-needs-newer-extender",
  "extender.plugin-incompatible",
]);

/** The kinds that say the script extender or its library does not fit. */
const FOUNDATION_KINDS = new Set([
  "versions.extender-lacks-game",
  "versions.address-library-lacks-game",
  "versions.address-library-missing",
]);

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
 * longer fits, at the top of the overview (ADR 0079). Nothing is decided
 * here: the tasks say what to do about each plugin.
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

  const unfit: RenderedFinding[] = report.findings.filter((rendered) =>
    PLUGIN_KINDS.has(rendered.finding.kind),
  );
  const foundation = report.findings.filter((rendered) =>
    FOUNDATION_KINDS.has(rendered.finding.kind),
  );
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
  const broken = unfit.length > 0 || foundation.length > 0;
  const updated = [
    ...(changes.plugins ?? []).map((step) => `${step.file}: ${step.from} → ${step.to}`),
    ...(changes.mods ?? []).map((step) => `${step.mod.name}: ${step.from} → ${step.to}`),
  ];

  const more = foundation.length > 0 || unfit.length > 0 || updated.length > 0;
  return (
    <section className="panel version-changes" data-tone={broken ? "error" : "ok"}>
      <div className="version-changes-head">
        <h2 title={broken ? v.waitNote : undefined}>
          {v.since(date)}: {what.join(", ")}.{!broken && ` ${v.allFit}`}
        </h2>
        <div className="version-changes-actions">
          {broken && (
            <button type="button" className="primary small" onClick={onTasks}>
              {v.toTasks}
            </button>
          )}
          <button
            type="button"
            className="small"
            onClick={() => {
              rememberDismissed(game, key);
              setDismissed(key);
            }}
          >
            {v.dismiss}
          </button>
        </div>
      </div>
      {more && (
        <Disclosure title={broken ? v.unfit(unfit.length) : v.details}>
          {foundation.map((rendered) => (
            <p key={rendered.finding.id} className="version-changes-foundation">
              {rendered.headline}
            </p>
          ))}
          {unfit.length > 0 && (
            <ul className="version-changes-list">
              {unfit.map((rendered) => (
                <li key={rendered.finding.id}>
                  <strong>{rendered.headline}</strong>
                  {rendered.finding.provider != null && (
                    <span className="version-changes-mod"> · {rendered.finding.provider.name}</span>
                  )}
                </li>
              ))}
            </ul>
          )}
          {updated.length > 0 && (
            <ul className="version-changes-updated">
              {updated.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          )}
        </Disclosure>
      )}
    </section>
  );
}
