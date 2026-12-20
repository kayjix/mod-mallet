// The texts of Step by step's start, its two modes, the questions per
// pair of mods and the automatic run (ADR 0116), in every language.

import { useSession } from "./Actions";
import type { AutoStep, LeftWhy } from "./automatic-plan";
import type { Lang } from "./i18n";

export interface StepModesTexts {
  /** The start: which patch. */
  patchTitle: string;
  patchIntro: string;
  current: (name: string) => string;
  holds: (counts: {
    spots: number;
    objects: number;
    moves: number;
    paths: number;
    files: number;
  }) => string;
  holdsNothing: string;
  stateInGame: string;
  stateSwitchedOff: string;
  stateNotInstalled: string;
  workOn: (name: string) => string;
  workOnHint: string;
  newPatch: string;
  newPatchHint: string;
  newPatchName: string;
  /** The start: which mode. */
  modeTitle: string;
  guided: string;
  guidedText: string;
  guidedStart: string;
  automatic: string;
  automaticText: string;
  warningTitle: string;
  /** The advice to keep a save, in the details of the warning. */
  warningSave: string;
  warningLook: string;
  warningProblems: string;
  warningUndo: string;
  understood: string;
  automaticStart: string;
  /** The chip above the steps. */
  working: (patch: string, mode: string) => string;
  change: string;
  /** Questions per pair of mods and area. */
  pairsTitle: (count: number) => string;
  pairsIntro: string;
  pairArea: (near: string | null, inside: boolean, world: string | null) => string;
  pairCounts: (places: number, passages: number) => string;
  prefer: (mod: string) => string;
  preferHint: (mod: string, other: string) => string;
  oneByOne: string;
  keepBoth: string;
  keepBothHint: string;
  keptBoth: (places: number) => string;
  morePairs: (count: number) => string;
  hidePairs: string;
  /** The automatic run. */
  step: Record<AutoStep, string>;
  stepWaiting: string;
  stepRunning: string;
  stepDone: string;
  stepSkipped: string;
  stepLeft: string;
  patchNotInstalled: string;
  patchFailed: (name: string) => string;
  waitingForVortex: string;
  noLink: string;
  noSwapper: string;
  running: string;
  requests: (count: number) => string;
  duelsDecided: (count: number) => string;
  placesDecided: (count: number) => string;
  placesLeft: (count: number) => string;
  pathsOwn: string;
  pathsLeft: (count: number) => string;
  pathsRepaired: (count: number) => string;
  patchWritten: (name: string) => string;
  patchNothing: string;
  loadedLast: string;
  reportTitle: string;
  score: (before: number, after: number) => string;
  leftTitle: (count: number) => string;
  leftWhy: Record<LeftWhy, string>;
  leftPlaces: (count: number) => string;
  toGuided: string;
  undoRun: string;
  undoRunHint: string;
  undone: (kept: number, without: number) => string;
  undoNotBack: (count: number) => string;
  /** What the page says when a run was asked for but there is no patch to write to. */
  noPatchToRun: string;
  writeAgainAfterUndo: string;
  lastRun: (when: string) => string;
  failed: (count: number) => string;
  runFailed: (message: string) => string;
  notStarted: string;
  startRun: string;
  runGoing: string;
  confirmUndo: string;
  keepRun: string;
  notFineInGame: (place: string) => string;
  installFirst: string;
  toPatchPage: string;
  goThere: string;
}

