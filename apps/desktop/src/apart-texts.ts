// Texts of moving one side of a collision apart, kept apart from `i18n.ts`
// like the texts of every newer part of the window.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";

export interface ApartTexts {
  /** The third choice beside hiding and keeping. */
  verb: string;
  title: string;
  hint: string;
  looking: string;
  /** Why nothing was proposed, by the engine's reason. */
  none: Record<"interior" | "not-read" | "nothing-found" | "anchored" | "no-free-place", string>;
  /** Which side moves, how many objects go with it, and what it stands on. */
  /** What stopped the places tried, where there is no variant. */
  tried: (total: number, ground: number, objects: number, ways: number) => string;
  summary: (moving: string, count: number, ground: "water" | "land" | "unknown") => string;
  stays: (other: string) => string;
  variant: Record<"nearest" | "left" | "right" | "turned", string>;
  variantHint: (metres: number, turn: number, score: number) => string;
  /** What to mind about a variant. */
  notes: Record<
    "crosses-cell" | "uneven-ground" | "ground-not-known" | "near-way" | "paths-cut",
    string
  >;
  fit: string;
  showNow: string;
  showNowHint: string;
  accept: string;
  acceptHint: string;
  accepted: (count: number) => string;
  putBack: string;
  close: string;
  pathsFollow: string;
  /** Whether characters reach the places that go along with the group, at their new spots. */
  reach: (total: number, lost: number) => string;
  /** After a move: whether characters reach the places that went along on the paths laid anew. */
  reachLaid: (total: number, lost: number) => string;
  /** The same where the paths laid anew are only offered, not taken yet. */
  reachOffered: (total: number, lost: number) => string;
  /** Said where the paths could not be laid anew after a move: they stay as they were. */
  relayFailed: string;
  /** Said once the paths of the place were laid anew after a move, rated good. */
  pathsLaid: string;
}

const en: ApartTexts = {
  verb: "Move",
  title: "Move one side apart",
  hint: "Sets the smaller side, with what stands on it and in it, down a little way off instead of hiding it. You see where first.",
  looking: "Looking for a free place…",
  none: {
    interior: "Only places outside are searched. In here, move it by hand.",
    "not-read": "The setup could not be read here.",
    "nothing-found": "None of these objects was found where the scan had it.",
    anchored: "The game relies on something on both sides, so neither can move.",
    "no-free-place":
      "No free place was found around it. Hide one side, or move it by hand to somewhere further.",
  },
  tried: (total, ground, objects, ways) =>
    `Of ${total} places tried, ${ground} are not on ground that suits it, ${objects} stand in other objects and ${ways} block a door, a pier or a road.`,
  summary: (moving, count, ground) =>
    `${moving} (${count === 1 ? "1 object" : `${count} objects`}${
      ground === "water" ? ", on the water" : ground === "land" ? ", on the land" : ""
    }) is set down elsewhere`,
  stays: (other) => `${other} stays where it is.`,
  variant: {
    nearest: "Nearest",
    left: "To the left",
    right: "To the right",
    turned: "Turned",
  },
  variantHint: (metres, turn, score) =>
    `${metres} m away${turn === 0 ? "" : `, turned ${Math.abs(turn)}° ${turn < 0 ? "anticlockwise" : "clockwise"}`}, fit ${score} of 100`,
  notes: {
    "crosses-cell":
      "It goes over the border of its cell, which the game may not load together with it.",
    "uneven-ground":
      "The land there is not level with where it stood, so a part may float or sink a little.",
    "ground-not-known": "The land there is not known, so the height stays as it is.",
    "near-way": "It stands near a door or a way it did not stand near before.",
    "paths-cut":
      "Some paths are cut or lead nowhere afterwards. The paths page offers to repair them.",
  },
  fit: "Fit",
  showNow: "Show where it stands now",
  showNowHint: "Switches the view between where it stands now and where this variant puts it.",
  accept: "Move it apart",
  acceptHint:
    "Records one move per object, the same as moving by hand; the paths go along into the plugin of paths.",
  accepted: (count) =>
    count === 1 ? "1 object moved apart." : `${count} objects moved apart. Each can be put back.`,
  putBack: "Put it all back",
  close: "Close",
  pathsFollow: "Their paths go along when the patch is written.",
  reach: (total, lost) =>
    lost === 0
      ? total === 1
        ? "The place that goes along is reached there."
        : `All ${total} places that go along are reached there.`
      : `${lost} of ${total} places that go along would be out of reach there.`,
  reachLaid: (total, lost) =>
    lost === 0
      ? total === 1
        ? "The place that went along is reached on the new paths."
        : `All ${total} places that went along are reached on the new paths.`
      : `${lost} of ${total} places that went along are out of reach on the new paths.`,
  reachOffered: (total, lost) =>
    lost === 0
      ? total === 1
        ? "The place that went along would be reached on the paths laid anew."
        : `All ${total} places that went along would be reached on the paths laid anew.`
      : `${lost} of ${total} places that went along would be out of reach on the paths laid anew.`,
  relayFailed: "The paths around the move could not be checked and stay as they were.",
  pathsLaid: "The paths of this place were laid anew; the result was rated good.",
};

