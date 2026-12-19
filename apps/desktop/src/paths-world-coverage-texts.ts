// The words of the coverage of "Mallet your world": what a run judged, what
// it repaired, what it did not judge and why, and what Mod Mallet cannot
// repair yet. Chips and tooltips only; the module carries no paragraphs.

import type { Lang } from "./i18n";

export interface PathsWorldCoverageTexts {
  /** The name of the strip, for a screen reader. */
  label: string;
  /** The four headings. */
  judged: string;
  repaired: string;
  notJudged: string;
  cannot: string;
  /** What the four headings mean, for their tooltips. */
  judgedHint: string;
  repairedHint: string;
  notJudgedHint: string;
  cannotHint: string;
  /** Judged. */
  cells: (judged: number, all: number) => string;
  cellsHint: (triangles: number, all: number) => string;
  buried: (count: number) => string;
  buriedHint: string;
  floating: (count: number) => string;
  floatingHint: string;
  slits: (count: number) => string;
  slitsHint: string;
  /** Repaired. */
  kept: (count: number) => string;
  keptHint: string;
  offered: (count: number) => string;
  offeredHint: string;
  /** Not judged. */
  unread: (count: number) => string;
  unreadHint: string;
  notLooked: (count: number) => string;
  notLookedHint: string;
  failed: (count: number) => string;
  failedHint: string;
  otherWorlds: string;
  otherWorldsHint: string;
  interiors: string;
  interiorsHint: string;
  unbuilt: string;
  unbuiltHint: string;
  /** Cannot repair yet. */
  inside: (count: number) => string;
  insideHint: string;
  islands: (count: number) => string;
  islandsHint: string;
  protectedTriangles: (count: number) => string;
  protectedHint: string;
  gameOwn: (count: number) => string;
  gameOwnHint: string;
  /** Nothing was looked at yet. */
  none: string;
}

const count = (n: number, lang: "en" | "de") => n.toLocaleString(lang);

const en: PathsWorldCoverageTexts = {
  label: "What is done and what is not",
  judged: "Judged",
  repaired: "Repaired",
  notJudged: "Not judged",
  cannot: "Cannot repair yet",
  judgedHint:
    "What this run looked at, and what it found there. It judges paths buried under the land, paths parked far under the sea floor, paths hanging in the air, gaps in roads and the paths of mods that pushed out the paths of others.",
  repairedHint: "Repairs of this run that are kept in your patch, and those that can be.",
  notJudgedHint:
    "What this run did not look at or could not tell. Nothing is cut where it is not known; this is what is left to do.",
  cannotHint:
    "What was found, or is known, and Mod Mallet has no safe repair for yet. It is only counted.",
  cells: (judged, all) =>
    all > judged
      ? `${count(judged, "en")} of ${count(all, "en")} cells`
      : `${count(judged, "en")} cells`,
  cellsHint: (triangles, all) =>
    `${count(triangles, "en")} triangles of paths looked at, in ${count(all, "en")} cells of this world that have paths.`,
  buried: (n) => `${count(n, "en")} buried`,
  buriedHint:
    "Paths more than a stride under the land, or parked far under the sea floor, with nothing carrying them.",
  floating: (n) => `${count(n, "en")} in the air`,
  floatingHint:
    "Paths high over the land and the water with no floor of an object under them, no door, no link and nothing characters walk to near. What the game has like this itself is never touched.",
  slits: (n) => `${count(n, "en")} road gaps`,
  slitsHint: "Narrow gaps in the paths over roads that a repair closes.",
  kept: (n) => `${count(n, "en")} kept`,
  keptHint: "Places whose repair is in your patch.",
  offered: (n) => `${count(n, "en")} can be repaired`,
  offeredHint: "Places where a repair passed its check and is waiting for you.",
  unread: (n) => `${count(n, "en")} behind unread models`,
  unreadHint:
    "Triangles that lie where a model could not be read. They count as unknown, never as healthy.",
  notLooked: (n) => `${count(n, "en")} cells not looked at`,
  notLookedHint:
    "Cells of this world that have paths and were not part of this run. Choose “Whole world” to look at them.",
  failed: (n) => `${count(n, "en")} cells failed`,
  failedHint: "Cells that could not be judged at all.",
  otherWorlds: "Other worlds",
  otherWorldsHint:
    "Solstheim, the Forgotten Vale, Blackreach, the Soul Cairn and the cities are not looked at by a run; they are judged only where the scan found something. Thresholds are calibrated on Tamriel and Solstheim.",
  interiors: "Interiors",
  interiorsHint:
    "Rooms and dungeons have no land to measure against. A run does not look at them; only islands and objects are judged there, where the scan found something.",
  unbuilt: "Kinds not built",
  unbuiltHint:
    "Paths steeper than a wall, meshes of a single triangle, edges only one side knows and triangles without any area are known kinds of nonsense. They are not judged yet: the game has them too, and no safe rule tells its own from a mod’s.",
  inside: (n) => `${count(n, "en")} inside things`,
  insideHint: "Paths inside solid objects. Found and counted; no repair yet.",
  islands: (n) => `${count(n, "en")} small islands`,
  islandsHint:
    "Small pieces of paths that nothing leads to. The game has many on purpose; counted only.",
  protectedTriangles: (n) => `${count(n, "en")} left alone`,
  protectedHint:
    "Damaged paths that a door, a place characters walk to, a switch, a marker or a link hangs on. Nothing there is cut.",
  gameOwn: (n) => `${count(n, "en")} the game’s own`,
  gameOwnHint:
    "Damage the game’s own paths have too. It is not a mod’s doing and is never offered for a cut.",
  none: "Nothing looked at yet.",
};