const en: StepModesTexts = {
  patchTitle: "Which patch do you want to work on?",
  patchIntro:
    "Everything you or Mod Mallet decide goes into one patch: a small mod Vortex installs. Switching it off in Vortex takes all of it back.",
  current: (name) => `Your patch now: ${name}`,
  holds: ({ spots, objects, moves, paths, files }) => {
    const parts = [
      spots > 0 ? `${spots} ${spots === 1 ? "spot" : "spots"} decided` : null,
      objects > 0 ? `${objects} ${objects === 1 ? "object" : "objects"} hidden by hand` : null,
      moves > 0 ? `${moves} ${moves === 1 ? "object" : "objects"} moved` : null,
      paths > 0 ? `${paths} ${paths === 1 ? "path" : "paths"} repaired` : null,
      files > 0 ? `${files} ${files === 1 ? "file choice" : "file choices"}` : null,
    ].filter((part): part is string => part !== null);
    return `It holds ${parts.join(", ")}.`;
  },
  holdsNothing: "It holds nothing yet.",
  stateInGame: "It is in the game.",
  stateSwitchedOff: "It is installed, but switched off in Vortex.",
  stateNotInstalled: "It is not installed yet.",
  workOn: (name) => `Work on “${name}”`,
  workOnHint: "What you decide now is added to this patch; what it holds stays.",
  newPatch: "Start a new patch",
  newPatchHint:
    "A new, empty patch. The others stay as they are and keep counting while they are switched on.",
  newPatchName: "Fix my Skyrim",
  modeTitle: "How do you want to go through it?",
  guided: "Guided",
  guidedText:
    "You go through it step by step and decide every question yourself: per pair of mods and area first (“Lux Via or JK's around Whiterun?”), then the places left. Mod Mallet suggests, you choose.",
  guidedStart: "Go through it with me",
  automatic: "Automatic",
  automaticText:
    "Mod Mallet runs every step in the right order and takes what it counts as safe: plugins of mods you switched off, what the game already does, a sort with LOOT, face fixes, files of a mod made for another, places where one mod clearly builds more, and then writes and installs the patch. What is not safe it leaves and lists for you. You see a before and after at the end, and one button takes the whole run back.",
  warningTitle:
    "Mod Mallet decides for you here, and nothing it writes has been tried in the game yet.",
  warningSave: "Keep a save from before the run.",
  warningLook:
    "The game may not look the way you want. Where one mod builds far more at a place, the other's buildings there are hidden, even where you liked them.",
  warningProblems:
    "Decisions are taken for you that may cause problems: a plugin switched off, a mod's file given preference, objects hidden that a quest might want. Mod Mallet keeps what the game needs, but it cannot know everything.",
  warningUndo:
    "Everything the run decides can be taken back with one button. What Vortex was asked is asked back; a sort with LOOT stays.",
  understood: "I understand, and I choose to let Mod Mallet decide",
  automaticStart: "Start the automatic run",
  working: (patch, mode) => `${patch} · ${mode}`,
  change: "Change",
  pairsTitle: (count) =>
    count === 1 ? "1 question per pair of mods" : `${count} questions per pair of mods`,
  pairsIntro:
    "Where two mods build in the same area, decide once for all their places there. Only what may go is hidden; places where characters walk or the game needs a part stay open for you.",
  pairArea: (near, inside, world) =>
    inside ? "inside" : near !== null ? `around ${near}` : `in ${world ?? "the world"}`,
  pairCounts: (places, passages) =>
    `${places} ${places === 1 ? "place" : "places"}${passages > 0 ? `, ${passages} where both build the same` : ""}`,
  prefer: (mod) => `Prefer ${mod} here`,
  preferHint: (mod, other) =>
    `${mod} stays at these places; of ${other} only what may go is hidden.`,
  oneByOne: "Decide place by place",
  keepBoth: "Keep both",
  keepBothHint: "Both stay as they are at these places, and the places count as decided.",
  keptBoth: (places) => (places === 1 ? "Both kept at 1 place." : `Both kept at ${places} places.`),
  morePairs: (count) => `Show ${count} more`,
  hidePairs: "Hide the questions",
  step: {
    ready: "Ready check",
    blockers: "What must be solved first",
    cleanup: "Clean up what is gone",
    installers: "Installers",
    mods: "Whole mods",
    order: "Load order",
    files: "Files",
    places: "Places",
    paths: "Paths",
    patch: "Write and install the patch",
    check: "Check",
  },
  stepWaiting: "waiting",
  stepRunning: "running…",
  stepDone: "done",
  stepSkipped: "nothing to do",
  stepLeft: "left for you",
  patchNotInstalled:
    "The patch was not installed: Mod Mallet is not connected to Vortex, or Base Object Swapper is missing. Install it by hand on the patch page.",
  patchFailed: (name) =>
    `“${name}” was not installed: Vortex did not take the request. Install it by hand on the patch page.`,
  waitingForVortex: "Waiting for Vortex and the next scan…",
  noLink:
    "Mod Mallet is not connected to Vortex (the link is not running in the version this Mod Mallet needs). The run decides only what goes into the patch and lists the rest.",
  noSwapper:
    "Base Object Swapper is not installed, so the patch cannot hide anything yet. The run decides, but does not install the patch.",
  running: "Running…",
  requests: (count) =>
    count === 1 ? "1 request handed to Vortex." : `${count} requests handed to Vortex.`,
  duelsDecided: (count) =>
    count === 1
      ? "1 pair of mods decided about files."
      : `${count} pairs of mods decided about files.`,
  placesDecided: (count) => (count === 1 ? "1 place decided." : `${count} places decided.`),
  placesLeft: (count) => (count === 1 ? "1 place left for you." : `${count} places left for you.`),
  pathsOwn: "The patch repairs the paths over what it hides by itself.",
  pathsLeft: (count) =>
    count === 1
      ? "1 finding about paths between mods is left for the Paths page."
      : `${count} findings about paths between mods are left for the Paths page.`,
  pathsRepaired: (count) =>
    count === 1
      ? "1 place where paths between mods broke gets a repair the check proved safe; the rest is left for the Paths page."
      : `${count} places where paths between mods broke get a repair the check proved safe; the rest is left for the Paths page.`,
  patchWritten: (name) => `“${name}” was written and handed to Vortex to install.`,
  patchNothing: "The patch has nothing to write.",
  loadedLast: "Its plugins are to load last.",
  reportTitle: "Before and after",
  score: (before, after) => `Health ${before} → ${after}`,
  leftTitle: (count) => (count === 1 ? "1 thing left for you" : `${count} things left for you`),
  leftWhy: {
    blocker: "The game or its tools must be updated first",
    installer: "Vortex's installer asks you",
    "whole-mod": "Keep or remove a whole mod: your call",
    "several-plugins": "Switching it off takes several plugins with it",
    "merge-refused": "Merging these doors was refused",
    "no-link": "Vortex is to be asked, and the link is not running",
    taste: "Both mods look good: a matter of taste",
    "by-page": "Look at it on its page",
  },
  leftPlaces: (count) =>
    count === 1 ? "1 place: decide it in Guided" : `${count} places: decide them in Guided`,
  toGuided: "Go on in Guided",
  undoRun: "Undo this run",
  undoRunHint:
    "Takes back every decision of this run and asks Vortex to take back what it was asked. A sort with LOOT stays.",
  undone: (kept, without) =>
    `The run was taken back.${kept > 0 ? ` ${kept} decisions you changed since were kept.` : ""}${
      without > 0 ? ` ${without} requests have no way back (a sort, a deployment).` : ""
    }`,
  noPatchToRun:
    "The run did not start: there is no patch to write to yet. Scan the setup first, then try again.",
  undoNotBack: (count) =>
    count === 1
      ? "1 request could not be taken back and is still in place."
      : `${count} requests could not be taken back and are still in place.`,
  writeAgainAfterUndo:
    "The patch in the game still has the run's decisions: write it again on the patch page.",
  lastRun: (when) => `Last automatic run: ${when}`,
  failed: (count) =>
    count === 1 ? "1 request was not carried out." : `${count} requests were not carried out.`,
  runFailed: (message) => `The run stopped early: ${message}. What was done so far can be undone.`,
  notStarted: "The run has not started.",
  startRun: "Start the run",
  runGoing: "A run is going on. It continues while you look at other pages.",
  keepRun: "Keep it",
  notFineInGame: (place) => `Not fine in the game: ${place}`,
  confirmUndo: "Undo this run? Every decision of it is taken back.",
  installFirst: "The patch is not in the game yet. Install it first, then check it there.",
  toPatchPage: "Open the patch page",
  goThere: "Go there",
};

