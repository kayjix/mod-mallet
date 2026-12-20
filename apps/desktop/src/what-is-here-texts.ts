// The words of "What is going on here?" on the card of an object, and of the
// places an asset is used at (package 6), in English and German.

import type { Lang } from "./i18n";

export interface WhatIsHereTexts {
  hint: string;
  placedBy: (mod: string) => string;
  placedByPlugin: (plugin: string) => string;
  firstPlacedBy: (plugin: string) => string;
  showMod: string;
  model: string;
  noModel: string;
  versionsTitle: string;
  versionsReading: string;
  versionsNone: string;
  /** Who decided which version the game shows, and the way to where it is decided. */
  decision: Record<"user" | "load-order" | "open" | "only" | "unknown", string>;
  decideInAssets: string;
  placeFile: string;
  elsewhere: string;
  elsewhereNone: string;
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
  hint: "Which mod places it, and which version of its mesh and textures the game shows now, decided by whom.",
  placedBy: (mod) => `Placed by ${mod}`,
  placedByPlugin: (plugin) => `Placed by the plugin ${plugin}`,
  firstPlacedBy: (plugin) => `First placed by ${plugin}`,
  showMod: "Show the mod",
  model: "Model",
  noModel: "This object has no model to draw.",
  versionsTitle: "Versions of its mesh and textures",
  versionsReading: "Looking for the versions...",
  versionsNone: "Mod Mallet cannot tell where this model comes from.",
  decision: {
    user: "The game uses this one: you decided",
    "load-order": "The game uses this one: the load order decided",
    open: "The game uses this one for now: still open",
    only: "The game uses this one: it is the only one",
    unknown: "Mod Mallet cannot tell which one the game uses",
  },
  decideInAssets: "Decide in Asset collisions",
  placeFile: "Place file",
  elsewhere: "Also placed in",
  elsewhereNone: "No other place uses this model.",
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
  hint: "Welche Mod es setzt und welche Version von Mesh und Texturen das Spiel jetzt zeigt, von wem entschieden.",
  placedBy: (mod) => `Gesetzt von ${mod}`,
  placedByPlugin: (plugin) => `Gesetzt vom Plugin ${plugin}`,
  firstPlacedBy: (plugin) => `Zuerst gesetzt von ${plugin}`,
  showMod: "Mod zeigen",
  model: "Modell",
  noModel: "Dieses Objekt hat kein Modell zum Zeichnen.",
  versionsTitle: "Versionen von Mesh und Texturen",
  versionsReading: "Suche die Versionen...",
  versionsNone: "Mod Mallet kann nicht sagen, woher dieses Modell kommt.",
  decision: {
    user: "Das Spiel nutzt diese: du hast entschieden",
    "load-order": "Das Spiel nutzt diese: die Ladereihenfolge hat entschieden",
    open: "Das Spiel nutzt diese vorerst: noch offen",
    only: "Das Spiel nutzt diese: es gibt nur diese",
    unknown: "Mod Mallet kann nicht sagen, welche das Spiel nutzt",
  },
  decideInAssets: "In Asset-Kollisionen entscheiden",
  placeFile: "Ort-Akte",
  elsewhere: "Auch gesetzt in",
  elsewhereNone: "Kein anderer Ort nutzt dieses Modell.",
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
