// The words of watching the setup (ADR 0120): the line while a part of the
// report is read again, what that changed, and the setting.

import type { ScanProgress } from "./generated/scan-progress";
import type { Lang } from "./i18n";
import { scanStepLine } from "./scan-progress";
import type { RecheckMode } from "./setup-watch";

interface WatchTexts {
  /** "Updating…", before the step is known. */
  updating: string;
  /** What a re-check changed. */
  updated: (added: number, gone: number) => string;
  setting: string;
  settingNote: string;
  modes: Record<RecheckMode, string>;
}

const watchTexts: Record<Lang, WatchTexts> = {
  en: {
    updating: "Updating",
    updated: (added, gone) => {
      const parts: string[] = [];
      if (added > 0) {
        parts.push(`${added} new ${added === 1 ? "finding" : "findings"}`);
      }
      if (gone > 0) {
        parts.push(`${gone} ${gone === 1 ? "finding" : "findings"} gone`);
      }
      return `Updated: ${parts.join(", ")}.`;
    },
    setting: "Re-check after changes",
    settingNote:
      "When your setup changes, for example after Vortex deploys, Mod Mallet waits until it is quiet and reads only what the change touches. Automatic does it by itself, Ask lets Mal say so and you decide, Off leaves it to the scan button.",
    modes: { auto: "Automatic", ask: "Ask me", off: "Off" },
  },
  de: {
    updating: "Wird aktualisiert",
    updated: (added, gone) => {
      const parts: string[] = [];
      if (added > 0) {
        parts.push(`${added} ${added === 1 ? "neuer Befund" : "neue Befunde"}`);
      }
      if (gone > 0) {
        parts.push(`${gone} ${gone === 1 ? "Befund" : "Befunde"} weg`);
      }
      return `Aktualisiert: ${parts.join(", ")}.`;
    },
    setting: "Nach Änderungen neu prüfen",
    settingNote:
      "Wenn sich dein Setup ändert, zum Beispiel nachdem Vortex bereitgestellt hat, wartet Mod Mallet, bis es ruhig ist, und liest nur neu, was die Änderung berührt. Automatisch macht das von selbst, Nachfragen lässt Mal es sagen und du entscheidest, Aus überlässt es dem Scan-Knopf.",
    modes: { auto: "Automatisch", ask: "Nachfragen", off: "Aus" },
  },
};

/** The texts of watching the setup, in `lang`. */
export function watchTextsOf(lang: Lang): WatchTexts {
  return watchTexts[lang];
}

/** The line shown while parts of the report are read again: "Updating… Checking your setup". */
export function updateLine(progress: ScanProgress | null, lang: Lang): string {
  const base = `${watchTexts[lang].updating}…`;
  return progress === null ? base : `${base} ${scanStepLine(progress, lang)}`;
}

/** What a re-check changed, in a sentence. */
export function updatedNote(changed: { added: number; gone: number }, lang: Lang): string {
  return watchTexts[lang].updated(changed.added, changed.gone);
}
