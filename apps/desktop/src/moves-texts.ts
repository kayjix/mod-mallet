// Texts of moving objects a little instead of hiding them (ADR 0060), kept
// apart from `i18n.ts` like the texts of every newer part of the window.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";
import type { Compass, GroupMoveSummary } from "./selection";

/** A plugin's name for people: without its ending. */
const modName = (plugin: string) => plugin.replace(/\.(esp|esm|esl)$/i, "");

const compass: Record<Lang, Record<Compass, string>> = {
  en: {
    n: "north",
    ne: "north-east",
    e: "east",
    se: "south-east",
    s: "south",
    sw: "south-west",
    w: "west",
    nw: "north-west",
  },
  de: {
    n: "nach Norden",
    ne: "nach Nordosten",
    e: "nach Osten",
    se: "nach Südosten",
    s: "nach Süden",
    sw: "nach Südwesten",
    w: "nach Westen",
    nw: "nach Nordwesten",
  },
};

export interface MovesTexts {
  move: string;
  moveTogether: (count: number) => string;
  moveHint: string;
  close: string;
  locked: string;
  someLocked: (count: number) => string;
  careful: string;
  step: string;
  turnStep: string;
  west: string;
  east: string;
  north: string;
  south: string;
  up: string;
  down: string;
  turnLeft: string;
  turnRight: string;
  /** How far an object is moved, in words; `null` parts are left out. */
  moved: (east: number, north: number, up: number, degrees: number) => string;
  notMoved: string;
  noLongerTouches: (name: string) => string;
  stillOverlaps: (name: string, centimetres: number) => string;
  nowOverlaps: (name: string, centimetres: number) => string;
  touchesNothing: string;
  boxesNote: string;
  walked: (pieces: number) => string;
  /** What a move does to the paths, in one line (ADR 0096). */
  carried: (paths: {
    carried: number;
    open: number;
    blocked: number;
    laid: number;
    doorsFollowed: number;
    lost: number;
    longer: number;
  }) => string;
  back: string;
  intoPlugin: string;
  spotMoved: (count: number) => string;
  spotHint: string;
  /** The patch page. */
  title: string;
  summary: (count: number) => string;
  create: string;
  creating: string;
  install: string;
  installHint: string;
  written: (moved: number, masters: string) => string;
  writtenLight: string;
  outdated: string;
  nothingWritten: string;
  refusedTitle: (count: number) => string;
  reasons: {
    "not-found": string;
    gone: string;
    "unknown-field": (field: string) => string;
    "name-not-found": string;
    "unsupported-game": string;
  };
  putAllBack: string;
  limits: string;
  /** Picking several objects and the move mode of the 3D views (ADR 0094). */
  picked: (count: number) => string;
  clearPicked: string;
  pickHint: string;
  moveMode: string;
  moveModeHint: string;
  moveModeEmpty: string;
  /** In the card: moving what is picked in the move mode. */
  startMove: (count: number) => string;
  dragHint: string;
  forward: string;
  backward: string;
  left: string;
  right: string;
  cancel: string;
  record: string;
  recordHint: string;
  /** The offset of a move being made, as numbers: east, north, up in game units, degrees clockwise. */
  readout: (east: number, north: number, up: number, degrees: number) => string;
  /** One line: what the move being made does. */
  groupSummary: (summary: GroupMoveSummary) => string;
  /** Some picked objects cannot be moved: take them out. */
  lockedTakeOut: (count: number) => string;
  /** After a move was recorded. */
  recorded: (count: number) => string;
  undoRecorded: string;
}

const centimetres = (units: number) => Math.round(Math.abs(units) * 1.428);

/** A length in game units for people: centimetres, or metres from one metre on. */
export const length = (units: number, lang: Lang) => {
  const cm = centimetres(units);
  if (cm >= 100) {
    const metres = (cm / 100).toFixed(cm >= 1000 ? 0 : 1);
    return `${lang === "de" ? metres.replace(".", ",") : metres} m`;
  }
  return `${cm} cm`;
};

