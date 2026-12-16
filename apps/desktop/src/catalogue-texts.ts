// The texts of the catalogue of things (ADR 0054): characters, weapons,
// armour and other things of the game and the mods, and the sets they form.
// Kept apart from `i18n.ts`, like the other pages' texts.

import { useSession } from "./Actions";
import type { CatalogueItem } from "./generated/catalogue";
import type { Lang } from "./i18n";

export type Category = CatalogueItem["category"];

/** The broad groups of things, as the page's tabs. */
export type Group = "characters" | "weapons" | "apparel" | "items" | "other";

export interface CatalogueTexts {
  nav: string;
  /** The sidebar entries of the two kinds of collisions. */
  navMapCollisions: string;
  /** What Map collisions' number in the sidebar counts. */
  navMapCollisionsBadge: (count: number) => string;
  navAssetCollisions: string;
  loading: string;
  unreadable: string;
  groupsLabel: string;
  groups: Record<Group, string>;
  categories: Record<Category, string>;
  search: string;
  arrangeLabel: string;
  byCategory: string;
  byMaterial: string;
  byRace: string;
  byOutfit: string;
  originLabel: string;
  originAll: string;
  originGame: string;
  originCreationClub: string;
  originMods: string;
  originChanged: string;
  /** One mod, in the list of where things come from. */
  originMod: (name: string) => string;
  noMaterial: string;
  noRace: string;
  nothingFound: string;
  showMore: (count: number) => string;
  pickSomething: string;
  /** How many characters wear an outfit. */
  worn: (count: number) => string;
  /** What a set consists of. */
  setPieces: (worn: number, weapons: number) => string;
  /** A pane on the stage: the thing as it lies on the ground, or as worn. */
  onGround: string;
  asWorn: string;
  face: string;
  detailCategory: string;
  detailMaterial: string;
  detailRace: string;
  detailFrom: string;
  detailChangedBy: string;
  detailVariants: (count: number) => string;
  detailModels: string;
  detailOutfit: string;
  detailInOutfits: string;
  detailWorn: string;
  detailWeapons: string;
  detailWeaponsHint: string;
  detailInternal: string;
  modelLabel: string;
  versionsTitle: string;
  versionsLoading: string;
  versionsOnlyOne: string;
  versionsHint: (count: number) => string;
  /** Which of a thing's files a version brings its own copy of. */
  versionBrings: (meshes: number, textures: number) => string;
  versionInGame: string;
  versionPartlyInGame: (shown: number, of: number) => string;
  looseFiles: string;
  versionChosen: string;
  /** On a version's card: it is what the game shows, and the user chose it. */
  versionInGameChosen: string;
  /** On a version's card: chosen, but the game does not show all of it yet. */
  versionChosenNotYet: string;
  versionChosenNotYetHint: string;
  /** In the list of things: the user chose a version of this one. */
  rowChosen: string;
  rowChosenHint: string;
  take: string;
  takeHint: string;
  /** A duel decided the other way; this choice counts for the thing's files (ADR 0115). */
  againstDuel: (chosen: string, winner: string) => string;
  reset: string;
  resetHint: string;
  originChosen: string;
  game: string;
  creationClub: string;
  /** A material by its name in the game's keywords, in the user's language where known. */
  material: (name: string) => string;
}

/** Splits `SteelPlate` into `Steel Plate`. */
function words(name: string): string {
  return name.replace(/([a-z])([A-Z])/g, "$1 $2").replace(/([A-Z])([A-Z][a-z])/g, "$1 $2");
}

const MATERIALS_DE: Record<string, string> = {
  Amber: "Bernstein",
  Blades: "Klingen",
  Bonemold: "Knochenform",
  Chainmail: "Kettenhemd",
  Chitin: "Chitin",
  Daedric: "Daedrisch",
  Dark: "Dunkel",
  Dawnguard: "Dämmerwacht",
  Dragonbone: "Drachenknochen",
  Dragonplate: "Drachenplatten",
  Dragonscale: "Drachenschuppen",
  Draugr: "Draugr",
  DraugrHoned: "Draugr (geschärft)",
  Dwarven: "Dwemer",
  Ebony: "Ebenerz",
  Elven: "Elfisch",
  ElvenGilded: "Elfisch (vergoldet)",
  Falmer: "Falmer",
  FalmerHardened: "Falmer (gehärtet)",
  FalmerHoned: "Falmer (geschärft)",
  Forsworn: "Abgeschworene",
  Glass: "Glas",
  Golden: "Golden",
  Hide: "Fell",
  Imperial: "Kaiserlich",
  ImperialStudded: "Kaiserlich (beschlagen)",
  Iron: "Eisen",
  IronBanded: "Eisen (beschlagen)",
  Leather: "Leder",
  Madness: "Wahnsinn",
  Nordic: "Nordisch",
  Orcish: "Orkisch",
  Scaled: "Schuppen",
  Silver: "Silber",
  Stalhrim: "Stalhrim",
  Steel: "Stahl",
  SteelPlate: "Stahlplatten",
  Stormcloak: "Sturmmantel",
  Studded: "Beschlagen",
  ThievesGuild: "Diebesgilde",
  Wood: "Holz",
};

