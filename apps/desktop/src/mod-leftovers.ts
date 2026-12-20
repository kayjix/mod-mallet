// Mods of which little is left once the patch hides what was decided
// (ADR 0043). Pure, so that a script can test it.

import type { RenderedReport } from "./generated/rendered-report";

/** A mod of which, after the decisions, little is left in the game. */
export interface Leftover {
  mod: string;
  total: number;
  left: number;
}

/** Below this share of its objects left, and no more than {@link FEW_LEFT}, a mod may go. */
const SMALL_SHARE = 0.15;
const FEW_LEFT = 30;

/** A name for comparing a mod's name with a plugin's file name. */
export const plain = (name: string) =>
  name
    .toLowerCase()
    .replace(/\.(esp|esm|esl)$/, "")
    .replace(/[^a-z0-9]/g, "");

/** The plugin of a key from `matchKey`. */
const pluginOfKey = (key: string) => key.slice(0, key.lastIndexOf(":"));

/**
 * The mods of which little is left once the patch hides what was decided:
 * from the suggestions about whole mods (ADR 0043), which know how many
 * objects a mod places and whether it has rooms of its own. A mod with
 * rooms of its own is never named; nor one whose plugin cannot be told.
 * A plugin belongs to a mod only where the two names are the same once
 * case, the file ending and punctuation are left out; a name that merely
 * contains the other does not count (two mods may share a stem).
 */
export function leftoversOf(report: RenderedReport, hidden: Set<string>): Leftover[] {
  const plugins = new Set(
    report.map.spots.flatMap((spot) => (spot.parts ?? []).map((part) => part.plugin)),
  );
  const found: Leftover[] = [];
  for (const { finding } of report.findings) {
    if (finding.kind !== "mods.collides-widely") {
      continue;
    }
    const mod = finding.args.mod;
    const total = Number(finding.args.total ?? 0);
    const interiors = Number(finding.args.interiors ?? 0);
    if (typeof mod !== "string" || total <= 0 || interiors > 0) {
      continue;
    }
    const name = plain(mod);
    const own = [...plugins].filter((plugin) => {
      const candidate = plain(plugin);
      return candidate !== "" && candidate === name;
    });
    if (own.length === 0) {
      continue;
    }
    const lower = new Set(own.map((plugin) => plugin.toLowerCase()));
    const gone = [...hidden].filter((key) => lower.has(pluginOfKey(key))).length;
    const left = Math.max(0, total - gone);
    if (gone > 0 && left <= FEW_LEFT && left / total <= SMALL_SHARE) {
      found.push({ mod, total, left });
    }
  }
  return found;
}
