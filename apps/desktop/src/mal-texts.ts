// What Mal the Rubber Mallet says (ADR 0107): the nudges about what is
// still open, the way to hide Mal, and the switch in the settings. One
// short sentence each; the favourites Mal learned have their texts in
// `preference-texts.ts`.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";
import type { MalMode } from "./mal-mode";

export interface MalTexts {
  /** The name on the mallet, with what waits. */
  label: (count: number) => string;
  /** The title of the panel. */
  title: string;
  /** Where nothing is open. */
  nothing: string;
  /** The nudges. */
  paths: (places: number) => string;
  pathsGo: string;
  patchNew: (name: string, patches: number) => string;
  patchBehind: (name: string, missing: number, patches: number) => string;
  patchGo: string;
  rescan: string;
  rescanGo: string;
  /** A nudge put aside for now. */
  later: string;
  /** The small menu and the choice to hide. */
  hide: string;
  hideTitle: string;
  hideNeeded: string;
  hideAll: string;
  hideCancel: string;
  hideNote: string;
  /** The settings. */
  setting: string;
  settingNote: string;
  mode: Record<MalMode, string>;
}

const en: MalTexts = {
  label: (count) =>
    count === 0
      ? "Mal the Rubber Mallet"
      : `Mal the Rubber Mallet — ${count === 1 ? "1 thing" : `${count} things`} to look at`,
  title: "Mal",
  nothing: "Nothing to look at right now. I'll keep an eye out.",
  paths: (places) =>
    places === 1
      ? `1 place lost its way — look at it.`
      : `${places} places lost their way — look at them.`,
  pathsGo: "Show the paths",
  patchNew: (name, patches) =>
    patches === 1
      ? `“${name}” is not in the game yet — install it so your decisions count.`
      : `${patches} patches are not in the game yet — install them so your decisions count.`,
  patchBehind: (name, missing, patches) =>
    patches === 1
      ? `The game lacks ${missing === 1 ? "1 decision" : `${missing} decisions`} of “${name}” — update it.`
      : `${patches} patches in the game are behind your decisions — update them.`,
  patchGo: "Open the patch",
  rescan: "The setup changed since the last scan — scan again to be sure.",
  rescanGo: "Scan again",
  later: "Not now",
  hide: "Hide Mal…",
  hideTitle: "Hide Mal?",
  hideNeeded: "Only show me when there is something to say",
  hideAll: "Hide me completely",
  hideCancel: "Keep me here",
  hideNote: "You can bring me back in the settings.",
  setting: "Mal the Rubber Mallet",
  settingNote:
    "The small mallet in the corner. It counts what is open: favourites it learned from your decisions, places that lost their way, patches that are not in the game, a scan that is due. It never blocks anything.",
  mode: {
    always: "Always there",
    needed: "Only with something to say",
    hidden: "Hidden",
  },
};

const de: MalTexts = {
  label: (count) =>
    count === 0
      ? "Mal, der Gummihammer"
      : `Mal, der Gummihammer – ${count === 1 ? "1 Sache" : `${count} Sachen`} zum Ansehen`,
  title: "Mal",
  nothing: "Gerade gibt es nichts anzusehen. Ich halte die Augen offen.",
  paths: (places) =>
    places === 1
      ? "1 Ort hat seinen Weg verloren – schau ihn dir an."
      : `${places} Orte haben ihren Weg verloren – schau sie dir an.`,
  pathsGo: "Wege zeigen",
  patchNew: (name, patches) =>
    patches === 1
      ? `„${name}“ ist noch nicht im Spiel – installiere ihn, damit deine Entscheidungen zählen.`
      : `${patches} Patches sind noch nicht im Spiel – installiere sie, damit deine Entscheidungen zählen.`,
  patchBehind: (name, missing, patches) =>
    patches === 1
      ? `Im Spiel fehl${missing === 1 ? "t 1 Entscheidung" : `en ${missing} Entscheidungen`} von „${name}“ – aktualisiere ihn.`
      : `${patches} Patches im Spiel hinken deinen Entscheidungen hinterher – aktualisiere sie.`,
  patchGo: "Patch öffnen",
  rescan: "Das Setup hat sich seit dem letzten Scan geändert – scanne erneut.",
  rescanGo: "Erneut scannen",
  later: "Jetzt nicht",
  hide: "Mal ausblenden …",
  hideTitle: "Mal ausblenden?",
  hideNeeded: "Nur zeigen, wenn es etwas zu sagen gibt",
  hideAll: "Ganz ausblenden",
  hideCancel: "Mal bleibt hier",
  hideNote: "In den Einstellungen kannst du Mal wieder holen.",
  setting: "Mal, der Gummihammer",
  settingNote:
    "Der kleine Hammer in der Ecke. Er zählt, was offen ist: Favoriten, die er aus deinen Entscheidungen gelernt hat, Orte, die ihren Weg verloren haben, Patches, die nicht im Spiel sind, ein fälliger Scan. Er blockiert nie etwas.",
  mode: {
    always: "Immer da",
    needed: "Nur wenn es etwas zu sagen gibt",
    hidden: "Ausgeblendet",
  },
};

export const malTexts: Record<Lang, MalTexts> = { en, de };

export function useMalTexts(): MalTexts {
  return malTexts[useSession().lang];
}
