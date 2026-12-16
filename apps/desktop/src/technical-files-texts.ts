// What the window says about technical files of a duel (package 7.7).

import { useSession } from "./Actions";
import type { Lang } from "./i18n";
import type { DuelVerdict, FileVerdict } from "./technical-files.ts";

type Reason = Extract<DuelVerdict, { kind: "decided" }>["reasons"][number];

export interface TechnicalFilesTexts {
  /** The folded group in the list of files. */
  group: (count: number) => string;
  groupHint: string;
  /** The heading of the sentence that says what a file is. */
  whatIsThis: string;
  /** One line about a file, by what decides it; `winner` is the mod's name. */
  line: (verdict: FileVerdict, names: readonly [string, string]) => string;
  /** The short mark in the list of files. */
  mark: (verdict: FileVerdict) => string | null;
  /** The duel as a whole, decided by the rules. */
  duelNotice: (winner: string, reasons: readonly Reason[]) => string;
  take: (winner: string) => string;
  /** After it was taken. */
  settled: (winner: string, reasons: readonly Reason[]) => string;
}

const reasonsEn: Record<Reason, string> = {
  identical: "some files are the same in both mods",
  "menu-text": "menu texts go to the mod with the plugin they belong to",
  "mcm-settings": "MCM settings go to the mod with the plugin they belong to",
  script: "scripts follow the load order",
  dll: "the DLL that fits your game version wins",
};

const reasonsDe: Record<Reason, string> = {
  identical: "manche Dateien sind in beiden Mods gleich",
  "menu-text": "Menütexte gehen an die Mod mit dem Plugin, zu dem sie gehören",
  "mcm-settings": "MCM-Einstellungen gehen an die Mod mit dem Plugin, zu dem sie gehören",
  script: "Skripte folgen der Ladereihenfolge",
  dll: "die DLL, die zu deiner Spielversion passt, gewinnt",
};

const en: TechnicalFilesTexts = {
  group: (count) => `Technical files (${count})`,
  groupHint:
    "Menu texts, settings, scripts and plug-in files: nothing you choose by looking at it.",
  whatIsThis: "What is this?",
  line: (verdict, names) => {
    switch (verdict.kind) {
      case "identical":
        return "Same in both mods: nothing to decide.";
      case "rule":
        return verdict.rule === "script"
          ? `Decided automatically because scripts follow the load order, and the game takes ${names[verdict.side]}'s now.`
          : verdict.rule === "menu-text"
            ? `Decided automatically because this menu text belongs to a plugin of ${names[verdict.side]}.`
            : `Decided automatically because these MCM settings belong to a plugin of ${names[verdict.side]}.`;
      case "dll":
        return `Decided automatically because only ${names[verdict.side]}'s version fits your game version.`;
      case "open":
        return verdict.recommend === null
          ? "No clear answer. Either version works the same for most players; the one the game takes now is fine."
          : `Recommended: ${names[verdict.recommend]}, as the game has it now. Nothing breaks if you leave it.`;
    }
  },
  mark: (verdict) =>
    verdict.kind === "rule" || verdict.kind === "dll"
      ? "decided"
      : verdict.kind === "open" && verdict.recommend !== null
        ? "recommended"
        : null,
  duelNotice: (winner, reasons) =>
    `Nothing here is a matter of taste (${reasons.map((reason) => reasonsEn[reason]).join("; ")}). ${winner} should win.`,
  take: (winner) => `Let ${winner} win`,
  settled: (winner, reasons) =>
    `Decided automatically because ${reasons.map((reason) => reasonsEn[reason]).join("; ")}: ${winner} wins.`,
};

const de: TechnicalFilesTexts = {
  group: (count) => `Technische Dateien (${count})`,
  groupHint:
    "Menütexte, Einstellungen, Skripte und Plugin-Dateien: nichts, was man nach dem Aussehen wählt.",
  whatIsThis: "Was ist das?",
  line: (verdict, names) => {
    switch (verdict.kind) {
      case "identical":
        return "In beiden Mods gleich: nichts zu entscheiden.";
      case "rule":
        return verdict.rule === "script"
          ? `Automatisch entschieden, weil Skripte der Ladereihenfolge folgen und das Spiel jetzt die von ${names[verdict.side]} nimmt.`
          : verdict.rule === "menu-text"
            ? `Automatisch entschieden, weil dieser Menütext zu einem Plugin von ${names[verdict.side]} gehört.`
            : `Automatisch entschieden, weil diese MCM-Einstellungen zu einem Plugin von ${names[verdict.side]} gehören.`;
      case "dll":
        return `Automatisch entschieden, weil nur die Fassung von ${names[verdict.side]} zu deiner Spielversion passt.`;
      case "open":
        return verdict.recommend === null
          ? "Keine klare Antwort. Für die meisten Spieler funktionieren beide gleich; die, die das Spiel jetzt nimmt, ist in Ordnung."
          : `Empfehlung: ${names[verdict.recommend]}, so wie es das Spiel jetzt hat. Es geht nichts kaputt, wenn du es lässt.`;
    }
  },
  mark: (verdict) =>
    verdict.kind === "rule" || verdict.kind === "dll"
      ? "entschieden"
      : verdict.kind === "open" && verdict.recommend !== null
        ? "Empfehlung"
        : null,
  duelNotice: (winner, reasons) =>
    `Hier geht es nicht um Geschmack (${reasons.map((reason) => reasonsDe[reason]).join("; ")}). ${winner} sollte gewinnen.`,
  take: (winner) => `${winner} gewinnen lassen`,
  settled: (winner, reasons) =>
    `Automatisch entschieden, weil ${reasons.map((reason) => reasonsDe[reason]).join("; ")}: ${winner} gewinnt.`,
};

export const technicalFilesTexts: Record<Lang, TechnicalFilesTexts> = { en, de };

/** The texts in the window's language. */
export function useTechnicalFilesTexts(): TechnicalFilesTexts {
  return technicalFilesTexts[useSession().lang];
}
