// The words of the global search (package 6), in English and German.

import type { Lang } from "./i18n";
import type { SearchKind } from "./search-index";

export interface GlobalSearchTexts {
  button: string;
  shortcut: string;
  label: string;
  placeholder: string;
  hint: string;
  none: (query: string) => string;
  thingsLoading: string;
  setupLoading: string;
  kinds: Record<SearchKind, string>;
  /** What a key does, for the foot of the list. */
  keys: string;
  /** Said where a file that belongs to no mod had its path copied. */
  copied: (path: string) => string;
}

const en: GlobalSearchTexts = {
  button: "Search everywhere",
  shortcut: "Ctrl+K",
  label: "Search",
  placeholder: "A place, a mod, an object or editor ID, a file, a finding...",
  hint: "Type at least two letters. Places such as Breezehome, mods, objects, files and findings are searched together.",
  none: (query) => `Nothing found for "${query}".`,
  thingsLoading: "Reading the game's things...",
  setupLoading:
    "Looking through every placed object and file. The first time this takes a while...",
  kinds: {
    place: "Places",
    mod: "Mods",
    asset: "Things of the game",
    object: "Objects",
    file: "Files",
    finding: "Findings",
  },
  keys: "Up and down to move, Enter to open, Esc to close",
  copied: (path) => `Path copied: ${path}`,
};

const de: GlobalSearchTexts = {
  button: "Überall suchen",
  shortcut: "Strg+K",
  label: "Suche",
  placeholder: "Ein Ort, eine Mod, ein Objekt, eine Datei, ein Befund...",
  hint: "Mindestens zwei Buchstaben. Orte wie Breezehome, Mods, Objekte, Dateien und Befunde werden zusammen durchsucht.",
  none: (query) => `Nichts gefunden für „${query}“.`,
  thingsLoading: "Lese die Dinge des Spiels...",
  setupLoading:
    "Durchsuche alle platzierten Objekte und Dateien. Beim ersten Mal dauert das etwas...",
  kinds: {
    place: "Orte",
    mod: "Mods",
    asset: "Dinge des Spiels",
    object: "Objekte",
    file: "Dateien",
    finding: "Befunde",
  },
  keys: "Hoch und runter zum Wählen, Enter zum Öffnen, Esc zum Schließen",
  copied: (path) => `Pfad kopiert: ${path}`,
};

export const globalSearchTexts: Record<Lang, GlobalSearchTexts> = { en, de };
