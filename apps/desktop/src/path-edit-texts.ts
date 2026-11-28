// Texts of the edits of the paths by hand (ADR 0098): the tools' names,
// what an edit does, and why one is refused. Kept apart from `i18n.ts`, as
// every page of that plan does; the 3D view's tools take them from here.

import type { Lang } from "./i18n";
import type { PathEditRefusal } from "./path-edits";

/** The four tools. */
type Tools = Record<"connect" | "block" | "fill" | "attach-door", string>;

export interface PathEditTexts {
  /** Each tool's name, as on its button. */
  tools: Tools;
  /** What each tool does, in a sentence, for its tooltip. */
  hints: Tools;
  /** What an edit does: triangles laid and taken out, doors attached. */
  laid: (count: number) => string;
  removed: (count: number) => string;
  doorAttached: (name: string) => string;
  /** A door before and after an edit. */
  doorNowUsed: (name: string) => string;
  doorNoLongerUsed: (name: string) => string;
  /** Why an edit is refused. */
  refused: (refusal: PathEditRefusal) => string;
  /** Undo, as on the button. */
  undo: string;
}

const en: PathEditTexts = {
  tools: {
    connect: "Connect",
    block: "Block",
    fill: "Fill",
    "attach-door": "Attach door",
  },
  hints: {
    connect: "Join the edge of a path to another edge, or to a door, with a short strip.",
    block:
      "Take the picked triangles out of the paths, for example where a path runs through a wall.",
    fill: "Draw around an area: it is covered with paths on the ground and joined to the paths around it.",
    "attach-door": "Let characters walk through a door from the nearest path.",
  },
  laid: (count) => (count === 1 ? "Lays 1 new triangle." : `Lays ${count} new triangles.`),
  removed: (count) =>
    count === 1
      ? "Takes 1 triangle out of the paths."
      : `Takes ${count} triangles out of the paths.`,
  doorAttached: (name) => `Characters step through the door ${name} here.`,
  doorNowUsed: (name) => `Characters reach the door ${name} and walk through it.`,
  doorNoLongerUsed: (name) => `Characters can no longer use the door ${name}.`,
  refused: (refusal) => {
    switch (refusal.type) {
      case "unsupported-game":
        return "Mod Mallet writes plugins only for Skyrim Special Edition and Enderal.";
      case "not-read":
        return "The paths of this place could not be read.";
      case "not-found":
        return "This part of the paths is no longer there. A mod changed it since, or it belongs to Mod Mallet’s own paths.";
      case "taken-out":
        return "This triangle is already taken out of the paths.";
      case "edge-not-open":
        return "This edge already leads on. Pick an edge at the end of a path.";
      case "edges-do-not-face":
        return "These two edges do not face each other: a strip between them would twist.";
      case "too-large":
        return `That is more than a small repair (${refusal.size}, at most ${refusal.most}). Larger paths are work for the Creation Kit.`;
      case "too-steep":
        return "Too steep: characters cannot walk up there.";
      case "overlaps":
        return refusal.count === 1
          ? "1 new triangle would lie on a path that is already there."
          : `${refusal.count} new triangles would lie on paths that are already there.`;
      case "bad-outline":
        return "The outline crosses itself or encloses nothing.";
      case "joins-nothing":
        return "The area touches no path, so nobody could get there. Draw it up to the edge of a path.";
      case "no-mesh-there":
        return "There are no paths in this cell to add to. New paths for a whole cell are work for the Creation Kit.";
      case "door-not-found":
        return "This door was not found here.";
      case "door-attached":
        return "Characters already walk through this door.";
      case "no-triangle-near":
        return "No path is near enough to the door. Connect a path to it instead.";
      case "too-many-triangles":
        return "The paths of this cell cannot hold any more triangles.";
      case "inconsistent":
        return "Mod Mallet could not make this edit hold together. Please report it.";
      case "other-repair":
        return "Another repair of this patch already changes these paths; that repair is kept.";
      case "not-copied":
        return "These paths cannot be copied into a plugin.";
    }
  },
  undo: "Undo",
};

