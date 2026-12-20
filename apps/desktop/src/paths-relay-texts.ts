// Texts of the button that lays the paths of a place anew (package 2C).

import type { Lang } from "./i18n";
import type { Tier } from "./paths-relay";

/** Why corner gaps stay open, as counts of those left. */
export interface JointsWhy {
  steep?: number;
  solid?: number;
  wide?: number;
  covered?: number;
  misshapen?: number;
  unread?: number;
  closedIn?: number;
}

/** The reasons of the gaps left open, as "too steep" or "1 too steep, 2 too wide"; empty where none is known. */
function because(
  why: JointsWhy,
  left: number,
  labels: Record<keyof JointsWhy, string>,
  brackets: [string, string],
) {
  const parts = (["steep", "solid", "wide", "covered", "misshapen", "unread", "closedIn"] as const)
    .map((key) => [key, why[key] ?? 0] as const)
    .filter(([, count]) => count > 0)
    .map(([key, count]) => (count === left ? labels[key] : `${count} ${labels[key]}`));
  return parts.length === 0 ? "" : `${brackets[0]}${parts.join(", ")}${brackets[1]}`;
}

export interface PathsRelayTexts {
  /** The button. */
  lay: string;
  /** Its tooltip: what it does and when to use it. */
  hint: string;
  checking: string;
  /** The tier of the result, as a chip, and what it means as its tooltip. */
  tier: Record<Tier, string>;
  tierHint: Record<Tier, string>;
  /** Added to the tooltip of the tier where some of the proof rests on old paths put back. */
  leansOnOld: string;
  /** What was done about corners where new paths met others at a point only: joined, left. */
  joints: (joined: number, left: number, why: JointsWhy) => string;
  /** What the new paths do. */
  result: (takenOut: number, laid: number, squareMetres: number) => string;
  reached: (count: number) => string;
  reachedHint: (names: string) => string;
  lost: (count: number) => string;
  lostHint: (names: string) => string;
  /** A floor of a room where paths were taken out and none were laid, and what to do about it. */
  unlaidFloors: (count: number) => string;
  unlaidFloorsHint: string;
  /** New paths on something moved that no way leads onto, and why. */
  apart: (count: number) => string;
  apartHint: string;
  /** Added to the tooltip of the tier: something moved was joined by steps across; empty for none. */
  steps: (count: number) => string;
  /** Edges the nets of new paths could not be laid along, as a chip, and what that means as its tooltip. */
  unkept: (count: number) => string;
  unkeptHint: string;
  keep: string;
  discard: string;
  kept: string;
  undo: string;
}

const en: PathsRelayTexts = {
  lay: "Lay the paths of this place anew",
  hint: "Mod Mallet takes the place as it looks after your patch (the winners, hidden things gone, moved things where they now stand) and lays its paths again, joined to the paths around. Paths that already fit are kept first: use this where they cannot be joined, where two nets lie over each other or where a mod replaced them. Nothing changes until you keep it and write the patch.",
  checking: "Working out the paths…",
  tier: { good: "Good", okay: "Okay", experimental: "Experimental" },
  tierHint: {
    good: "The new paths cover the ground, keep their distance from walls and reach every door and marker there; nothing characters reach today is lost.",
    okay: "The new paths cover most of the ground and reach most doors and markers. Look at them in the view before you keep them.",
    experimental:
      "The new paths miss ground, doors or markers, or lose a place. Look at them closely; Automatic never keeps these.",
  },
  leansOnOld: "Part of this rests on old paths that were put back where they were.",
  joints: (joined, left, why) => {
    const gaps = (count: number) => (count === 1 ? "1 corner gap" : `${count} corner gaps`);
    if (left === 0) {
      return `${gaps(joined)} joined`;
    }
    const reason = because(
      why,
      left,
      {
        steep: "too steep",
        solid: "something solid in the way",
        wide: "too wide",
        covered: "other paths in the way",
        misshapen: "no room for a proper triangle",
        unread: "paths there could not be read",
        closedIn: "nothing to attach to",
      },
      [" (", ")"],
    );
    return joined === 0
      ? `${gaps(left)} left open${reason}`
      : `${gaps(joined)} joined, ${left} left open${reason}`;
  },
  result: (takenOut, laid, squareMetres) =>
    `${takenOut} taken out, ${laid} laid anew (about ${squareMetres} m²)`,
  reached: (count) => (count === 1 ? "1 place reached again" : `${count} places reached again`),
  reachedHint: (names) => `Characters then reach: ${names}.`,
  lost: (count) => (count === 1 ? "1 place lost" : `${count} places lost`),
  lostHint: (names) =>
    `Characters reach these today and not with the new paths: ${names}. They stood where something is hidden or moved, or were reached only through it.`,
  apart: (count) => (count === 1 ? "1 part stands alone" : `${count} parts stand alone`),
  apartHint:
    "New paths lie on something you moved, but nothing leads onto them: it stands more than a step away from the paths around. Characters who start there can walk about on it; nobody else gets there. Move it to within a step of a pier or the ground and lay the paths again to join it.",
  steps: (count) =>
    count === 0
      ? ""
      : count === 1
        ? "What you moved is joined to the paths beside it by 1 step across."
        : `What you moved is joined to the paths beside it by ${count} steps across.`,
  unkept: (count) => (count === 1 ? "1 edge not followed" : `${count} edges not followed`),
  unkeptHint:
    "At this many edges the new paths could not be laid exactly along the edge of the paths around them, or along the edge of the new ground. That is normal where floors lie above each other, such as a stair under a gallery. Where new paths do not join the ones around them, look there first in the view.",
  unlaidFloors: (count) => (count === 1 ? "1 floor not laid" : `${count} floors not laid`),
  unlaidFloorsHint:
    "The old paths of this place lay on several floors. Paths were taken out on this floor and none were laid there: characters on it have no paths in the patch. Look at each floor in the view; if the generator could not lay it, mend it with the path tools.",
  keep: "Keep in the patch",
  discard: "Discard",
  kept: "Laid anew in the patch",
  undo: "Take it back",
};

