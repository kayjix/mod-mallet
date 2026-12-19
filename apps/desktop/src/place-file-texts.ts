// The words of the place file (package 6), in English and German.

import type { Lang } from "./i18n";

export interface PlaceFileTexts {
  nav: string;
  /** The page without a place: what the page is for and the shortcut, as the tip of the short line. */
  pick: string;
  /** The short line of the page without a place; `pick` is its tooltip. */
  pickShort: string;
  /** The button of the page without a place, which opens the search. */
  pickSearch: string;
  /** The button on a place's card, on the map and elsewhere, that opens its file. */
  openFile: string;
  quiet: string;
  quietHint: string;
  console: string;
  lookIn3d: string;
  /** The button next to "Show on map" that opens the map in its 3D relief. */
  showIn3d: string;
  open: (count: number) => string;
  allDone: string;
  // Collisions and doors
  collisions: string;
  doors: string;
  decided: string;
  undecided: string;
  decideHere: string;
  takeSuggestion: (plugin: string) => string;
  takeSuggestionHint: string;
  undo: string;
  /** What taking a decision back also touches, where it was made for more than this spot. */
  undoSource: (source: "pair" | "parts") => string;
  showOnMap: string;
  // Paths
  paths: string;
  /** The title of a row of broken paths: the place, numbered where there are several. */
  pathsAt: (place: string, number: number | null) => string;
  replacedByRelay: string;
  brokenWithDoors: (doors: number) => string;
  brokenPath: string;
  worksPath: string;
  repairedSafe: string;
  repairSafe: string;
  repairSafeHint: string;
  leave: string;
  leftAsIs: string;
  repairChosen: string;
  proven: string;
  openPaths: string;
  stacked: (first: string, second: string) => string;
  unlaid: (count: number) => string;
  // Versions and moves
  changes: string;
  moved: (name: string, metres: string) => string;
  movedHint: string;
  undoMove: string;
  takenBack: (name: string, from: string) => string;
  undoTakeBack: string;
  noChanges: string;
  howToChange: string;
  // Assets
  assets: string;
  assetsReading: string;
  assetsNone: string;
  assetsCount: (models: number) => string;
  assetsHint: string;
  duelWins: (side: string) => string;
  duelOpen: string;
  openCompare: string;
  // Results
  results: string;
  resultsNone: string;
  fine: string;
  notFine: string;
  checkedOn: (day: string) => string;
  openPatch: string;
}

const en: PlaceFileTexts = {
  nav: "Place file",
  pick: "Everything that goes on at one place is gathered on this page. The search opens with Ctrl+K.",
  pickShort: "Pick a place with the search.",
  pickSearch: "Search for a place",
  openFile: "Open the place file",
  quiet: "Nothing is known about this place.",
  quietHint:
    "Mod Mallet found no collision, path, move or result here. The 3D view of the place still shows what stands there.",
  console: "In the game",
  lookIn3d: "Look in 3D",
  showIn3d: "Show in 3D",
  open: (count) => (count === 1 ? "1 thing to decide here" : `${count} things to decide here`),
  allDone: "Everything found here is decided.",
  collisions: "Collisions",
  doors: "Doors",
  decided: "Decided",
  undecided: "Open",
  decideHere: "Decide here",
  takeSuggestion: (plugin) => `Hide ${plugin}`,
  takeSuggestionHint:
    "What the scan suggests: the copies of this plugin go, the others stay. Nothing reaches the game before the patch is written.",
  undo: "Take back",
  undoSource: (source) =>
    source === "pair"
      ? "This spot follows the decision for the whole pair of mods. Taking it back reopens every spot of the pair."
      : "This spot is decided by objects hidden on their own. Taking it back shows them again.",
  showOnMap: "Show on map",
  paths: "Paths",
  pathsAt: (place, number) =>
    number === null ? `Paths at ${place}` : `Paths at ${place} (${number})`,
  replacedByRelay: "Replaced by the paths laid anew here",
  brokenWithDoors: (doors) =>
    doors === 0
      ? "Characters lose paths here"
      : doors === 1
        ? "Characters lose paths here, 1 door is cut off"
        : `Characters lose paths here, ${doors} doors are cut off`,
  brokenPath: "Broken",
  worksPath: "Changed, still works",
  repairedSafe: "Checked: the repair is safe",
  repairSafe: "Repair",
  repairSafeHint:
    "Mod Mallet read the repaired paths back and found them safe. It is kept in the patch; the game gets it when the patch is written.",
  leave: "Leave as it is",
  leftAsIs: "Left as it is",
  repairChosen: "Repair kept in the patch",
  proven: "proven by reading it back",
  openPaths: "Open in paths",
  stacked: (first, second) => `${first} and ${second} both lay paths here`,
  unlaid: (count) =>
    count === 1
      ? "1 thing placed here has no paths laid"
      : `${count} things placed here have no paths laid`,
  changes: "The game's version, and moves",
  moved: (name, metres) => `${name} moved by ${metres}`,
  movedHint: "Kept in the patch's plugin of moves.",
  undoMove: "Take the move back",
  takenBack: (name, from) => `${name} is back to the version of ${from}`,
  undoTakeBack: "Use the game's version again",
  noChanges: "Nothing is moved or brought back here.",
  howToChange:
    "Pick an object in the 3D view and use its card to move it, hide it or bring a version back.",
  assets: "Meshes that win here",
  assetsReading: "Reading what stands here...",
  assetsNone: "No mod files compete over what stands here.",
  assetsCount: (models) => (models === 1 ? "1 model stands here" : `${models} models stand here`),
  assetsHint:
    "Only meshes of objects placed here are matched; textures are decided per object in its card.",
  duelWins: (side) => `${side} wins`,
  duelOpen: "Not decided",
  openCompare: "Compare the two",
  results: "Looked at in the game",
  resultsNone: "Nobody has checked this place in the game yet.",
  fine: "Fine",
  notFine: "Not fine",
  checkedOn: (day) => `checked ${day}`,
  openPatch: "Open the patch",
};