const en: CatalogueTexts = {
  nav: "Assets",
  navMapCollisions: "Map collisions",
  navMapCollisionsBadge: (count) =>
    `${count} ${count === 1 ? "spot" : "spots"} open, of every kind of collision (touches too)`,
  navAssetCollisions: "Asset collisions",
  loading: "Reading every plugin. The first time this takes a few seconds.",
  unreadable: "The game's plugins could not be read. Check the places under Settings.",
  groupsLabel: "What to list",
  groups: {
    characters: "Characters",
    weapons: "Weapons",
    apparel: "Armour & clothes",
    items: "Items",
    other: "Other",
  },
  categories: {
    sword: "Swords",
    dagger: "Daggers",
    "war-axe": "War axes",
    mace: "Maces",
    greatsword: "Greatswords",
    battleaxe: "Battleaxes",
    warhammer: "Warhammers",
    bow: "Bows",
    crossbow: "Crossbows",
    staff: "Staves",
    pistol: "Pistols",
    rifle: "Rifles",
    shotgun: "Shotguns",
    "heavy-weapon": "Heavy weapons",
    "melee-weapon": "Melee weapons",
    explosive: "Grenades & mines",
    "other-weapon": "Other weapons",
    ammunition: "Arrows & ammunition",
    head: "Head",
    body: "Body",
    hands: "Hands",
    feet: "Feet",
    arms: "Arms",
    legs: "Legs",
    shield: "Shields",
    jewellery: "Rings & necklaces",
    "other-worn": "Other things worn",
    character: "Characters",
    book: "Books & scrolls",
    potion: "Potions & food",
    ingredient: "Ingredients",
    key: "Keys",
    "soul-gem": "Soul gems",
    misc: "Other things to carry",
    furniture: "Furniture",
    container: "Containers",
    door: "Doors",
    activator: "Things to use",
    flora: "Plants",
    light: "Lights",
  },
  search: "Search by name…",
  arrangeLabel: "Arrange",
  byCategory: "By kind",
  byMaterial: "By material",
  byRace: "By race",
  byOutfit: "As sets",
  originLabel: "From",
  originAll: "Everything",
  originGame: "Only the game, unchanged",
  originCreationClub: "Creation Club",
  originMods: "Added by mods",
  originChanged: "Changed by mods",
  originMod: (name) => name,
  noMaterial: "No material",
  noRace: "No race",
  nothingFound: "Nothing matches.",
  showMore: (count) => `Show ${count} more`,
  pickSomething: "Pick something on the left to look at it.",
  worn: (count) => (count === 1 ? "worn by 1 character" : `worn by ${count} characters`),
  setPieces: (worn, weapons) =>
    weapons === 0
      ? `${worn} pieces`
      : `${worn} pieces · ${weapons} ${weapons === 1 ? "weapon" : "weapons"}`,
  onGround: "On the ground",
  asWorn: "Worn",
  face: "Face",
  detailCategory: "Kind",
  detailMaterial: "Material",
  detailRace: "Race",
  detailFrom: "Comes from",
  detailChangedBy: "Changed by",
  detailVariants: (count) =>
    count === 1
      ? "1 variant looks the same, such as an enchanted one"
      : `${count} variants look the same, such as enchanted ones`,
  detailModels: "Files",
  detailOutfit: "Wears",
  detailInOutfits: "Part of these sets",
  detailWorn: "Worn",
  detailWeapons: "Carried",
  detailWeaponsHint: "What the characters wearing it carry, the most common first.",
  detailInternal: "Internal name",
  modelLabel: "Which model",
  versionsTitle: "Versions",
  versionsLoading: "Looking for every version in the game and the mods …",
  versionsOnlyOne: "The setup has only this one version.",
  versionsHint: (count) => `Up to ${count} stand side by side; tick which.`,
  versionBrings: (meshes, textures) =>
    [
      meshes === 0 ? "" : meshes === 1 ? "model" : `${meshes} models`,
      textures === 0 ? "" : textures === 1 ? "1 texture" : `${textures} textures`,
    ]
      .filter((part) => part !== "")
      .join(" and "),
  versionInGame: "in the game",
  versionPartlyInGame: (shown, of) => `${shown} of ${of} in the game`,
  looseFiles: "Loose files without a mod",
  versionChosen: "your choice",
  versionInGameChosen: "In the game · chosen by you",
  versionChosenNotYet: "Chosen by you · not all of it in the game yet",
  versionChosenNotYetHint:
    "You put this version into the game. Vortex has to deploy before the game shows all its files; if it stays like this, another mod's loose file may still win.",
  rowChosen: "Chosen by you",
  rowChosenHint: "You chose which version of this the game shows.",
  take: "Put into the game",
  againstDuel: (chosen, winner) =>
    `In Asset collisions you decided that ${winner} wins over ${chosen}. Putting this version into the game counts for this thing's files only, and for them it counts before that decision.`,
  takeHint:
    "Vortex leaves these files out of the other mods that bring them and deploys again. Only this thing's files change; you can take it back here or among the file conflicts in Vortex.",
  reset: "Take the choice back",
  resetHint:
    "Vortex deploys these files from every mod again; the order of the mods decides once more.",
  originChosen: "Chosen by you",
  game: "The game",
  creationClub: "Creation Club",
  material: (name) => words(name),
};