const de: ApartTexts = {
  verb: "Verschieben",
  title: "Eine Seite auseinanderschieben",
  hint: "Setzt die kleinere Seite mit allem, was darauf und darin steht, ein Stück weiter weg, statt sie zu verstecken. Du siehst vorher, wohin.",
  looking: "Suche einen freien Platz …",
  none: {
    interior: "Gesucht wird nur draußen. Hier drin verschiebst du von Hand.",
    "not-read": "Das Setup konnte hier nicht gelesen werden.",
    "nothing-found": "Keines dieser Objekte wurde dort gefunden, wo der Scan es hatte.",
    anchored: "Das Spiel verlässt sich auf etwas auf beiden Seiten, also kann keine weichen.",
    "no-free-place":
      "Rundherum wurde kein freier Platz gefunden. Verstecke eine Seite oder verschiebe sie von Hand weiter weg.",
  },
  tried: (total, ground, objects, ways) =>
    `Von ${total} versuchten Plätzen liegen ${ground} nicht auf passendem Boden, ${objects} stehen in anderen Objekten und ${ways} versperren eine Tür, einen Steg oder eine Straße.`,
  summary: (moving, count, ground) =>
    `${moving} (${count === 1 ? "1 Objekt" : `${count} Objekte`}${
      ground === "water" ? ", auf dem Wasser" : ground === "land" ? ", auf dem Land" : ""
    }) wird woanders hingesetzt`,
  stays: (other) => `${other} bleibt, wo sie ist.`,
  variant: {
    nearest: "Am nächsten",
    left: "Nach links",
    right: "Nach rechts",
    turned: "Gedreht",
  },
  variantHint: (metres, turn, score) =>
    `${String(metres).replace(".", ",")} m entfernt${turn === 0 ? "" : `, ${Math.abs(turn)}° ${turn < 0 ? "gegen den Uhrzeigersinn" : "im Uhrzeigersinn"} gedreht`}, Eignung ${score} von 100`,
  notes: {
    "crosses-cell":
      "Es geht über die Grenze seiner Zelle, die das Spiel vielleicht nicht zusammen mit ihm lädt.",
    "uneven-ground":
      "Das Land dort liegt nicht auf der Höhe von vorher, ein Teil kann also etwas schweben oder versinken.",
    "ground-not-known": "Das Land dort ist nicht bekannt, also bleibt die Höhe, wie sie ist.",
    "near-way": "Es steht nah an einer Tür oder einem Weg, an dem es vorher nicht stand.",
    "paths-cut":
      "Danach sind manche Wege durchtrennt oder führen ins Leere. Die Wege-Seite bietet an, sie zu reparieren.",
  },
  fit: "Eignung",
  showNow: "Zeigen, wo es jetzt steht",
  showNowHint: "Schaltet die Ansicht zwischen dem jetzigen Platz und dem dieser Variante um.",
  accept: "Auseinanderschieben",
  acceptHint:
    "Legt eine Verschiebung je Objekt an, wie beim Verschieben von Hand; die Wege wandern ins Plugin der Wege mit.",
  accepted: (count) =>
    count === 1
      ? "1 Objekt auseinandergeschoben."
      : `${count} Objekte auseinandergeschoben. Jedes lässt sich zurücksetzen.`,
  putBack: "Alles zurücksetzen",
  close: "Schließen",
  pathsFollow: "Ihre Wege wandern mit, wenn der Patch geschrieben wird.",
  reach: (total, lost) =>
    lost === 0
      ? total === 1
        ? "Der Platz, der mitgeht, ist dort erreichbar."
        : `Alle ${total} Plätze, die mitgehen, sind dort erreichbar.`
      : `${lost} von ${total} Plätzen, die mitgehen, wären dort nicht erreichbar.`,
  reachLaid: (total, lost) =>
    lost === 0
      ? total === 1
        ? "Der Platz, der mitgegangen ist, ist auf den neuen Wegen erreichbar."
        : `Alle ${total} Plätze, die mitgegangen sind, sind auf den neuen Wegen erreichbar.`
      : `${lost} von ${total} Plätzen, die mitgegangen sind, sind auf den neuen Wegen nicht erreichbar.`,
  reachOffered: (total, lost) =>
    lost === 0
      ? total === 1
        ? "Der Platz, der mitgegangen ist, wäre auf den neu gelegten Wegen erreichbar."
        : `Alle ${total} Plätze, die mitgegangen sind, wären auf den neu gelegten Wegen erreichbar.`
      : `${lost} von ${total} Plätzen, die mitgegangen sind, wären auf den neu gelegten Wegen nicht erreichbar.`,
  relayFailed:
    "Die Wege um die Verschiebung konnten nicht geprüft werden und bleiben, wie sie waren.",
  pathsLaid: "Die Wege dieses Ortes wurden neu gelegt; das Ergebnis wurde als gut bewertet.",
};

export const apartTexts: Record<Lang, ApartTexts> = { en, de };

/** The texts of moving apart in the window's language. */
export function useApartTexts(): ApartTexts {
  return apartTexts[useSession().lang];
}
