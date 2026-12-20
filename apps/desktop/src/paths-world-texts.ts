// The words of the module "Mallet your world" under the Paths page:
// the three choices, the run, the groups of what it found. English and
// German. The page carries no lines of explanation: what needs saying is a
// tooltip.

import type { SlitCount } from "./generated/world-check";
import type { Lang } from "./i18n";

export interface PathsWorldTexts {
  /** The button that opens the module, and its name for a screen reader. */
  open: string;
  openHint: string;
  close: string;
  /** The three choices. */
  scopeLabel: string;
  scopeTouched: string;
  scopeTouchedHint: string;
  scopeArea: string;
  scopeAreaHint: string;
  scopeAreaNone: string;
  scopeWhole: string;
  scopeWholeHint: string;
  styleLabel: string;
  styleMinimal: string;
  styleMinimalHint: string;
  styleThorough: string;
  styleThoroughHint: string;
  coresLabel: string;
  coresFew: (threads: number) => string;
  coresHalf: string;
  coresAll: string;
  coresHint: string;
  /** What a run is expected to take. */
  estimate: (time: string, threads: number, guess: boolean) => string;
  seconds: (n: number) => string;
  minutes: (n: number) => string;
  /** The run. */
  start: string;
  startAgain: string;
  confirmWhole: (time: string) => string;
  confirmYes: string;
  confirmNo: string;
  pause: string;
  resume: string;
  stop: string;
  paused: string;
  reading: string;
  looking: (done: number, total: number) => string;
  checking: (done: number, total: number) => string;
  finished: (found: number) => string;
  stopped: (found: number) => string;
  failed: (count: number) => string;
  skipped: (count: number) => string;
  nothingFound: string;
  changed: (count: number) => string;
  /** Said beside it: why the first check after an upgrade lists places. */
  changedHint: string;
  /** The groups. */
  groupLabel: string;
  group: Record<"repairable" | "intentional" | "not-judged" | "unrepairable", string>;
  groupHint: Record<"repairable" | "intentional" | "not-judged" | "unrepairable", string>;
  /** What a place holds, in one line. */
  buried: (count: number) => string;
  floating: (count: number) => string;
  slitsClosed: (count: number) => string;
  displaced: string;
  inside: (count: number) => string;
  notJudged: (count: number) => string;
  /** How many buried paths are left alone, because something hangs on them. */
  protectedPaths: (count: number) => string;
  /** What hangs on them, for the tooltip. */
  protectedHint: string;
  /** The tooltip of a place whose earlier paths are not brought back, with the reason. */
  graftRefused: (reason: string) => string;
  /** The mark on such a place. */
  laterBuilt: string;
  /** Marks on a place. */
  kept: string;
  keptHint: string;
  malAway: string;
  changedHere: string;
  /** Accepting. */
  acceptAll: (count: number) => string;
  acceptAllHint: string;
  lookAtRest: string;
  lookAtRestHint: string;
  accepted: (count: number) => string;
  /** The place that is open. */
  keep: string;
  keepHint: string;
  takeBack: string;
  loading: string;
  noCheck: string;
  /** Where a mod was named in the legend. */
  legendCut: string;
  legendBack: (mod: string) => string;
  legendBackMany: string;
  legendSlits: string;
  legendSlitsOpen: string;
  legendLaid: string;
  /** The chip of a place where paths are laid anew, and what it says. */
  laidAnew: string;
  laidAnewHint: string;
  /** The line on an open card about the slits in roads (with how many stretches of the paths' edge were not looked at), and its tooltip. */
  slitsLine: (closed: number, left: number, unseen: number) => string;
  slitsHint: (slits: SlitCount) => string;
  listLabel: string;
}