const de: PathEditTexts = {
  tools: {
    connect: "Verbinden",
    block: "Sperren",
    fill: "Füllen",
    "attach-door": "Tür anschließen",
  },
  hints: {
    connect:
      "Verbindet den Rand eines Wegs mit einem anderen Rand oder mit einer Tür, durch einen kurzen Streifen.",
    block: "Nimmt die gewählten Dreiecke aus den Wegen, etwa wo ein Weg durch eine Wand führt.",
    fill: "Umrande eine Fläche: Sie wird mit Wegen auf dem Boden belegt und an die Wege ringsum angeschlossen.",
    "attach-door": "Lässt Figuren vom nächsten Weg aus durch eine Tür gehen.",
  },
  laid: (count) => (count === 1 ? "Legt 1 neues Dreieck." : `Legt ${count} neue Dreiecke.`),
  removed: (count) =>
    count === 1 ? "Nimmt 1 Dreieck aus den Wegen." : `Nimmt ${count} Dreiecke aus den Wegen.`,
  doorAttached: (name) => `Figuren gehen hier durch die Tür ${name}.`,
  doorNowUsed: (name) => `Figuren erreichen die Tür ${name} und gehen hindurch.`,
  doorNoLongerUsed: (name) => `Figuren können die Tür ${name} nicht mehr benutzen.`,
  refused: (refusal) => {
    switch (refusal.type) {
      case "unsupported-game":
        return "Mod Mallet schreibt Plugins nur für Skyrim Special Edition und Enderal.";
      case "not-read":
        return "Die Wege dieses Orts konnten nicht gelesen werden.";
      case "not-found":
        return "Dieser Teil der Wege ist nicht mehr da. Eine Mod hat ihn seitdem geändert, oder er gehört zu Mod Mallets eigenen Wegen.";
      case "taken-out":
        return "Dieses Dreieck ist schon aus den Wegen genommen.";
      case "edge-not-open":
        return "Dieser Rand führt schon weiter. Wähle einen Rand am Ende eines Wegs.";
      case "edges-do-not-face":
        return "Diese beiden Ränder liegen sich nicht gegenüber: Ein Streifen dazwischen würde sich verdrehen.";
      case "too-large":
        return `Das ist mehr als eine kleine Reparatur (${refusal.size}, höchstens ${refusal.most}). Größere Wege sind Arbeit für das Creation Kit.`;
      case "too-steep":
        return "Zu steil: Figuren können dort nicht hinauf.";
      case "overlaps":
        return refusal.count === 1
          ? "1 neues Dreieck läge auf einem Weg, der schon da ist."
          : `${refusal.count} neue Dreiecke lägen auf Wegen, die schon da sind.`;
      case "bad-outline":
        return "Der Umriss kreuzt sich selbst oder umschließt nichts.";
      case "joins-nothing":
        return "Die Fläche berührt keinen Weg, also käme niemand hin. Zeichne sie bis an den Rand eines Wegs.";
      case "no-mesh-there":
        return "In dieser Zelle gibt es keine Wege, an die angebaut werden kann. Neue Wege für eine ganze Zelle sind Arbeit für das Creation Kit.";
      case "door-not-found":
        return "Diese Tür wurde hier nicht gefunden.";
      case "door-attached":
        return "Figuren gehen schon durch diese Tür.";
      case "no-triangle-near":
        return "Kein Weg ist nah genug an der Tür. Verbinde stattdessen einen Weg mit ihr.";
      case "too-many-triangles":
        return "Die Wege dieser Zelle fassen keine weiteren Dreiecke.";
      case "inconsistent":
        return "Mod Mallet konnte diese Änderung nicht stimmig machen. Bitte melde das.";
      case "other-repair":
        return "Eine andere Reparatur dieses Patches ändert diese Wege schon; sie bleibt.";
      case "not-copied":
        return "Diese Wege lassen sich nicht in ein Plugin kopieren.";
    }
  },
  undo: "Rückgängig",
};

export const pathEditTexts: Record<Lang, PathEditTexts> = { en, de };
