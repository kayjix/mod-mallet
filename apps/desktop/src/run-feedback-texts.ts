// The words a run uses to say what it does now, what closing it does and how
// to stop it, in every language (overview-and-tasks R1 to R3).

import type { Lang } from "./i18n";
import type { PhaseWords } from "./run-feedback";

export interface RunFeedbackTexts extends PhaseWords {
  /** The tooltip of the close button of a run that works. */
  closeKeepsRunning: string;
  /** The tooltip of the close button of a run that is over. */
  closeResult: string;
  stop: string;
  /** The tooltip of the stop button. */
  stopHint: string;
  /** The tooltip of the stop button while the patch is written, which cannot be interrupted. */
  stopLast: string;
  stopSure: string;
  stopYes: string;
  stopNo: string;
  stopping: string;
  stopped: string;
  /** Said at the top of a panel opened again on a run that goes on. */
  sameRun: string;
  /** The small sign that a run works, which opens its panel. */
  runningSign: string;
  runningSignShort: string;
}

const en: RunFeedbackTexts = {
  label: {
    ready: "Looking at Vortex and your setup",
    answers: "Carrying out your answers",
    cleanup: "Asking Vortex to clean up",
    settling: "Waiting for Vortex and the next scan",
    files: "Deciding file clashes",
    places: "Deciding places",
    rules: "Applying your rules",
    paths: "Checking paths",
    "patch-moves": "Writing the plugins",
    "patch-paths": "Writing the plugins",
    "patch-read-back": "Reading back the paths",
    "patch-archive": "Packing the patch",
    "patch-asking": "Asking Vortex to install",
    "patch-installing": "Vortex installs the patch",
    "patch-scan": "Looking at what Vortex changed",
    "patch-switch-on": "Switching the patch on in Vortex",
    "patch-load-last": "Loading the patch last",
    check: "Checking the result",
  },
  count: (done, of) => `${done} of ${of}`,
  seconds: (seconds) => `${seconds} s`,
  minutes: (minutes, seconds) => `${minutes} min ${String(seconds).padStart(2, "0")} s`,
  closeKeepsRunning: "Runs on in the background",
  closeResult: "Close",
  stop: "Stop",
  stopLast: "The patch is being written and installed; this last step cannot be stopped.",
  stopHint:
    "Ends the run after the step it is in. What is already done stays and can be taken back.",
  stopSure: "Stop now? What was already handed to Vortex stays until you take the run back.",
  stopYes: "Stop the run",
  stopNo: "Keep running",
  stopping: "Stopping after this step…",
  stopped: "The run was stopped. What was done so far is listed here.",
  sameRun: "This is the run that is going, not a new one.",
  runningSign: "A run is going on. Open it",
  runningSignShort: "Running",
};

const de: RunFeedbackTexts = {
  label: {
    ready: "Vortex und dein Setup werden angesehen",
    answers: "Deine Antworten werden umgesetzt",
    cleanup: "Vortex wird zum Aufräumen gebeten",
    settling: "Warten auf Vortex und die nächste Prüfung",
    files: "Dateikonflikte werden entschieden",
    places: "Stellen werden entschieden",
    rules: "Deine Regeln werden angewendet",
    paths: "Wege werden geprüft",
    "patch-moves": "Die Plugins werden geschrieben",
    "patch-paths": "Die Plugins werden geschrieben",
    "patch-read-back": "Die Wege werden zurückgelesen",
    "patch-archive": "Der Patch wird gepackt",
    "patch-asking": "Vortex wird um die Installation gebeten",
    "patch-installing": "Vortex installiert den Patch",
    "patch-scan": "Es wird angesehen, was Vortex geändert hat",
    "patch-switch-on": "Der Patch wird in Vortex eingeschaltet",
    "patch-load-last": "Der Patch wird zuletzt geladen",
    check: "Das Ergebnis wird geprüft",
  },
  count: (done, of) => `${done} von ${of}`,
  seconds: (seconds) => `${seconds} s`,
  minutes: (minutes, seconds) => `${minutes} Min. ${String(seconds).padStart(2, "0")} s`,
  closeKeepsRunning: "Läuft im Hintergrund weiter",
  closeResult: "Schließen",
  stop: "Anhalten",
  stopLast:
    "Der Patch wird geschrieben und installiert; dieser letzte Schritt lässt sich nicht anhalten.",
  stopHint:
    "Beendet den Lauf nach dem Schritt, in dem er ist. Was schon getan ist, bleibt und lässt sich zurücknehmen.",
  stopSure:
    "Jetzt anhalten? Was Vortex schon übergeben wurde, bleibt, bis du den Lauf zurücknimmst.",
  stopYes: "Lauf anhalten",
  stopNo: "Weiterlaufen lassen",
  stopping: "Hält nach diesem Schritt an …",
  stopped: "Der Lauf wurde angehalten. Was bisher getan wurde, steht hier.",
  sameRun: "Das ist der laufende Lauf, kein neuer.",
  runningSign: "Ein Lauf ist im Gang. Öffnen",
  runningSignShort: "Läuft",
};

export const runFeedbackTexts: Record<Lang, RunFeedbackTexts> = { en, de };