const de: PathsWorldCoverageTexts = {
  label: "Was fertig ist und was nicht",
  judged: "Beurteilt",
  repaired: "Repariert",
  notJudged: "Nicht beurteilt",
  cannot: "Noch nicht reparierbar",
  judgedHint:
    "Was dieser Lauf angesehen hat und was er dort fand. Er beurteilt Wege unter dem Land, Wege, die weit unter dem Meeresboden geparkt sind, Wege, die in der Luft hängen, Lücken in Straßen und Wege von Mods, die die Wege anderer verdrängt haben.",
  repairedHint:
    "Reparaturen dieses Laufs, die in deinem Patch liegen, und solche, die dort liegen könnten.",
  notJudgedHint:
    "Was dieser Lauf nicht angesehen hat oder nicht beurteilen konnte. Wo es nicht bekannt ist, wird nichts geschnitten; das ist, was noch zu tun bleibt.",
  cannotHint:
    "Was gefunden wurde oder bekannt ist und wofür Mod Mallet noch keine sichere Reparatur hat. Es wird nur gezählt.",
  cells: (judged, all) =>
    all > judged
      ? `${count(judged, "de")} von ${count(all, "de")} Zellen`
      : `${count(judged, "de")} Zellen`,
  cellsHint: (triangles, all) =>
    `${count(triangles, "de")} Dreiecke von Wegen angesehen, in ${count(all, "de")} Zellen dieser Welt mit Wegen.`,
  buried: (n) => `${count(n, "de")} vergraben`,
  buriedHint:
    "Wege, die mehr als einen Schritt unter dem Land liegen oder weit unter dem Meeresboden geparkt sind, ohne dass etwas sie trägt.",
  floating: (n) => `${count(n, "de")} in der Luft`,
  floatingHint:
    "Wege hoch über Land und Wasser ohne Boden eines Objekts darunter, ohne Tür, ohne Verbindung und ohne etwas in der Nähe, wohin Figuren gehen. Was das Spiel selbst so hat, wird nie angefasst.",
  slits: (n) => `${count(n, "de")} Straßenlücken`,
  slitsHint: "Schmale Lücken in den Wegen über Straßen, die eine Reparatur schließt.",
  kept: (n) => `${count(n, "de")} übernommen`,
  keptHint: "Orte, deren Reparatur in deinem Patch liegt.",
  offered: (n) => `${count(n, "de")} reparierbar`,
  offeredHint: "Orte, an denen eine Reparatur ihre Probe bestanden hat und auf dich wartet.",
  unread: (n) => `${count(n, "de")} hinter ungelesenen Modellen`,
  unreadHint:
    "Dreiecke, die dort liegen, wo ein Modell sich nicht lesen ließ. Sie gelten als unbekannt, nie als gesund.",
  notLooked: (n) => `${count(n, "de")} Zellen nicht angesehen`,
  notLookedHint:
    "Zellen dieser Welt mit Wegen, die nicht Teil dieses Laufs waren. Wähle „Ganze Welt“, um sie anzusehen.",
  failed: (n) => `${count(n, "de")} Zellen fehlgeschlagen`,
  failedHint: "Zellen, die gar nicht beurteilt werden konnten.",
  otherWorlds: "Andere Welten",
  otherWorldsHint:
    "Solstheim, das Vergessene Tal, Blackreach, der Seelenbrunnen und die Städte werden von einem Lauf nicht angesehen; sie werden nur beurteilt, wo der Scan etwas gefunden hat. Die Schwellen sind an Tamriel und Solstheim geeicht.",
  interiors: "Innenräume",
  interiorsHint:
    "Räume und Verliese haben kein Land, an dem man messen kann. Ein Lauf sieht sie nicht an; dort werden nur Inseln und Objekte beurteilt, wo der Scan etwas gefunden hat.",
  unbuilt: "Arten nicht gebaut",
  unbuiltHint:
    "Wege steiler als eine Wand, Netze aus einem einzigen Dreieck, Kanten, die nur eine Seite kennt, und Dreiecke ohne Fläche sind bekannte Arten von Unsinn. Sie werden noch nicht beurteilt: Das Spiel hat sie auch, und keine sichere Regel trennt seine von denen einer Mod.",
  inside: (n) => `${count(n, "de")} in Dingen`,
  insideHint: "Wege in massiven Objekten. Gefunden und gezählt; noch keine Reparatur.",
  islands: (n) => `${count(n, "de")} kleine Inseln`,
  islandsHint:
    "Kleine Stücke von Wegen, zu denen nichts führt. Das Spiel hat viele mit Absicht; nur gezählt.",
  protectedTriangles: (n) => `${count(n, "de")} unangetastet`,
  protectedHint:
    "Beschädigte Wege, an denen eine Tür, ein Ziel von Figuren, ein Schalter, eine Markierung oder eine Verbindung hängt. Dort wird nichts herausgeschnitten.",
  gameOwn: (n) => `${count(n, "de")} vom Spiel selbst`,
  gameOwnHint:
    "Schäden, die auch die Wege des Spiels haben. Das ist keine Mod und wird nie zum Herausschneiden angeboten.",
  none: "Noch nichts angesehen.",
};

export const pathsWorldCoverageTexts: Record<Lang, PathsWorldCoverageTexts> = { en, de };