const en: MovesTexts = {
  move: "Move a little",
  moveTogether: (count) => `Move the ${count} parts together`,
  moveHint:
    "Instead of hiding it, put it a little to one side, so both mods' buildings can stay. The game's file stays as it is; a small plugin carries the move.",
  close: "Done",
  locked: "The game relies on this staying where it is, so it cannot be moved.",
  someLocked: (count) =>
    count === 1
      ? "1 of the parts cannot be moved: the game relies on it staying where it is. Move the parts on their own instead."
      : `${count} of the parts cannot be moved: the game relies on them staying where they are. Move the parts on their own instead.`,
  careful: "The game may rely on where this stands. Move it only a little:",
  step: "Step",
  turnStep: "Turn by",
  west: "West",
  east: "East",
  north: "North",
  south: "South",
  up: "Up",
  down: "Down",
  turnLeft: "Turn anticlockwise",
  turnRight: "Turn clockwise",
  moved: (east, north, up, degrees) => {
    const parts = [
      east === 0 ? null : `${length(east, "en")} ${east > 0 ? "east" : "west"}`,
      north === 0 ? null : `${length(north, "en")} ${north > 0 ? "north" : "south"}`,
      up === 0 ? null : `${length(up, "en")} ${up > 0 ? "up" : "down"}`,
      degrees % 360 === 0
        ? null
        : `turned ${degrees > 180 ? 360 - degrees : degrees}° ${degrees > 180 ? "anticlockwise" : "clockwise"}`,
    ].filter((part) => part !== null);
    return `Moved ${parts.join(", ")}.`;
  },
  notMoved: "Where the mod put it.",
  noLongerTouches: (name) => `No longer touches ${name}.`,
  stillOverlaps: (name, cm) => `Still overlaps ${name} by about ${cm} cm.`,
  nowOverlaps: (name, cm) => `Now overlaps ${name} by about ${cm} cm.`,
  touchesNothing: "Touches nothing of another mod here.",
  boxesNote:
    "Measured by the boxes around the models, so a curved or open model may already be free a little earlier.",
  walked: (pieces) =>
    `Characters walk on this (${pieces === 1 ? "1 piece of path" : `${pieces} pieces of path`}). Their paths go along with it into the plugin of paths; the path sign beside it says what that does.`,
  carried: ({ carried, open, blocked, laid, doorsFollowed, lost, longer }) => {
    const parts: string[] = [];
    if (carried > 0) {
      parts.push(carried === 1 ? "1 piece goes along" : `${carried} pieces go along`);
    }
    if (open > 0) {
      parts.push(
        open === 1 ? "1 of their edges leads nowhere" : `${open} of their edges lead nowhere`,
      );
    }
    if (blocked > 0) {
      parts.push(`${blocked} cut out where it now stands`);
    }
    if (laid > 0) {
      parts.push(`${laid} laid anew`);
    }
    if (doorsFollowed > 0) {
      parts.push("the door's paths follow the door");
    }
    if (lost > 0) {
      parts.push(lost === 1 ? "1 place no longer reached" : `${lost} places no longer reached`);
    }
    if (longer > 0) {
      parts.push(
        longer === 1
          ? "1 place only by a long way round"
          : `${longer} places only by a long way round`,
      );
    }
    return parts.length === 0 ? "Paths: nothing changes." : `Paths: ${parts.join(" · ")}.`;
  },
  back: "Back to where it was",
  intoPlugin:
    "Moves go into the plugin Mod Mallet - Moves. Write and install it on the Patch page.",
  spotMoved: (count) =>
    count === 1
      ? "1 part is moved a little here instead of hidden."
      : `${count} parts are moved a little here instead of hidden.`,
  spotHint: "To keep both, pick a part in the view and move it a little to one side.",
  title: "Moved objects",
  summary: (count) => (count === 1 ? "1 object moved a little" : `${count} objects moved a little`),
  create: "Write the moves",
  creating: "Writing…",
  install: "Install the moves in Vortex",
  installHint:
    "Vortex installs the plugin Mod Mallet - Moves like a downloaded mod. Remove it there to put every object back.",
  written: (moved, masters) =>
    `Written: it moves ${moved === 1 ? "1 object" : `${moved} objects`} and loads after ${masters}.`,
  writtenLight: "It is flagged as light, so it takes no place in the load order.",
  outdated: "The moves changed since they were written. Write them again before installing.",
  nothingWritten: "None of the objects could be moved, so nothing was written.",
  refusedTitle: (count) =>
    count === 1 ? "1 object cannot be moved:" : `${count} objects cannot be moved:`,
  reasons: {
    "not-found": "it is no longer where it was. Scan again and move it anew.",
    gone: "the game no longer shows it.",
    "unknown-field": (field) =>
      `it carries data Mod Mallet does not know how to copy safely (${field}).`,
    "name-not-found": "the name of its place could not be read from the game's string tables.",
    "unsupported-game":
      "Mod Mallet writes plugins only for Skyrim Special Edition and Enderal so far.",
  },
  putAllBack: "Put all back",
  limits:
    "What moving cannot fix: the paths characters walk on, the distant view and loose things the game lets fall into place stay as they were.",
  picked: (count) => (count === 1 ? "1 object picked" : `${count} objects picked`),
  clearPicked: "Pick nothing (Esc)",
  pickHint:
    "Click picks an object, with what the magic wand takes along. Shift+click adds another with what the wand takes along, Ctrl+click adds or takes out one object alone. Esc picks nothing.",
  moveMode: "Move objects",
  moveModeHint:
    "Moves everything picked together: drag one of the picked objects on the ground, or use the arrows and their keys. Done records the move, Cancel leaves without it.",
  moveModeEmpty:
    "Pick the objects to move first: click one, then Ctrl+click to add or take out more.",
  startMove: (count) => (count === 1 ? "Move…" : `Move the ${count} picked together…`),
  dragHint:
    "Drag a picked object on the ground, or use the arrows. They turn about the middle of what is picked.",
  forward: "Away from you",
  backward: "Towards you",
  left: "Left",
  right: "Right",
  cancel: "Cancel",
  record: "Done",
  recordHint:
    "Records one move per object. It goes into the plugin Mod Mallet - Moves, written on the Patch page.",
  readout: (east, north, up, degrees) => {
    const signed = (units: number, plus: string, minus: string) =>
      `${length(units, "en")} ${units >= 0 ? plus : minus}`;
    const turn = degrees % 360 > 180 ? 360 - (degrees % 360) : degrees % 360;
    return [
      signed(east, "east", "west"),
      signed(north, "north", "south"),
      signed(up, "up", "down"),
      `${turn}° ${degrees % 360 > 180 ? "anticlockwise" : "clockwise"}`,
    ].join(" · ");
  },
  groupSummary: (summary) => {
    const objects = summary.count === 1 ? "1 object" : `${summary.count} objects`;
    const mods = summary.byMod
      .map(({ plugin, count }) => `${count} of ${modName(plugin)}`)
      .join(", ");
    const along =
      summary.companions === 0
        ? ""
        : ` with the ${summary.companions === 1 ? "effect or marker" : `${summary.companions} effects and markers`} in them`;
    const ways = [
      summary.heading === null
        ? null
        : `${length(summary.along, "en")} ${compass.en[summary.heading]}`,
      summary.up === 0 ? null : `${length(summary.up, "en")} ${summary.up > 0 ? "up" : "down"}`,
      summary.turn === 0
        ? null
        : `turned ${Math.abs(summary.turn)}° ${summary.turn > 0 ? "clockwise" : "anticlockwise"}`,
    ].filter((part) => part !== null);
    return ways.length === 0
      ? `${objects} picked (${mods}); not moved yet.`
      : `Moves ${objects} (${mods})${along}: ${ways.join(", ")}.`;
  },
  lockedTakeOut: (count) =>
    count === 1
      ? "1 picked object cannot be moved: the game relies on it staying where it is. Take it out with Ctrl+click to record the move."
      : `${count} picked objects cannot be moved: the game relies on them staying where they are. Take them out with Ctrl+click to record the move.`,
  recorded: (count) => (count === 1 ? "1 object moved." : `${count} objects moved.`),
  undoRecorded: "Undo the move",
};