const de: PathsRelayTexts = {
  lay: "Wege dieses Ortes neu verlegen",
  hint: "Mod Mallet nimmt den Ort, wie er nach deinem Patch aussieht (die Gewinner, Verstecktes weg, Verschobenes am neuen Platz), und legt seine Wege neu, verbunden mit den Wegen ringsum. Wege, die schon passen, bleiben zuerst erhalten: Nimm das, wo sie sich nicht verbinden lassen, wo zwei Netze übereinanderliegen oder wo eine Mod sie ersetzt hat. Nichts ändert sich, bis du es behältst und den Patch schreibst.",
  checking: "Die Wege werden berechnet …",
  tier: { good: "Gut", okay: "Okay", experimental: "Experimentell" },
  tierHint: {
    good: "Die neuen Wege decken den Boden ab, halten Abstand zu Wänden und erreichen jede Tür und Markierung dort; nichts, was Figuren heute erreichen, geht verloren.",
    okay: "Die neuen Wege decken das meiste des Bodens ab und erreichen die meisten Türen und Markierungen. Sieh sie dir in der Ansicht an, bevor du sie behältst.",
    experimental:
      "Den neuen Wegen fehlen Boden, Türen oder Markierungen, oder ein Ort geht verloren. Sieh sie dir genau an; die Automatik behält so etwas nie.",
  },
  leansOnOld: "Ein Teil davon beruht auf alten Wegen, die wieder an ihren Platz gesetzt wurden.",
  joints: (joined, left, why) => {
    const gaps = (count: number) => (count === 1 ? "1 Eckenlücke" : `${count} Eckenlücken`);
    if (left === 0) {
      return `${gaps(joined)} geschlossen`;
    }
    const reason = because(
      why,
      left,
      {
        steep: "zu steil",
        solid: "etwas Festes im Weg",
        wide: "zu weit",
        covered: "andere Wege im Weg",
        misshapen: "kein Platz für ein brauchbares Dreieck",
        unread: "Wege dort nicht lesbar",
        closedIn: "nichts zum Anschließen",
      },
      [" (", ")"],
    );
    const stayed = left === 1 ? "blieb" : "blieben";
    return joined === 0
      ? `${gaps(left)} ${stayed} offen${reason}`
      : `${gaps(joined)} geschlossen, ${left} ${stayed} offen${reason}`;
  },
  result: (takenOut, laid, squareMetres) =>
    `${takenOut} herausgenommen, ${laid} neu gelegt (etwa ${squareMetres} m²)`,
  reached: (count) => (count === 1 ? "1 Ort wieder erreicht" : `${count} Orte wieder erreicht`),
  reachedHint: (names) => `Figuren erreichen dann: ${names}.`,
  lost: (count) => (count === 1 ? "1 Ort verloren" : `${count} Orte verloren`),
  lostHint: (names) =>
    `Figuren erreichen diese heute, mit den neuen Wegen aber nicht: ${names}. Sie standen dort, wo etwas versteckt oder verschoben wird, oder waren nur dadurch erreichbar.`,
  apart: (count) => (count === 1 ? "1 Teil steht für sich" : `${count} Teile stehen für sich`),
  apartHint:
    "Neue Wege liegen auf etwas, das du verschoben hast, aber nichts führt auf sie: Es steht mehr als einen Schritt von den Wegen ringsum entfernt. Figuren, die dort starten, können darauf herumgehen; sonst kommt niemand hin. Schiebe es bis auf einen Schritt an einen Steg oder den Boden heran und verlege die Wege neu, dann wird es verbunden.",
  steps: (count) =>
    count === 0
      ? ""
      : count === 1
        ? "Was du verschoben hast, ist durch 1 Schritt mit den Wegen daneben verbunden."
        : `Was du verschoben hast, ist durch ${count} Schritte mit den Wegen daneben verbunden.`,
  unkept: (count) =>
    count === 1 ? "1 Kante nicht eingehalten" : `${count} Kanten nicht eingehalten`,
  unkeptHint:
    "An so vielen Kanten ließen sich die neuen Wege nicht genau am Rand der Wege ringsum oder am Rand des neuen Bodens entlang legen. Wo Böden übereinander liegen, etwa eine Treppe unter einer Galerie, ist das normal. Schließen neue Wege nicht an die Wege ringsum an, sieh dort in der Ansicht zuerst nach.",
  unlaidFloors: (count) =>
    count === 1 ? "1 Stockwerk nicht verlegt" : `${count} Stockwerke nicht verlegt`,
  unlaidFloorsHint:
    "Die alten Wege dieses Ortes lagen auf mehreren Stockwerken. Auf diesem Stockwerk wurden Wege herausgenommen und keine neu gelegt: Figuren dort haben im Patch keine Wege. Sieh dir jedes Stockwerk in der Ansicht an; wenn der Generator es nicht legen konnte, bessere es mit den Wege-Werkzeugen aus.",
  keep: "Im Patch behalten",
  discard: "Verwerfen",
  kept: "Im Patch neu verlegt",
  undo: "Zurücknehmen",
};

export const pathsRelayTexts: Record<Lang, PathsRelayTexts> = { en, de };