const de: CatalogueTexts = {
  nav: "Assets",
  navMapCollisions: "Karten-Kollisionen",
  navMapCollisionsBadge: (count) =>
    `${count} ${count === 1 ? "Stelle" : "Stellen"} offen, jeder Art von Kollision (Berührungen auch)`,
  navAssetCollisions: "Asset-Kollisionen",
  loading: "Alle Plugins werden gelesen. Beim ersten Mal dauert das einige Sekunden.",
  unreadable: "Die Plugins des Spiels ließen sich nicht lesen. Prüfe die Orte unter Einstellungen.",
  groupsLabel: "Was aufgelistet wird",
  groups: {
    characters: "Figuren",
    weapons: "Waffen",
    apparel: "Rüstung & Kleidung",
    items: "Gegenstände",
    other: "Sonstiges",
  },
  categories: {
    sword: "Schwerter",
    dagger: "Dolche",
    "war-axe": "Kriegsäxte",
    mace: "Streitkolben",
    greatsword: "Zweihänder",
    battleaxe: "Streitäxte",
    warhammer: "Kriegshämmer",
    bow: "Bögen",
    crossbow: "Armbrüste",
    staff: "Stäbe",
    pistol: "Pistolen",
    rifle: "Gewehre",
    shotgun: "Schrotflinten",
    "heavy-weapon": "Schwere Waffen",
    "melee-weapon": "Nahkampfwaffen",
    explosive: "Granaten & Minen",
    "other-weapon": "Andere Waffen",
    ammunition: "Pfeile & Munition",
    head: "Kopf",
    body: "Körper",
    hands: "Hände",
    feet: "Füße",
    arms: "Arme",
    legs: "Beine",
    shield: "Schilde",
    jewellery: "Ringe & Ketten",
    "other-worn": "Anderes zum Anziehen",
    character: "Figuren",
    book: "Bücher & Schriftrollen",
    potion: "Tränke & Essen",
    ingredient: "Zutaten",
    key: "Schlüssel",
    "soul-gem": "Seelensteine",
    misc: "Anderes zum Mitnehmen",
    furniture: "Möbel",
    container: "Behälter",
    door: "Türen",
    activator: "Dinge zum Benutzen",
    flora: "Pflanzen",
    light: "Lichter",
  },
  search: "Nach Namen suchen …",
  arrangeLabel: "Ordnen",
  byCategory: "Nach Art",
  byMaterial: "Nach Material",
  byRace: "Nach Volk",
  byOutfit: "Als Sets",
  originLabel: "Herkunft",
  originAll: "Alles",
  originGame: "Nur das Spiel, unverändert",
  originCreationClub: "Creation Club",
  originMods: "Von Mods hinzugefügt",
  originChanged: "Von Mods verändert",
  originMod: (name) => name,
  noMaterial: "Ohne Material",
  noRace: "Ohne Volk",
  nothingFound: "Nichts gefunden.",
  showMore: (count) => `${count} weitere zeigen`,
  pickSomething: "Wähle links etwas aus, um es anzusehen.",
  worn: (count) => (count === 1 ? "von 1 Figur getragen" : `von ${count} Figuren getragen`),
  setPieces: (worn, weapons) =>
    weapons === 0
      ? `${worn} Teile`
      : `${worn} Teile · ${weapons} ${weapons === 1 ? "Waffe" : "Waffen"}`,
  onGround: "Am Boden",
  asWorn: "Getragen",
  face: "Gesicht",
  detailCategory: "Art",
  detailMaterial: "Material",
  detailRace: "Volk",
  detailFrom: "Kommt aus",
  detailChangedBy: "Verändert von",
  detailVariants: (count) =>
    count === 1
      ? "1 Variante sieht gleich aus, etwa eine verzauberte"
      : `${count} Varianten sehen gleich aus, etwa verzauberte`,
  detailModels: "Dateien",
  detailOutfit: "Trägt",
  detailInOutfits: "Teil dieser Sets",
  detailWorn: "Getragen",
  detailWeapons: "Dabei",
  detailWeaponsHint: "Was die Figuren mit diesem Set bei sich tragen, das Häufigste zuerst.",
  detailInternal: "Interner Name",
  modelLabel: "Welches Modell",
  versionsTitle: "Fassungen",
  versionsLoading: "Alle Fassungen in Spiel und Mods werden gesucht …",
  versionsOnlyOne: "Das Setup hat nur diese eine Fassung.",
  versionsHint: (count) => `Bis zu ${count} stehen nebeneinander; hake an, welche.`,
  versionBrings: (meshes, textures) =>
    [
      meshes === 0 ? "" : meshes === 1 ? "Modell" : `${meshes} Modelle`,
      textures === 0 ? "" : textures === 1 ? "1 Textur" : `${textures} Texturen`,
    ]
      .filter((part) => part !== "")
      .join(" und "),
  versionInGame: "im Spiel",
  versionPartlyInGame: (shown, of) => `${shown} von ${of} im Spiel`,
  looseFiles: "Lose Dateien ohne Mod",
  versionChosen: "deine Wahl",
  versionInGameChosen: "Im Spiel · von dir gewählt",
  versionChosenNotYet: "Von dir gewählt · noch nicht alles im Spiel",
  versionChosenNotYetHint:
    "Du hast diese Fassung ins Spiel genommen. Vortex muss erst bereitstellen, bevor das Spiel alle ihre Dateien zeigt; bleibt es so, gewinnt vielleicht noch eine lose Datei einer anderen Mod.",
  rowChosen: "Von dir gewählt",
  rowChosenHint: "Du hast gewählt, welche Fassung davon das Spiel zeigt.",
  take: "Ins Spiel nehmen",
  againstDuel: (chosen, winner) =>
    `Unter Asset-Kollisionen hast du entschieden, dass ${winner} gegen ${chosen} gewinnt. Diese Fassung ins Spiel zu nehmen gilt nur für die Dateien dieses Gegenstands, und für sie gilt sie vor jener Entscheidung.`,
  takeHint:
    "Vortex lässt diese Dateien bei den anderen Mods weg, die sie mitbringen, und stellt neu bereit. Nur die Dateien dieses Gegenstands wechseln; zurücknehmen kannst du es hier oder bei den Dateikonflikten in Vortex.",
  reset: "Wahl zurücknehmen",
  resetHint:
    "Vortex stellt diese Dateien wieder von allen Mods bereit; dann entscheidet wieder die Reihenfolge der Mods.",
  originChosen: "Von dir gewählt",
  game: "Das Spiel",
  creationClub: "Creation Club",
  material: (name) => MATERIALS_DE[name] ?? words(name),
};