const de: MovesTexts = {
  move: "Ein Stück verschieben",
  moveTogether: (count) => `Die ${count} Teile zusammen verschieben`,
  moveHint:
    "Statt es auszublenden, rück es ein Stück zur Seite, damit die Bauten beider Mods bleiben können. Die Datei des Spiels bleibt, wie sie ist; ein kleines Plugin trägt die Verschiebung.",
  close: "Fertig",
  locked:
    "Das Spiel verlässt sich darauf, dass es dort steht, darum lässt es sich nicht verschieben.",
  someLocked: (count) =>
    count === 1
      ? "1 der Teile lässt sich nicht verschieben: Das Spiel verlässt sich darauf, dass es dort steht. Verschieb die Teile stattdessen einzeln."
      : `${count} der Teile lassen sich nicht verschieben: Das Spiel verlässt sich darauf, dass sie dort stehen. Verschieb die Teile stattdessen einzeln.`,
  careful: "Das Spiel verlässt sich vielleicht darauf, wo es steht. Verschieb es nur ein wenig:",
  step: "Schritt",
  turnStep: "Drehen um",
  west: "Westen",
  east: "Osten",
  north: "Norden",
  south: "Süden",
  up: "Hoch",
  down: "Runter",
  turnLeft: "Gegen den Uhrzeigersinn drehen",
  turnRight: "Im Uhrzeigersinn drehen",
  moved: (east, north, up, degrees) => {
    const parts = [
      east === 0 ? null : `${length(east, "de")} nach ${east > 0 ? "Osten" : "Westen"}`,
      north === 0 ? null : `${length(north, "de")} nach ${north > 0 ? "Norden" : "Süden"}`,
      up === 0 ? null : `${length(up, "de")} ${up > 0 ? "hoch" : "runter"}`,
      degrees % 360 === 0
        ? null
        : `${degrees > 180 ? 360 - degrees : degrees}° ${degrees > 180 ? "gegen den Uhrzeigersinn" : "im Uhrzeigersinn"} gedreht`,
    ].filter((part) => part !== null);
    return `Verschoben: ${parts.join(", ")}.`;
  },
  notMoved: "Wo die Mod es hingestellt hat.",
  noLongerTouches: (name) => `Berührt ${name} nicht mehr.`,
  stillOverlaps: (name, cm) => `Ragt noch etwa ${cm} cm in ${name}.`,
  nowOverlaps: (name, cm) => `Ragt jetzt etwa ${cm} cm in ${name}.`,
  touchesNothing: "Berührt hier nichts einer anderen Mod.",
  boxesNote:
    "Gemessen an den Kästen um die Modelle; ein gebogenes oder offenes Modell ist vielleicht schon etwas früher frei.",
  walked: (pieces) =>
    `Hier laufen Figuren (${pieces === 1 ? "1 Wegstück" : `${pieces} Wegstücke`}). Ihre Wege wandern mit ins Plugin der Wege; das Wegzeichen daneben sagt, was das bewirkt.`,
  carried: ({ carried, open, blocked, laid, doorsFollowed, lost, longer }) => {
    const parts: string[] = [];
    if (carried > 0) {
      parts.push(carried === 1 ? "1 Stück wandert mit" : `${carried} Stücke wandern mit`);
    }
    if (open > 0) {
      parts.push(open === 1 ? "1 Rand führt ins Leere" : `${open} Ränder führen ins Leere`);
    }
    if (blocked > 0) {
      parts.push(`${blocked} am neuen Platz ausgeschnitten`);
    }
    if (laid > 0) {
      parts.push(`${laid} neu gelegt`);
    }
    if (doorsFollowed > 0) {
      parts.push("die Türwege folgen der Tür");
    }
    if (lost > 0) {
      parts.push(lost === 1 ? "1 Ort nicht mehr erreichbar" : `${lost} Orte nicht mehr erreichbar`);
    }
    if (longer > 0) {
      parts.push(
        longer === 1
          ? "1 Ort nur über einen langen Umweg"
          : `${longer} Orte nur über einen langen Umweg`,
      );
    }
    return parts.length === 0 ? "Wege: Es ändert sich nichts." : `Wege: ${parts.join(" · ")}.`;
  },
  back: "Zurück an seinen Platz",
  intoPlugin:
    "Verschiebungen kommen ins Plugin Mod Mallet - Moves. Schreib und installier es auf der Seite Patch.",
  spotMoved: (count) =>
    count === 1
      ? "1 Teil ist hier ein Stück verschoben statt ausgeblendet."
      : `${count} Teile sind hier ein Stück verschoben statt ausgeblendet.`,
  spotHint: "Um beide zu behalten, wähl ein Teil in der Ansicht und rück es ein Stück zur Seite.",
  title: "Verschobene Objekte",
  summary: (count) =>
    count === 1 ? "1 Objekt ein Stück verschoben" : `${count} Objekte ein Stück verschoben`,
  create: "Verschiebungen schreiben",
  creating: "Wird geschrieben …",
  install: "Verschiebungen in Vortex installieren",
  installHint:
    "Vortex installiert das Plugin Mod Mallet - Moves wie eine heruntergeladene Mod. Entfernst du es dort, steht alles wieder an seinem Platz.",
  written: (moved, masters) =>
    `Geschrieben: Es verschiebt ${moved === 1 ? "1 Objekt" : `${moved} Objekte`} und lädt nach ${masters}.`,
  writtenLight: "Es ist als leicht markiert und nimmt keinen Platz in der Ladereihenfolge.",
  outdated:
    "Die Verschiebungen haben sich geändert, seit sie geschrieben wurden. Schreib sie neu, bevor du installierst.",
  nothingWritten: "Keines der Objekte ließ sich verschieben, darum wurde nichts geschrieben.",
  refusedTitle: (count) =>
    count === 1
      ? "1 Objekt lässt sich nicht verschieben:"
      : `${count} Objekte lassen sich nicht verschieben:`,
  reasons: {
    "not-found": "Es steht nicht mehr, wo es stand. Prüf neu und verschieb es noch einmal.",
    gone: "Das Spiel zeigt es nicht mehr.",
    "unknown-field": (field) =>
      `Es trägt Daten, die Mod Mallet nicht sicher kopieren kann (${field}).`,
    "name-not-found":
      "Der Name seines Ortes ließ sich nicht aus den Texttabellen des Spiels lesen.",
    "unsupported-game":
      "Mod Mallet schreibt Plugins bisher nur für Skyrim Special Edition und Enderal.",
  },
  putAllBack: "Alle zurückstellen",
  limits:
    "Was Verschieben nicht richtet: Die Wege der Figuren, die Fernsicht und lose Dinge, die das Spiel an ihren Platz fallen lässt, bleiben, wie sie waren.",
  picked: (count) => (count === 1 ? "1 Objekt gewählt" : `${count} Objekte gewählt`),
  clearPicked: "Nichts wählen (Esc)",
  pickHint:
    "Ein Klick wählt ein Objekt mit dem, was der Zauberstab mitnimmt. Umschalt+Klick fügt ein weiteres mit dem hinzu, was der Zauberstab mitnimmt, Strg+Klick nimmt ein einzelnes Objekt dazu oder heraus. Esc wählt nichts.",
  moveMode: "Objekte bewegen",
  moveModeHint:
    "Bewegt alles Gewählte zusammen: Zieh eines der gewählten Objekte über den Boden oder nimm die Pfeile und ihre Tasten. Fertig hält die Verschiebung fest, Abbrechen verlässt sie ohne.",
  moveModeEmpty:
    "Wähl zuerst die Objekte, die sich bewegen sollen: Klick eines an, dann nimm mit Strg+Klick weitere dazu oder heraus.",
  startMove: (count) => (count === 1 ? "Bewegen …" : `Die ${count} gewählten zusammen bewegen …`),
  dragHint:
    "Zieh ein gewähltes Objekt über den Boden oder nimm die Pfeile. Gedreht wird um die Mitte des Gewählten.",
  forward: "Von dir weg",
  backward: "Zu dir her",
  left: "Links",
  right: "Rechts",
  cancel: "Abbrechen",
  record: "Fertig",
  recordHint:
    "Hält für jedes Objekt eine Verschiebung fest. Sie kommt ins Plugin Mod Mallet - Moves, das auf der Seite Patch geschrieben wird.",
  readout: (east, north, up, degrees) => {
    const signed = (units: number, plus: string, minus: string) =>
      `${length(units, "de")} ${units >= 0 ? plus : minus}`;
    const turn = degrees % 360 > 180 ? 360 - (degrees % 360) : degrees % 360;
    return [
      signed(east, "Osten", "Westen"),
      signed(north, "Norden", "Süden"),
      signed(up, "hoch", "runter"),
      `${turn}° ${degrees % 360 > 180 ? "gegen den Uhrzeigersinn" : "im Uhrzeigersinn"}`,
    ].join(" · ");
  },
  groupSummary: (summary) => {
    const objects = summary.count === 1 ? "1 Objekt" : `${summary.count} Objekte`;
    const mods = summary.byMod
      .map(({ plugin, count }) => `${count} von ${modName(plugin)}`)
      .join(", ");
    const along =
      summary.companions === 0
        ? ""
        : ` samt ${summary.companions === 1 ? "1 Effekt oder Markierung" : `${summary.companions} Effekten und Markierungen`} darin`;
    const ways = [
      summary.heading === null
        ? null
        : `${length(summary.along, "de")} ${compass.de[summary.heading]}`,
      summary.up === 0 ? null : `${length(summary.up, "de")} ${summary.up > 0 ? "hoch" : "runter"}`,
      summary.turn === 0
        ? null
        : `${Math.abs(summary.turn)}° ${summary.turn > 0 ? "im Uhrzeigersinn" : "gegen den Uhrzeigersinn"} gedreht`,
    ].filter((part) => part !== null);
    return ways.length === 0
      ? `${objects} gewählt (${mods}); noch nicht bewegt.`
      : `Bewegt ${objects} (${mods})${along}: ${ways.join(", ")}.`;
  },
  lockedTakeOut: (count) =>
    count === 1
      ? "1 gewähltes Objekt lässt sich nicht bewegen: Das Spiel verlässt sich darauf, dass es dort steht. Nimm es mit Strg+Klick heraus, um die Verschiebung festzuhalten."
      : `${count} gewählte Objekte lassen sich nicht bewegen: Das Spiel verlässt sich darauf, dass sie dort stehen. Nimm sie mit Strg+Klick heraus, um die Verschiebung festzuhalten.`,
  recorded: (count) => (count === 1 ? "1 Objekt verschoben." : `${count} Objekte verschoben.`),
  undoRecorded: "Verschiebung zurücknehmen",
};

export const movesTexts: Record<Lang, MovesTexts> = { en, de };

/** The texts of moves in the window's language. */
export function useMovesTexts(): MovesTexts {
  return movesTexts[useSession().lang];
}
