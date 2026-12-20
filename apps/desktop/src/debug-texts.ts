// The texts of the debug tab in the settings, kept apart from i18n.ts.

import type { Lang } from "./i18n";

export interface DebugTexts {
  tab: string;
  logOfApp: string;
  logOfExtension: string;
  emptyLog: string;
  openFolder: string;
  refresh: string;
  problems: (count: number) => string;
  noProblems: string;
  problemsTip: string;
  versions: string;
  app: string;
  extensionInstalled: string;
  extensionRunning: string;
  cache: string;
  none: string;
  notInstalled: string;
  notRunning: string;
  emptyCache: string;
  size: (bytes: number) => string;
  age: (seconds: number) => string;
  copyPackage: string;
  copyPackageTip: string;
  copied: string;
  copyFailed: string;
  testLink: string;
  linkWorks: string;
  linkSilent: string;
  linkMissing: string;
  linkOlder: string;
  more: string;
  reread: string;
  rereading: string;
  rereadDone: (items: number) => string;
  rereadNothing: string;
  clearCache: string;
  clearAsk: string;
  clearYes: string;
  cancel: string;
  cleared: (freed: string) => string;
  failed: string;
}

/** A size in bytes as a person reads it. */
function sizeOf(bytes: number, lang: Lang): string {
  const number = (value: number) =>
    value.toLocaleString(lang, { maximumFractionDigits: value < 10 ? 1 : 0 });
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${number(bytes / 1024)} KB`;
  }
  return `${number(bytes / (1024 * 1024))} MB`;
}

export const debugTexts: Record<Lang, DebugTexts> = {
  en: {
    tab: "Debug",
    logOfApp: "Mod Mallet",
    logOfExtension: "Vortex extension",
    emptyLog: "Nothing logged yet.",
    openFolder: "Open the log folder",
    refresh: "Read the logs again",
    problems: (count) => `Last problems (${count})`,
    noProblems: "No warnings or errors lately.",
    problemsTip: "Warnings and errors from both logs, with the time they were written (UTC).",
    versions: "Versions",
    app: "Mod Mallet",
    extensionInstalled: "Extension in Vortex",
    extensionRunning: "Extension running",
    cache: "Cache",
    none: "unknown",
    notInstalled: "not installed",
    notRunning: "not running",
    emptyCache: "empty",
    size: (bytes) => sizeOf(bytes, "en"),
    age: (seconds) => {
      if (seconds < 60) {
        return "just now";
      }
      if (seconds < 3600) {
        return `${Math.round(seconds / 60)} min ago`;
      }
      if (seconds < 86400) {
        return `${Math.round(seconds / 3600)} h ago`;
      }
      return `${Math.round(seconds / 86400)} days ago`;
    },
    copyPackage: "Copy diagnostics",
    copyPackageTip:
      "Copies the versions, the counts, the last problems and the ends of the logs as one text. Before that, the user name and folders in paths, plugin, archive and file names, and names in quotes or after mod= are replaced by placeholders. A name written plainly in a sentence can stay: read the text before you send it.",
    copied:
      "Copied. Read it once before you send it: a name written plainly in a sentence can stay.",
    copyFailed: "Could not copy. Select the log text and copy it by hand.",
    testLink: "Test the link to Vortex",
    linkWorks: "Vortex answers: the link works.",
    linkSilent: "Vortex does not answer. Start Vortex and try again.",
    linkMissing: "The link is not installed in Vortex yet.",
    linkOlder: "Vortex still runs an older link. Restart Vortex.",
    more: "More",
    reread: "Read the catalogue anew",
    rereading: "Reading the catalogue…",
    rereadDone: (items) => `Read anew: ${items} things.`,
    rereadNothing: "Nothing to read yet: set up a game first.",
    clearCache: "Clear the cache",
    clearAsk:
      "Clear what Mod Mallet remembers? The next scan reads everything afresh and takes longer. Your game, mods and Vortex are not touched.",
    clearYes: "Clear",
    cancel: "Cancel",
    cleared: (freed) => `Cache cleared (${freed} freed).`,
    failed: "That did not work. The log may say why.",
  },
  de: {
    tab: "Fehlersuche",
    logOfApp: "Mod Mallet",
    logOfExtension: "Vortex-Erweiterung",
    emptyLog: "Noch nichts protokolliert.",
    openFolder: "Protokollordner öffnen",
    refresh: "Protokolle neu lesen",
    problems: (count) => `Letzte Probleme (${count})`,
    noProblems: "Zuletzt keine Warnungen oder Fehler.",
    problemsTip:
      "Warnungen und Fehler aus beiden Protokollen, mit der Zeit, zu der sie geschrieben wurden (UTC).",
    versions: "Versionen",
    app: "Mod Mallet",
    extensionInstalled: "Erweiterung in Vortex",
    extensionRunning: "Erweiterung läuft",
    cache: "Zwischenspeicher",
    none: "unbekannt",
    notInstalled: "nicht installiert",
    notRunning: "läuft nicht",
    emptyCache: "leer",
    size: (bytes) => sizeOf(bytes, "de"),
    age: (seconds) => {
      if (seconds < 60) {
        return "gerade eben";
      }
      if (seconds < 3600) {
        return `vor ${Math.round(seconds / 60)} Min.`;
      }
      if (seconds < 86400) {
        return `vor ${Math.round(seconds / 3600)} Std.`;
      }
      return `vor ${Math.round(seconds / 86400)} Tagen`;
    },
    copyPackage: "Diagnose kopieren",
    copyPackageTip:
      "Kopiert die Versionen, die Zahlen, die letzten Probleme und die Enden der Protokolle als einen Text. Vorher werden der Benutzername und die Ordner in Pfaden, Plugin-, Archiv- und Dateinamen sowie Namen in Anführungszeichen oder nach mod= durch Platzhalter ersetzt. Ein Name, der einfach in einem Satz steht, kann stehen bleiben: Lies den Text, bevor du ihn abschickst.",
    copied:
      "Kopiert. Lies den Text einmal durch, bevor du ihn abschickst: Ein Name, der einfach in einem Satz steht, kann stehen bleiben.",
    copyFailed:
      "Das Kopieren hat nicht geklappt. Markiere den Protokolltext und kopiere ihn von Hand.",
    testLink: "Verbindung zu Vortex testen",
    linkWorks: "Vortex antwortet: Die Verbindung funktioniert.",
    linkSilent: "Vortex antwortet nicht. Starte Vortex und versuche es noch einmal.",
    linkMissing: "Die Verbindung ist in Vortex noch nicht installiert.",
    linkOlder: "Vortex läuft noch mit einer älteren Verbindung. Starte Vortex neu.",
    more: "Mehr",
    reread: "Katalog neu einlesen",
    rereading: "Der Katalog wird eingelesen …",
    rereadDone: (items) => `Neu eingelesen: ${items} Dinge.`,
    rereadNothing: "Noch nichts zu lesen: Richte zuerst ein Spiel ein.",
    clearCache: "Zwischenspeicher leeren",
    clearAsk:
      "Alles löschen, was sich Mod Mallet gemerkt hat? Der nächste Scan liest alles neu und dauert länger. Spiel, Mods und Vortex bleiben unberührt.",
    clearYes: "Leeren",
    cancel: "Abbrechen",
    cleared: (freed) => `Zwischenspeicher geleert (${freed} frei).`,
    failed: "Das hat nicht geklappt. Das Protokoll sagt vielleicht, warum.",
  },
};