export const catalogueTexts: Record<Lang, CatalogueTexts> = { en, de };

/** The catalogue's texts in the window's language. */
export function useCatalogueTexts(): CatalogueTexts {
  return catalogueTexts[useSession().lang];
}

/** The broad group of each category. */
export const GROUP_OF: Record<Category, Group> = {
  sword: "weapons",
  dagger: "weapons",
  "war-axe": "weapons",
  mace: "weapons",
  greatsword: "weapons",
  battleaxe: "weapons",
  warhammer: "weapons",
  bow: "weapons",
  crossbow: "weapons",
  staff: "weapons",
  pistol: "weapons",
  rifle: "weapons",
  shotgun: "weapons",
  "heavy-weapon": "weapons",
  "melee-weapon": "weapons",
  explosive: "weapons",
  "other-weapon": "weapons",
  ammunition: "weapons",
  head: "apparel",
  body: "apparel",
  hands: "apparel",
  feet: "apparel",
  arms: "apparel",
  legs: "apparel",
  shield: "apparel",
  jewellery: "apparel",
  "other-worn": "apparel",
  character: "characters",
  book: "items",
  potion: "items",
  ingredient: "items",
  key: "items",
  "soul-gem": "items",
  misc: "items",
  furniture: "other",
  container: "other",
  door: "other",
  activator: "other",
  flora: "other",
  light: "other",
};

/** Words for a set's internal name: `GuardWhiterunOutfit` → `Guard Whiterun`. */
export function outfitWords(editorId: string): string {
  return words(editorId.replace(/Outfit$/i, "").replace(/^(DLC\d|cc[A-Za-z0-9]+_)/, ""));
}