const en: PathsWorldTexts = {
  open: "Mallet your world",
  openHint:
    "Looks through the world for paths that lie buried or that a mod pushed out, and offers to repair the safe ones. Only reads; nothing is written until you keep a repair in your patch.",
  close: "Back to the places",
  scopeLabel: "Which places",
  scopeTouched: "Touched by mods",
  scopeTouchedHint:
    "The places where a mod changed paths or placed things, and the places of the last scan.",
  scopeArea: "Around here",
  scopeAreaHint: "The cells around the place that is open.",
  scopeAreaNone: "Open a place first.",
  scopeWhole: "Whole world",
  scopeWholeHint: "Every cell of Tamriel that has paths. Takes the longest; you are asked first.",
  styleLabel: "How far",
  styleMinimal: "Minimal",
  styleMinimalHint:
    "Only cuts out paths buried in the ground and brings back paths a mod pushed out.",
  styleThorough: "Thorough",
  styleThoroughHint:
    "Does what Minimal does, and lays new paths over dry ground people can walk on where the only paths lie buried under it. Takes longer.",
  coresLabel: "Cores",
  coresFew: (threads) => `Few (${threads})`,
  coresHalf: "Half",
  coresAll: "All",
  coresHint:
    "How many cores the run may use. It always works at low priority, so the game and this window stay smooth.",
  estimate: (time, threads, guess) =>
    `${guess ? "About" : "Roughly"} ${time} on ${threads} ${threads === 1 ? "core" : "cores"}`,
  seconds: (n) => `${n} seconds`,
  minutes: (n) => (n === 1 ? "1 minute" : `${n} minutes`),
  start: "Mallet your world",
  startAgain: "Look again",
  confirmWhole: (time) => `The whole world takes about ${time}. Go on?`,
  confirmYes: "Go on",
  confirmNo: "Not now",
  pause: "Pause",
  resume: "Go on",
  stop: "Stop",
  paused: "Paused",
  reading: "Reading the setup…",
  looking: (done, total) =>
    `${done.toLocaleString()} of ${total.toLocaleString()} places looked at`,
  checking: (done, total) => `${done.toLocaleString()} of ${total.toLocaleString()} places checked`,
  finished: (found) =>
    found === 0
      ? "Done. Nothing to repair."
      : found === 1
        ? "Done. 1 place to repair."
        : `Done. ${found} places to repair.`,
  stopped: (found) => `Stopped. ${found === 1 ? "1 place" : `${found} places`} to repair so far.`,
  failed: (count) => `${count === 1 ? "1 cell" : `${count} cells`} could not be judged.`,
  skipped: (count) =>
    `${count === 1 ? "1 more place was" : `${count} more places were`} left out: a run checks only so many.`,
  nothingFound: "Nothing found here.",
  changed: (count) =>
    `${count === 1 ? "1 place changed" : `${count} places changed`} since the last run`,
  changedHint:
    "After an update of Mod Mallet the first check reads the world once more, because the way places are judged may have changed. It can then list places although nothing in your setup changed.",
  groupLabel: "What was found",
  group: {
    repairable: "Can be repaired",
    intentional: "On purpose or protected",
    "not-judged": "Not judged",
    unrepairable: "Not repairable",
  },
  groupHint: {
    repairable: "A repair passed its check here.",
    intentional:
      "The paths there are on purpose, carried by an object, or hang on doors and places characters walk to. Nothing is touched.",
    "not-judged": "A model or the land could not be read. Nothing is cut where it is not known.",
    unrepairable: "Nothing Mod Mallet can do safely here today.",
  },
  buried: (count) => (count === 1 ? "1 path buried" : `${count} paths buried`),
  floating: (count) => (count === 1 ? "1 path in the air" : `${count} paths in the air`),
  slitsClosed: (count) => (count === 1 ? "1 road gap" : `${count} road gaps`),
  displaced: "paths pushed out",
  inside: (count) => (count === 1 ? "1 path inside a thing" : `${count} paths inside things`),
  notJudged: (count) => (count === 1 ? "1 not judged" : `${count} not judged`),
  protectedPaths: (count) => (count === 1 ? "1 left alone" : `${count} left alone`),
  protectedHint:
    "Doors, places characters walk to, switches, where people start and markers hang on these paths, within about four metres, or people walk on the ground just above them and it has no other paths. Nothing there is cut.",
  graftRefused: (reason) => `The earlier paths stay out: ${reason}`,
  laterBuilt: "Later paths stay",
  kept: "Kept",
  keptHint: "This repair is in your patch.",
  malAway: "Mal stays away here",
  changedHere: "Something changed here.",
  acceptAll: (count) => `Accept all ${count} good ones`,
  acceptAllHint:
    "Keeps every repairable place in your patch, except those Mal was told to stay away from. New paths are only taken where they are rated good; the others wait for you to look at them. Nothing is written until the patch is written, and each place is checked again then.",
  lookAtRest: "Look at the rest",
  lookAtRestHint: "Opens the next place that is not kept yet.",
  accepted: (count) => (count === 1 ? "1 place kept" : `${count} places kept`),
  keep: "Keep this repair",
  keepHint: "Puts the repair of this place into your patch. You can take it back any time.",
  takeBack: "Take back",
  loading: "Reading the place…",
  noCheck: "This place could not be read.",
  legendCut: "Paths cut out",
  legendBack: (mod) => `Paths of ${mod} brought back`,
  legendBackMany: "Paths brought back",
  legendSlits: "Gaps in roads closed",
  legendSlitsOpen: "Gaps in roads left open",
  legendLaid: "Paths laid anew",
  laidAnew: "Laid anew",
  laidAnewHint: "New paths are laid over ground whose only paths lie buried under it.",
  slitsLine: (closed, left, unseen) =>
    [
      closed > 0
        ? closed === 1
          ? "1 gap in a road closed"
          : `${closed} gaps in roads closed`
        : "",
      left > 0 ? (left === 1 ? "1 left open" : `${left} left open`) : "",
      unseen > 0 ? `${unseen} not checked` : "",
    ]
      .filter((part) => part !== "")
      .join(", "),
  slitsHint: (slits) =>
    [
      `Narrow gaps (up to about two metres) in the paths over a road are closed where the ground between is flat enough, free of objects, dry and away from doors and places characters walk to.`,
      `Closed: ${slits.closed}.`,
      `Left open: ${slits.leftWide} too wide, ${slits.leftWater} over water, ${slits.leftDoor} at a door, ${slits.leftAnchor} near a place characters walk to or start from, ${slits.leftBlocked} with something in the way.`,
      (slits.unseenEdges ?? 0) > 0
        ? `Not checked: ${slits.unseenEdges} stretches of the paths' edge over a road, because this place has too many of them or they are too long. Gaps there are neither closed nor counted.`
        : "",
    ]
      .filter((part) => part !== "")
      .join(" "),
  listLabel: "Mallet your world",
};

