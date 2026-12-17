import { useSession } from "./Actions";
import type { RenderedReport } from "./generated/rendered-report";
import { versionChangeLines } from "./version-change-lines";
import { versionChangesTexts } from "./version-changes-texts";

/**
 * The names behind the banner about a game or mod update: what no longer
 * fits and what was updated. They live in the drawer with everything that
 * is open, so the banner itself can stay at counts.
 */
export function VersionChangesNames({ report }: { report: RenderedReport }) {
  const { lang } = useSession();
  const v = versionChangesTexts[lang];
  if (report.versionChanges == null) {
    return null;
  }
  const lines = versionChangeLines(report);
  if (lines.unfit.length === 0 && lines.foundation.length === 0 && lines.updated.length === 0) {
    return null;
  }
  return (
    <section className="version-names">
      <h3>{v.namesTitle}</h3>
      {lines.foundation.length > 0 && (
        <ul>
          {lines.foundation.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      )}
      {lines.unfit.length > 0 && (
        <>
          <h4>{v.unfit(lines.unfit.length)}</h4>
          <ul>
            {lines.unfit.map((line, index) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: a name can repeat.
              <li key={`${line}:${index}`}>{line}</li>
            ))}
          </ul>
        </>
      )}
      {lines.updated.length > 0 && (
        <>
          <h4>{v.details}</h4>
          <ul>
            {lines.updated.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        </>
      )}
    </section>
  );
}
