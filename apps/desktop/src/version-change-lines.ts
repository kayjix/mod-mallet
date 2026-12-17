// What a game or mod update changed, split into counts (for the banner's
// tip) and names (for the drawer with everything that is open), as pure
// functions so that they can be tested (ADR 0079).

import type { RenderedFinding, RenderedReport } from "./generated/rendered-report";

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

/** What changed and what no longer fits, with the names. */
export interface VersionChangeLines {
  /** Plugins that no longer fit, by the name of their mod. */
  unfit: string[];
  /** The headlines of what does not fit of the extender and its library. */
  foundation: string[];
  /** Updated plugins and mods as "name: from → to". */
  updated: string[];
  /** True when something no longer fits. */
  broken: boolean;
}

/** The names behind the banner of a version change; empty without a change. */
export function versionChangeLines(report: RenderedReport): VersionChangeLines {
  const changes = report.versionChanges;
  const unfit = report.findings
    .filter((rendered: RenderedFinding) => PLUGIN_KINDS.has(rendered.finding.kind))
    .map((rendered) => rendered.finding.provider?.name ?? rendered.headline);
  const foundation = report.findings
    .filter((rendered) => FOUNDATION_KINDS.has(rendered.finding.kind))
    .map((rendered) => rendered.headline);
  const updated =
    changes == null
      ? []
      : [
          ...(changes.plugins ?? []).map((step) => `${step.file}: ${step.from} → ${step.to}`),
          ...(changes.mods ?? []).map((step) => `${step.mod.name}: ${step.from} → ${step.to}`),
        ];
  return { unfit, foundation, updated, broken: unfit.length > 0 || foundation.length > 0 };
}