const de: PathsWorldTexts = {
  open: "Mallet your world",
  openHint:
    "Sucht in der Welt nach Wegen, die unter dem Boden liegen oder die eine Mod verdrängt hat, und bietet an, die sicheren zu reparieren. Liest nur; geschrieben wird erst, wenn du eine Reparatur in deinen Patch nimmst.",
  close: "Zurück zu den Orten",
  scopeLabel: "Welche Orte",
  scopeTouched: "Von Mods berührt",
  scopeTouchedHint:
    "Die Orte, an denen eine Mod Wege geändert oder Dinge gesetzt hat, und die Orte des letzten Scans.",
  scopeArea: "Hier herum",
  scopeAreaHint: "Die Zellen um den Ort, der gerade offen ist.",
  scopeAreaNone: "Öffne erst einen Ort.",
  scopeWhole: "Ganze Welt",
  scopeWholeHint: "Jede Zelle von Tamriel mit Wegen. Dauert am längsten; du wirst vorher gefragt.",
  styleLabel: "Wie weit",
  styleMinimal: "Minimal",
  styleMinimalHint:
    "Schneidet nur Wege heraus, die im Boden liegen, und holt Wege zurück, die eine Mod verdrängt hat.",
  styleThorough: "Gründlich",
  styleThoroughHint:
    "Tut, was Minimal tut, und legt neue Wege über trockenen, begehbaren Boden, dessen einzige Wege vergraben darunter liegen. Dauert länger.",
  coresLabel: "Kerne",
  coresFew: (threads) => `Wenig (${threads})`,
  coresHalf: "Die Hälfte",
  coresAll: "Alle",
  coresHint:
    "Wie viele Kerne der Lauf nutzen darf. Er arbeitet immer mit niedriger Priorität, damit Spiel und Fenster flüssig bleiben.",
  estimate: (time, threads, guess) =>
    `${guess ? "Etwa" : "Ungefähr"} ${time} auf ${threads} ${threads === 1 ? "Kern" : "Kernen"}`,
  seconds: (n) => `${n} Sekunden`,
  minutes: (n) => (n === 1 ? "1 Minute" : `${n} Minuten`),
  start: "Mallet your world",
  startAgain: "Nochmal ansehen",
  confirmWhole: (time) => `Die ganze Welt dauert etwa ${time}. Weiter?`,
  confirmYes: "Weiter",
  confirmNo: "Jetzt nicht",
  pause: "Pause",
  resume: "Weiter",
  stop: "Stopp",
  paused: "Pausiert",
  reading: "Das Setup wird gelesen …",
  looking: (done, total) =>
    `${done.toLocaleString("de")} von ${total.toLocaleString("de")} Orten angesehen`,
  checking: (done, total) =>
    `${done.toLocaleString("de")} von ${total.toLocaleString("de")} Orten geprüft`,
  finished: (found) =>
    found === 0
      ? "Fertig. Nichts zu reparieren."
      : found === 1
        ? "Fertig. 1 Ort zu reparieren."
        : `Fertig. ${found} Orte zu reparieren.`,
  stopped: (found) => `Gestoppt. Bisher ${found === 1 ? "1 Ort" : `${found} Orte`} zu reparieren.`,
  failed: (count) =>
    `${count === 1 ? "1 Zelle" : `${count} Zellen`} konnte${count === 1 ? "" : "n"} nicht beurteilt werden.`,
  skipped: (count) =>
    `${count === 1 ? "1 weiterer Ort wurde" : `${count} weitere Orte wurden`} ausgelassen: Ein Lauf prüft nur so viele.`,
  nothingFound: "Hier wurde nichts gefunden.",
  changed: (count) => `${count === 1 ? "1 Ort" : `${count} Orte`} seit dem letzten Lauf geändert`,
  changedHint:
    "Nach einem Update von Mod Mallet liest die erste Prüfung die Welt noch einmal, weil sich die Art, Orte zu beurteilen, geändert haben kann. Sie kann dann Orte nennen, obwohl sich an deiner Einrichtung nichts geändert hat.",
  groupLabel: "Was gefunden wurde",
  group: {
    repairable: "Reparierbar",
    intentional: "Absicht oder geschützt",
    "not-judged": "Nicht beurteilt",
    unrepairable: "Nicht reparierbar",
  },
  groupHint: {
    repairable: "Eine Reparatur hat hier ihre Probe bestanden.",
    intentional:
      "Die Wege dort sind Absicht, von einem Objekt getragen oder hängen an Türen und Zielen von Figuren. Nichts wird angefasst.",
    "not-judged":
      "Ein Modell oder das Land ließ sich nicht lesen. Wo es nicht bekannt ist, wird nichts geschnitten.",
    unrepairable: "Hier kann Mod Mallet heute nichts sicher tun.",
  },
  buried: (count) => (count === 1 ? "1 Weg vergraben" : `${count} Wege vergraben`),
  floating: (count) => (count === 1 ? "1 Weg in der Luft" : `${count} Wege in der Luft`),
  slitsClosed: (count) => (count === 1 ? "1 Lücke in einer Straße" : `${count} Lücken in Straßen`),
  displaced: "Wege verdrängt",
  inside: (count) => (count === 1 ? "1 Weg in einem Ding" : `${count} Wege in Dingen`),
  notJudged: (count) => `${count} nicht beurteilt`,
  protectedPaths: (count) => `${count} unangetastet`,
  protectedHint:
    "An diesen Wegen hängen Türen, Orte, zu denen Figuren gehen, Schalter, Startpunkte von Figuren und Markierungen, im Umkreis von etwa vier Metern, oder Figuren gehen auf dem Boden knapp darüber, und der hat keine anderen Wege. Dort wird nichts herausgeschnitten.",
  graftRefused: (reason) => `Die früheren Wege bleiben draußen: ${reason}`,
  laterBuilt: "Spätere Wege bleiben",
  kept: "Übernommen",
  keptHint: "Diese Reparatur ist in deinem Patch.",
  malAway: "Mal bleibt hier weg",
  changedHere: "Hier hat sich etwas geändert.",
  acceptAll: (count) => `Alle ${count} guten übernehmen`,
  acceptAllHint:
    "Nimmt jeden reparierbaren Ort in deinen Patch, außer denen, bei denen Mal schweigen soll. Neue Wege werden nur übernommen, wo sie als gut bewertet sind; die anderen warten, bis du sie ansiehst. Geschrieben wird erst mit dem Patch, und jeder Ort wird dann noch einmal geprüft.",
  lookAtRest: "Den Rest ansehen",
  lookAtRestHint: "Öffnet den nächsten Ort, der noch nicht übernommen ist.",
  accepted: (count) => (count === 1 ? "1 Ort übernommen" : `${count} Orte übernommen`),
  keep: "Reparatur übernehmen",
  keepHint:
    "Nimmt die Reparatur dieses Ortes in deinen Patch. Du kannst sie jederzeit zurücknehmen.",
  takeBack: "Zurücknehmen",
  loading: "Der Ort wird gelesen …",
  noCheck: "Dieser Ort ließ sich nicht lesen.",
  legendCut: "Herausgeschnittene Wege",
  legendBack: (mod) => `Zurückgeholte Wege von ${mod}`,
  legendBackMany: "Zurückgeholte Wege",
  legendSlits: "Geschlossene Lücken in Straßen",
  legendSlitsOpen: "Offen gebliebene Lücken in Straßen",
  legendLaid: "Neu gelegte Wege",
  laidAnew: "Neu gelegt",
  laidAnewHint:
    "Über Boden, dessen einzige Wege vergraben darunter liegen, werden neue Wege gelegt.",
  slitsLine: (closed, left, unseen) =>
    [
      closed > 0
        ? closed === 1
          ? "1 Lücke in einer Straße geschlossen"
          : `${closed} Lücken in Straßen geschlossen`
        : "",
      left > 0 ? (left === 1 ? "1 bleibt offen" : `${left} bleiben offen`) : "",
      unseen > 0 ? `${unseen} nicht geprüft` : "",
    ]
      .filter((part) => part !== "")
      .join(", "),
  slitsHint: (slits) =>
    [
      "Schmale Lücken (bis etwa zwei Meter) in den Wegen über einer Straße werden geschlossen, wo der Boden dazwischen flach genug, frei von Objekten und trocken ist und weit von Türen und Zielen von Figuren liegt.",
      `Geschlossen: ${slits.closed}.`,
      `Offen geblieben: ${slits.leftWide} zu breit, ${slits.leftWater} über Wasser, ${slits.leftDoor} an einer Tür, ${slits.leftAnchor} nahe einem Ziel oder Startpunkt von Figuren, ${slits.leftBlocked} mit etwas im Weg.`,
      (slits.unseenEdges ?? 0) > 0
        ? `Nicht geprüft: ${slits.unseenEdges} Randstücke der Wege über einer Straße, weil dieser Ort zu viele davon hat oder sie zu lang sind. Lücken dort sind weder geschlossen noch gezählt.`
        : "",
    ]
      .filter((part) => part !== "")
      .join(" "),
  listLabel: "Mallet your world",
};

export const pathsWorldTexts: Record<Lang, PathsWorldTexts> = { en, de };