const de: StepModesTexts = {
  patchTitle: "An welchem Patch möchtest du arbeiten?",
  patchIntro:
    "Alles, was du oder Mod Mallet entscheidet, kommt in einen Patch: eine kleine Mod, die Vortex installiert. Schaltest du sie in Vortex aus, ist alles zurückgenommen.",
  current: (name) => `Dein Patch jetzt: ${name}`,
  holds: ({ spots, objects, moves, paths, files }) => {
    const parts = [
      spots > 0 ? `${spots} ${spots === 1 ? "entschiedene Stelle" : "entschiedene Stellen"}` : null,
      objects > 0
        ? `${objects} ${objects === 1 ? "von Hand ausgeblendetes Objekt" : "von Hand ausgeblendete Objekte"}`
        : null,
      moves > 0 ? `${moves} ${moves === 1 ? "verschobenes Objekt" : "verschobene Objekte"}` : null,
      paths > 0 ? `${paths} ${paths === 1 ? "reparierten Weg" : "reparierte Wege"}` : null,
      files > 0 ? `${files} ${files === 1 ? "Dateiwahl" : "Dateiwahlen"}` : null,
    ].filter((part): part is string => part !== null);
    return `Er enthält ${parts.join(", ")}.`;
  },
  holdsNothing: "Er enthält noch nichts.",
  stateInGame: "Er ist im Spiel.",
  stateSwitchedOff: "Er ist installiert, aber in Vortex ausgeschaltet.",
  stateNotInstalled: "Er ist noch nicht installiert.",
  workOn: (name) => `An „${name}“ arbeiten`,
  workOnHint: "Was du jetzt entscheidest, kommt zu diesem Patch dazu; was er enthält, bleibt.",
  newPatch: "Neuen Patch beginnen",
  newPatchHint:
    "Ein neuer, leerer Patch. Die anderen bleiben, wie sie sind, und zählen weiter, solange sie eingeschaltet sind.",
  newPatchName: "Mein Skyrim reparieren",
  modeTitle: "Wie möchtest du vorgehen?",
  guided: "Geführt",
  guidedText:
    "Du gehst Schritt für Schritt durch und entscheidest jede Frage selbst: erst je Mod-Paar und Gegend („Lux Via oder JK's um Weißlauf?“), dann die übrigen Bereiche. Mod Mallet schlägt vor, du wählst.",
  guidedStart: "Mit mir durchgehen",
  automatic: "Automatisch",
  automaticText:
    "Mod Mallet geht jeden Schritt in der richtigen Reihenfolge durch und nimmt, was es für sicher hält: Plugins von Mods, die du ausgeschaltet hast, was das Spiel schon tut, ein Sortieren mit LOOT, Gesichtskorrekturen, Dateien einer Mod, die für eine andere gemacht ist, Bereiche, in denen eine Mod klar mehr baut, und schreibt und installiert dann den Patch. Was nicht sicher ist, lässt es liegen und listet es dir auf. Am Ende siehst du ein Vorher und Nachher, und ein Knopf nimmt den ganzen Lauf zurück.",
  warningTitle:
    "Mod Mallet entscheidet hier für dich, und nichts, was es schreibt, wurde bisher im Spiel ausprobiert.",
  warningSave: "Behalte einen Spielstand von vor dem Lauf.",
  warningLook:
    "Das Spiel sieht danach vielleicht nicht so aus, wie du es willst. Wo eine Mod an einer Stelle viel mehr baut, werden die Gebäude der anderen dort ausgeblendet, auch wenn sie dir gefallen haben.",
  warningProblems:
    "Es werden Entscheidungen für dich getroffen, die Probleme machen können: ein Plugin ausgeschaltet, die Datei einer Mod bevorzugt, Objekte ausgeblendet, die eine Quest vielleicht braucht. Mod Mallet behält, was das Spiel braucht, aber es kann nicht alles wissen.",
  warningUndo:
    "Alles, was der Lauf entscheidet, lässt sich mit einem Knopf zurücknehmen. Was Vortex gebeten wurde, wird zurückerbeten; ein Sortieren mit LOOT bleibt.",
  understood: "Ich habe verstanden und lasse Mod Mallet bewusst entscheiden",
  automaticStart: "Automatischen Lauf starten",
  working: (patch, mode) => `${patch} · ${mode}`,
  change: "Ändern",
  pairsTitle: (count) => (count === 1 ? "1 Frage je Mod-Paar" : `${count} Fragen je Mod-Paar`),
  pairsIntro:
    "Wo zwei Mods in derselben Gegend bauen, entscheide einmal für alle ihre Bereiche dort. Ausgeblendet wird nur, was gehen darf; Bereiche, in denen Figuren laufen oder das Spiel ein Teil braucht, bleiben für dich offen.",
  pairArea: (near, inside, world) =>
    inside ? "in Innenräumen" : near !== null ? `um ${near}` : `in ${world ?? "der Welt"}`,
  pairCounts: (places, passages) =>
    `${places} ${places === 1 ? "Bereich" : "Bereiche"}${passages > 0 ? `, in ${passages} davon bauen beide dasselbe` : ""}`,
  prefer: (mod) => `Hier ${mod} vorziehen`,
  preferHint: (mod, other) =>
    `${mod} bleibt in diesen Bereichen; von ${other} wird nur ausgeblendet, was gehen darf.`,
  oneByOne: "Bereich für Bereich entscheiden",
  keepBoth: "Beide behalten",
  keepBothHint:
    "Beide bleiben in diesen Bereichen, wie sie sind, und die Bereiche gelten als entschieden.",
  keptBoth: (places) =>
    places === 1 ? "Beide in 1 Bereich behalten." : `Beide in ${places} Bereichen behalten.`,
  morePairs: (count) => `${count} weitere zeigen`,
  hidePairs: "Fragen ausblenden",
  step: {
    ready: "Bereit?",
    blockers: "Was zuerst gelöst sein muss",
    cleanup: "Aufräumen, was weg ist",
    installers: "Installer",
    mods: "Ganze Mods",
    order: "Ladereihenfolge",
    files: "Dateien",
    places: "Bereiche",
    paths: "Wege",
    patch: "Patch schreiben und installieren",
    check: "Prüfen",
  },
  stepWaiting: "wartet",
  stepRunning: "läuft…",
  stepDone: "erledigt",
  stepSkipped: "nichts zu tun",
  stepLeft: "bleibt für dich",
  patchNotInstalled:
    "Der Patch wurde nicht installiert: Mod Mallet ist nicht mit Vortex verbunden, oder Base Object Swapper fehlt. Installiere ihn von Hand auf der Patch-Seite.",
  patchFailed: (name) =>
    `„${name}“ wurde nicht installiert: Vortex hat die Anfrage nicht angenommen. Installiere ihn von Hand auf der Patch-Seite.`,
  waitingForVortex: "Warte auf Vortex und die nächste Prüfung…",
  noLink:
    "Mod Mallet ist nicht mit Vortex verbunden (die Verbindung läuft nicht in der Fassung, die dieses Mod Mallet braucht). Der Lauf entscheidet nur, was in den Patch kommt, und listet den Rest auf.",
  noSwapper:
    "Base Object Swapper ist nicht installiert, deshalb kann der Patch noch nichts ausblenden. Der Lauf entscheidet, installiert den Patch aber nicht.",
  running: "Läuft…",
  requests: (count) =>
    count === 1 ? "1 Anfrage an Vortex gegeben." : `${count} Anfragen an Vortex gegeben.`,
  duelsDecided: (count) =>
    count === 1
      ? "1 Mod-Paar bei den Dateien entschieden."
      : `${count} Mod-Paare bei den Dateien entschieden.`,
  placesDecided: (count) =>
    count === 1 ? "1 Bereich entschieden." : `${count} Bereiche entschieden.`,
  placesLeft: (count) =>
    count === 1 ? "1 Bereich bleibt für dich." : `${count} Bereiche bleiben für dich.`,
  pathsOwn: "Der Patch repariert die Wege über dem, was er ausblendet, selbst.",
  pathsLeft: (count) =>
    count === 1
      ? "1 Befund über Wege zwischen Mods bleibt für die Seite der Wege."
      : `${count} Befunde über Wege zwischen Mods bleiben für die Seite der Wege.`,
  pathsRepaired: (count) =>
    count === 1
      ? "1 Ort, an dem Wege zwischen Mods gebrochen sind, bekommt eine Reparatur, die die Prüfung als sicher bewiesen hat; der Rest bleibt für die Seite der Wege."
      : `${count} Orte, an denen Wege zwischen Mods gebrochen sind, bekommen eine Reparatur, die die Prüfung als sicher bewiesen hat; der Rest bleibt für die Seite der Wege.`,
  patchWritten: (name) => `„${name}“ wurde geschrieben und Vortex zum Installieren gegeben.`,
  patchNothing: "Der Patch hat nichts zu schreiben.",
  loadedLast: "Seine Plugins sollen zuletzt laden.",
  reportTitle: "Vorher und nachher",
  score: (before, after) => `Gesundheit ${before} → ${after}`,
  leftTitle: (count) =>
    count === 1 ? "1 Sache bleibt für dich" : `${count} Sachen bleiben für dich`,
  leftWhy: {
    blocker: "Das Spiel oder seine Werkzeuge müssen zuerst aktualisiert werden",
    installer: "Der Installer von Vortex fragt dich",
    "whole-mod": "Eine ganze Mod behalten oder entfernen: deine Wahl",
    "several-plugins": "Ausschalten nimmt mehrere Plugins mit",
    "merge-refused": "Das Zusammenführen dieser Türen wurde abgelehnt",
    "no-link": "Vortex muss gebeten werden, und die Verbindung läuft nicht",
    taste: "Beide Mods sehen gut aus: Geschmackssache",
    "by-page": "Sieh es dir auf seiner Seite an",
  },
  leftPlaces: (count) =>
    count === 1
      ? "1 Bereich: entscheide ihn im geführten Modus"
      : `${count} Bereiche: entscheide sie im geführten Modus`,
  toGuided: "Geführt weitermachen",
  undoRun: "Diesen Lauf zurücknehmen",
  undoRunHint:
    "Nimmt jede Entscheidung dieses Laufs zurück und bittet Vortex, zurückzunehmen, worum es gebeten wurde. Ein Sortieren mit LOOT bleibt.",
  undone: (kept, without) =>
    `Der Lauf wurde zurückgenommen.${kept > 0 ? ` ${kept} Entscheidungen, die du seitdem geändert hast, bleiben.` : ""}${
      without > 0
        ? ` ${without} Anfragen lassen sich nicht zurücknehmen (ein Sortieren, ein Bereitstellen).`
        : ""
    }`,
  noPatchToRun:
    "Der Durchlauf hat nicht begonnen: Es gibt noch keinen Patch, in den geschrieben werden kann. Prüfe zuerst das Setup und versuche es dann noch einmal.",
  undoNotBack: (count) =>
    count === 1
      ? "1 Anfrage konnte nicht zurückgenommen werden und gilt weiter."
      : `${count} Anfragen konnten nicht zurückgenommen werden und gelten weiter.`,
  writeAgainAfterUndo:
    "Der Patch im Spiel enthält noch die Entscheidungen des Laufs: schreib ihn auf der Patch-Seite neu.",
  lastRun: (when) => `Letzter automatischer Lauf: ${when}`,
  failed: (count) =>
    count === 1
      ? "1 Anfrage wurde nicht ausgeführt."
      : `${count} Anfragen wurden nicht ausgeführt.`,
  runFailed: (message) =>
    `Der Lauf ist früher stehen geblieben: ${message}. Was bis dahin getan wurde, lässt sich zurücknehmen.`,
  notStarted: "Der Lauf hat nicht begonnen.",
  startRun: "Lauf starten",
  runGoing: "Ein Lauf ist im Gange. Er geht weiter, während du andere Seiten ansiehst.",
  keepRun: "Behalten",
  notFineInGame: (place) => `Im Spiel passt es nicht: ${place}`,
  confirmUndo: "Diesen Lauf zurücknehmen? Jede seiner Entscheidungen wird zurückgenommen.",
  installFirst:
    "Der Patch ist noch nicht im Spiel. Installiere ihn zuerst und prüfe ihn dann dort.",
  toPatchPage: "Patch-Seite öffnen",
  goThere: "Hingehen",
};

export const stepModesTexts: Record<Lang, StepModesTexts> = { en, de };

/** The texts in the window's language. */
export function useStepModesTexts(): StepModesTexts {
  return stepModesTexts[useSession().lang];
}