const de: PlaceFileTexts = {
  nav: "Ort-Akte",
  pick: "Alles, was an einem Ort los ist, steht auf dieser Seite. Die Suche öffnet sich mit Strg+K.",
  pickShort: "Such dir einen Ort mit der Suche aus.",
  pickSearch: "Ort suchen",
  openFile: "Ort-Akte öffnen",
  quiet: "Über diesen Ort ist nichts bekannt.",
  quietHint:
    "Mod Mallet hat hier weder Kollision, Weg, Verschiebung noch Ergebnis gefunden. Die 3D-Ansicht zeigt trotzdem, was dort steht.",
  console: "Im Spiel",
  lookIn3d: "In 3D ansehen",
  showIn3d: "In 3D zeigen",
  open: (count) =>
    count === 1 ? "1 Sache hier zu entscheiden" : `${count} Sachen hier zu entscheiden`,
  allDone: "Alles, was hier gefunden wurde, ist entschieden.",
  collisions: "Kollisionen",
  doors: "Türen",
  decided: "Entschieden",
  undecided: "Offen",
  decideHere: "Hier entscheiden",
  takeSuggestion: (plugin) => `${plugin} verstecken`,
  takeSuggestionHint:
    "Der Vorschlag der Prüfung: die Kopien dieses Plugins gehen, die anderen bleiben. Ins Spiel kommt nichts, bevor der Patch geschrieben ist.",
  undo: "Zurücknehmen",
  undoSource: (source) =>
    source === "pair"
      ? "Diese Stelle folgt der Entscheidung für das ganze Modpaar. Zurücknehmen öffnet alle Stellen des Paars wieder."
      : "Diese Stelle ist durch einzeln ausgeblendete Objekte entschieden. Zurücknehmen zeigt sie wieder.",
  showOnMap: "Auf der Karte zeigen",
  paths: "Wege",
  pathsAt: (place, number) =>
    number === null ? `Wege bei ${place}` : `Wege bei ${place} (${number})`,
  replacedByRelay: "Ersetzt durch die hier neu verlegten Wege",
  brokenWithDoors: (doors) =>
    doors === 0
      ? "Figuren verlieren hier Wege"
      : doors === 1
        ? "Figuren verlieren hier Wege, 1 Tür ist abgeschnitten"
        : `Figuren verlieren hier Wege, ${doors} Türen sind abgeschnitten`,
  brokenPath: "Kaputt",
  worksPath: "Verändert, geht noch",
  repairedSafe: "Geprüft: Die Reparatur ist sicher",
  repairSafe: "Reparieren",
  repairSafeHint:
    "Mod Mallet hat die reparierten Wege zurückgelesen und sicher gefunden. Sie bleibt im Patch; ins Spiel kommt sie, wenn der Patch geschrieben ist.",
  leave: "So lassen",
  leftAsIs: "So gelassen",
  repairChosen: "Reparatur im Patch gemerkt",
  proven: "durch Zurücklesen belegt",
  openPaths: "In den Wegen öffnen",
  stacked: (first, second) => `${first} und ${second} legen hier beide Wege`,
  unlaid: (count) =>
    count === 1
      ? "1 hier gesetztes Ding hat keine Wege"
      : `${count} hier gesetzte Dinge haben keine Wege`,
  changes: "Version des Spiels und Verschiebungen",
  moved: (name, metres) => `${name} um ${metres} verschoben`,
  movedHint: "Steht im Verschiebe-Plugin des Patches.",
  undoMove: "Verschiebung zurücknehmen",
  takenBack: (name, from) => `${name} ist zurück bei der Version von ${from}`,
  undoTakeBack: "Wieder die Version des Spiels nehmen",
  noChanges: "Hier ist nichts verschoben oder zurückgeholt.",
  howToChange:
    "Wähl in der 3D-Ansicht ein Objekt; auf seiner Karte kannst du es verschieben, verstecken oder eine Version zurückholen.",
  assets: "Meshes, die hier gewinnen",
  assetsReading: "Lese, was hier steht...",
  assetsNone: "Keine Mod-Dateien streiten um das, was hier steht.",
  assetsCount: (models) => (models === 1 ? "1 Modell steht hier" : `${models} Modelle stehen hier`),
  assetsHint:
    "Verglichen werden nur Meshes von Objekten, die hier stehen; Texturen entscheidest du je Objekt auf seiner Karte.",
  duelWins: (side) => `${side} gewinnt`,
  duelOpen: "Nicht entschieden",
  openCompare: "Beide vergleichen",
  results: "Im Spiel angesehen",
  resultsNone: "Dieser Ort wurde im Spiel noch nicht geprüft.",
  fine: "In Ordnung",
  notFine: "Nicht in Ordnung",
  checkedOn: (day) => `geprüft ${day}`,
  openPatch: "Den Patch öffnen",
};

export const placeFileTexts: Record<Lang, PlaceFileTexts> = { en, de };
