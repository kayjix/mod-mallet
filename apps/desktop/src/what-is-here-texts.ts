// The words of "What is going on here?" on the card of an object, and of the
// places an asset is used at (package 6), in English and German.

import type { Lang } from "./i18n";

export interface WhatIsHereTexts {
  title: string;
  hint: string;
  placedBy: (mod: string) => string;
  placedByPlugin: (plugin: string) => string;
  firstPlacedBy: (plugin: string) => string;
  showMod: string;
  gameChanged: string;
  gameChangedHint: string;
  model: string;
  noModel: string;
  versionsTitle: string;
  versionsReading: string;
  versionsNone: string;
  versionsOne: string;
  texturesOf: (count: number) => string;
  thisOneWins: string;
  take: string;
  takeHint: string;
  reset: string;
  alternatives: (count: number) => string;
  inCatalogue: string;
  notInCatalogue: string;
  duels: string;
  duelWins: (side: string) => string;
  duelOpen: string;
  compare: string;
  placeFile: string;
  elsewhere: string;
  elsewhereNone: string;
  below: string;
  // The places an asset is used at
  usedAt: string;
  usedAtHint: (read: number) => string;
  usedAtNone: string;
  usedAtNoneAnywhere: string;
  usedAtLooking: string;
  usedAtTotal: (places: number) => string;
  usedCount: (count: number) => string;
  readMore: string;
  reading: string;
  readAll: string;
  /** Said where some places could not be read, so they are left out of the next round. */
  readFailed: (count: number) => string;
}

const en: WhatIsHereTexts = {
  title: "What is going on here?",
  hint: "Which mod places it, which version of its mesh and textures the game shows, and what else you could pick.",
  placedBy: (mod) => `Placed by ${mod}`,
  placedByPlugin: (plugin) => `Placed by the plugin ${plugin}`,
  firstPlacedBy: (plugin) => `First placed by ${plugin}`,
  showMod: "Show the mod",
  gameChanged: "A mod changed it from the game's version.",
  gameChangedHint: "Bring the game's version back with the button on this card.",
  model: "Model",
  noModel: "This object has no model to draw.",
  versionsTitle: "Versions of its mesh and textures",
  versionsReading: "Looking for the versions...",
  versionsNone: "Mod Mallet cannot tell where this model comes from.",
  versionsOne: "Only one version exists, so there is nothing to pick.",
  texturesOf: (count) => (count === 1 ? "1 texture" : `${count} textures`),
  thisOneWins: "The game shows this one",
  take: "Show this version",
  takeHint:
    "Asks the mod manager to take this version's files for the game. Everything that uses the model changes, not only this object.",
  reset: "Take my choice back",
  alternatives: (count) => (count === 1 ? "1 other version" : `${count} other versions`),
  inCatalogue: "Show in the catalogue",
  notInCatalogue: "This model is not a thing of the catalogue.",
  duels: "Mods competing for this mesh",
  duelWins: (side) => `${side} wins`,
  duelOpen: "Not decided",
  compare: "Compare the two",
  placeFile: "Place file",
  elsewhere: "Also placed in",
  elsewhereNone: "No other place uses this model.",
  below: "Back to the game's version, move and hide are on this card.",
  usedAt: "Where it is used",
  usedAtHint: (read) =>
    `Places read so far: ${read}. Mod Mallet reads a place when you look at it or open its place file.`,
  usedAtNone: "No place read so far uses this.",
  usedAtNoneAnywhere: "No object of the setup uses this.",
  usedAtLooking: "Looking through every place...",
  usedAtTotal: (places) =>
    places === 1 ? "Used in 1 place." : `Used in ${places} places, the ones with most first.`,
  usedCount: (count) => (count === 1 ? "1 object" : `${count} objects`),
  readMore: "Look in more places",
  reading: "Reading places...",
  readAll: "Every place with something to decide was read.",
  readFailed: (count) =>
    count === 1 ? "1 place could not be read." : `${count} places could not be read.`,
};

const de: WhatIsHereTexts = {
  title: "Was ist hier los?",
  hint: "Welche Mod es setzt, welche Version von Mesh und Texturen das Spiel zeigt und was du sonst wählen könntest.",
  placedBy: (mod) => `Gesetzt von ${mod}`,
  placedByPlugin: (plugin) => `Gesetzt vom Plugin ${plugin}`,
  firstPlacedBy: (plugin) => `Zuerst gesetzt von ${plugin}`,
  showMod: "Mod zeigen",
  gameChanged: "Eine Mod hat es gegenüber der Version des Spiels verändert.",
  gameChangedHint: "Die Version des Spiels holst du mit dem Knopf auf dieser Karte zurück.",
  model: "Modell",
  noModel: "Dieses Objekt hat kein Modell zum Zeichnen.",
  versionsTitle: "Versionen von Mesh und Texturen",
  versionsReading: "Suche die Versionen...",
  versionsNone: "Mod Mallet kann nicht sagen, woher dieses Modell kommt.",
  versionsOne: "Es gibt nur eine Version, also gibt es nichts zu wählen.",
  texturesOf: (count) => (count === 1 ? "1 Textur" : `${count} Texturen`),
  thisOneWins: "Das Spiel zeigt diese",
  take: "Diese Version zeigen",
  takeHint:
    "Bittet die Modverwaltung, die Dateien dieser Version für das Spiel zu nehmen. Alles, was das Modell nutzt, ändert sich, nicht nur dieses Objekt.",
  reset: "Meine Wahl zurücknehmen",
  alternatives: (count) => (count === 1 ? "1 andere Version" : `${count} andere Versionen`),
  inCatalogue: "Im Katalog zeigen",
  notInCatalogue: "Dieses Modell ist kein Ding des Katalogs.",
  duels: "Mods, die um dieses Mesh streiten",
  duelWins: (side) => `${side} gewinnt`,
  duelOpen: "Nicht entschieden",
  compare: "Beide vergleichen",
  placeFile: "Ort-Akte",
  elsewhere: "Auch gesetzt in",
  elsewhereNone: "Kein anderer Ort nutzt dieses Modell.",
  below: "Zurück zur Version des Spiels, Verschieben und Verstecken findest du auf dieser Karte.",
  usedAt: "Wo es verwendet wird",
  usedAtHint: (read) =>
    `Bisher gelesene Orte: ${read}. Mod Mallet liest einen Ort, wenn du ihn ansiehst oder seine Ort-Akte öffnest.`,
  usedAtNone: "Kein bisher gelesener Ort nutzt das.",
  usedAtNoneAnywhere: "Kein Objekt des Setups nutzt das.",
  usedAtLooking: "Suche in allen Orten...",
  usedAtTotal: (places) =>
    places === 1
      ? "Wird in 1 Ort verwendet."
      : `Wird in ${places} Orten verwendet, die mit den meisten zuerst.`,
  usedCount: (count) => (count === 1 ? "1 Objekt" : `${count} Objekte`),
  readMore: "In weiteren Orten nachsehen",
  reading: "Lese Orte...",
  readAll: "Jeder Ort mit etwas zu entscheiden wurde gelesen.",
  readFailed: (count) =>
    count === 1
      ? "1 Ort konnte nicht gelesen werden."
      : `${count} Orte konnten nicht gelesen werden.`,
};

export const whatIsHereTexts: Record<Lang, WhatIsHereTexts> = { en, de };
