// The strip under the run of "Mallet your world": what was judged, what was
// repaired, what was not judged and why, and what Mod Mallet cannot repair
// yet. Four rows of chips, every chip a count with a tooltip; the module
// carries no paragraphs. It is what tells the user that the work is not
// done everywhere yet.

import { useSession } from "./Actions";
import type { WorldCoverage } from "./generated/world-module";
import { InfoTip } from "./info-tip";
import { pathsWorldCoverageTexts } from "./paths-world-coverage-texts";
import { Chip } from "./ui/kit";
import { coverageSections } from "./world-coverage";

export function WorldCoverageStrip({
  coverage,
  failed,
  kept,
  offered,
}: {
  coverage: WorldCoverage;
  failed: number;
  kept: number;
  offered: number;
}) {
  const { lang } = useSession();
  const w = pathsWorldCoverageTexts[lang];
  const sections = coverageSections({ coverage, failed, kept, offered }, w);
  return (
    <section className="world-coverage" aria-label={w.label}>
      {sections.map((section) => (
        <div key={section.id} className="world-coverage-row">
          <span className="world-coverage-label">
            {section.label} <InfoTip text={section.hint} />
          </span>
          <span className="world-coverage-chips">
            {section.chips.length === 0 ? (
              <span className="world-quiet">{w.none}</span>
            ) : (
              section.chips.map((chip) => (
                <Chip key={chip.id} tone={chip.tone} title={chip.hint}>
                  {chip.label}
                </Chip>
              ))
            )}
          </span>
        </div>
      ))}
    </section>
  );
}
