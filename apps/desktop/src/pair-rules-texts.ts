// The texts of the pair rules: answers to a question per pair of
// mods and area, kept with the region, in every language.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";

export interface PairRuleTexts {
  /** The tick under a question: keep the answer as a rule. */
  remember: string;
  rememberHint: string;
  /** The panel of rules that apply to the open places of this scan. */
  title: (count: number) => string;
  intro: string;
  /** One rule in words: "Lux Via over JK's around Whiterun". */
  rule: (prefer: string | null, mods: [string, string], where: string) => string;
  /** The region of a rule. */
  where: (near: string | null, inside: boolean, world: string | null) => string;
  /** How many open places a rule applies to. */
  hits: (places: number) => string;
  apply: string;
  applyOne: string;
  remove: string;
  /** What taking the rules did. */
  applied: (places: number, kept: number) => string;
  /** The list of every rule kept, also those without open places. */
  kept: (count: number) => string;
}

const en: PairRuleTexts = {
  remember: "Remember this answer as a rule for this area",
  rememberHint:
    "After a new scan, the open places of these two mods in this area are offered the same answer again. Nothing is decided without your click.",
  title: (count) => (count === 1 ? "1 rule of yours applies" : `${count} rules of yours apply`),
  intro:
    "You answered these pairs before. After the new scan they have open places again; each rule is applied only when you say so.",
  rule: (prefer, mods, where) =>
    prefer === null
      ? `Keep both ${mods[0]} and ${mods[1]} ${where}`
      : `${prefer} over ${mods.find((mod) => mod !== prefer) ?? mods[1]} ${where}`,
  where: (near, inside, world) =>
    inside
      ? "in closed spaces"
      : near !== null
        ? `around ${near}`
        : world !== null
          ? `in ${world}`
          : "everywhere",
  hits: (places) => (places === 1 ? "1 open place" : `${places} open places`),
  apply: "Apply the rules",
  applyOne: "Apply",
  remove: "Forget rule",
  applied: (places, kept) =>
    `${places === 1 ? "1 place" : `${places} places`} decided by your rules${kept > 0 ? `, ${kept === 1 ? "1 pair" : `${kept} pairs`} kept as they are` : ""}.`,
  kept: (count) => (count === 1 ? "1 rule kept" : `${count} rules kept`),
};

const de: PairRuleTexts = {
  remember: "Diese Antwort als Regel für diese Gegend merken",
  rememberHint:
    "Nach einem neuen Scan wird dieselbe Antwort für die offenen Orte dieser beiden Mods in dieser Gegend wieder angeboten. Ohne deinen Klick wird nichts entschieden.",
  title: (count) => (count === 1 ? "1 Regel von dir gilt" : `${count} Regeln von dir gelten`),
  intro:
    "Diese Paare hast du schon einmal beantwortet. Nach dem neuen Scan haben sie wieder offene Orte; jede Regel wird nur angewendet, wenn du es sagst.",
  rule: (prefer, mods, where) =>
    prefer === null
      ? `${mods[0]} und ${mods[1]} beide behalten ${where}`
      : `${prefer} vor ${mods.find((mod) => mod !== prefer) ?? mods[1]} ${where}`,
  where: (near, inside, world) =>
    inside
      ? "in geschlossenen Räumen"
      : near !== null
        ? `rund um ${near}`
        : world !== null
          ? `in ${world}`
          : "überall",
  hits: (places) => (places === 1 ? "1 offener Ort" : `${places} offene Orte`),
  apply: "Regeln anwenden",
  applyOne: "Anwenden",
  remove: "Regel vergessen",
  applied: (places, kept) =>
    `${places === 1 ? "1 Ort" : `${places} Orte`} nach deinen Regeln entschieden${kept > 0 ? `, ${kept === 1 ? "1 Paar" : `${kept} Paare`} bleiben, wie sie sind` : ""}.`,
  kept: (count) => (count === 1 ? "1 Regel gemerkt" : `${count} Regeln gemerkt`),
};

export const pairRuleTexts: Record<Lang, PairRuleTexts> = { en, de };

/** The texts in the window's language. */
export function usePairRuleTexts(): PairRuleTexts {
  return pairRuleTexts[useSession().lang];
}
