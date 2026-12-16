// Answers to the questions per pair of mods and area, kept as rules with a
// region: "Lux Via over JK's around Whiterun" outlives the scan
// that asked. After a new scan the open places of that region are offered
// the answer again; taking it is the same careful function as answering
// the question. A rule is no decision: it sits in the patch book beside the
// decisions and changes nothing in the game by itself. Pure, so that a
// script can test it.

import type { PairRule, PatchBook } from "./generated/patch-book";
import type { PairArea } from "./pair-areas.ts";

/** The identity of a rule: the two mods and the region, in an order that does not depend on the load order. */
export function ruleId(mods: readonly [string, string], area: string): string {
  const sorted = [...mods].map((mod) => mod.toLowerCase()).sort();
  return `${sorted.join("|")}|${area.toLowerCase()}`;
}

/** The rule an answer to `group`'s question makes; `prefer` null keeps both. */
export function ruleOf(group: PairArea, prefer: string | null): PairRule {
  const mods = [...group.mods].sort((a, b) => a.localeCompare(b)) as [string, string];
  return {
    id: ruleId(mods, group.area.key),
    mods,
    prefer,
    area: group.area.key,
    world: group.area.world,
    near: group.area.near,
  };
}

/** The book with `rule` kept; an older rule of the same pair and region is replaced. */
export function withRule(book: PatchBook, rule: PairRule): PatchBook {
  const others = (book.pairRules ?? []).filter((each) => each.id !== rule.id);
  return { ...book, pairRules: [...others, rule] };
}

/** The book without the rule `id`. */
export function withoutRule(book: PatchBook, id: string): PatchBook {
  const rules = (book.pairRules ?? []).filter((each) => each.id !== id);
  if (rules.length === (book.pairRules ?? []).length) {
    return book;
  }
  const { pairRules: _gone, ...rest } = book;
  return rules.length === 0 ? rest : { ...book, pairRules: rules };
}

/** A rule that applies to open places of a scan. */
export interface RuleHit {
  rule: PairRule;
  /** The question of the same pair and region, whose open places the rule answers. */
  group: PairArea;
  /** The mod to keep there; null to keep both. */
  prefer: string | null;
}

/**
 * The rules that apply to the questions of this scan: those of the same
 * pair of mods in the same region, whose preferred mod is one of the two
 * (a rule for a mod that is gone does not apply).
 */
export function hitsOf(rules: readonly PairRule[], groups: readonly PairArea[]): RuleHit[] {
  const byId = new Map(rules.map((rule) => [rule.id, rule]));
  const hits: RuleHit[] = [];
  for (const group of groups) {
    const rule = byId.get(ruleId(group.mods, group.area.key));
    if (rule === undefined) {
      continue;
    }
    const prefer = rule.prefer ?? null;
    const known =
      prefer === null || group.mods.some((mod) => mod.toLowerCase() === prefer.toLowerCase());
    if (known) {
      hits.push({ rule, group, prefer });
    }
  }
  return hits;
}

/** The mod a rule keeps, in the spelling of the group's mods; null to keep both. */
export function preferredIn(hit: RuleHit): string | null {
  const prefer = hit.prefer;
  if (prefer === null) {
    return null;
  }
  return hit.group.mods.find((mod) => mod.toLowerCase() === prefer.toLowerCase()) ?? null;
}
