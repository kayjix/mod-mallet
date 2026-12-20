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
  /** A door before and after an edit. */
  doorNowUsed: (name: string) => string;
  doorNoLongerUsed: (name: string) => string;
  /** Why an edit is refused. */
  refused: (refusal: PathEditRefusal) => string;
  /** A door the edit does not get characters through. */
  doorStill: (name: string) => string;
  /** A door without a name. */
  aDoor: string;
  /** The panel of the tools in a 3D view. */
  panel: string;
  panelHint: string;
  checking: string;
  failed: string;
  keep: string;
  discard: string;
  /** Places characters walk to that the edit loses or brings back, as badges and lines. */
  lost: (count: number) => string;
  gained: (count: number) => string;
  lostLine: (name: string, outcome: "gone" | "cut-off" | "longer") => string;
  gainedLine: (name: string, outcome: "gone" | "cut-off" | "longer") => string;
  /** Earlier edits of the patch here that no longer work. */
  earlierRefused: (count: number) => string;
  /** The doors offered: the heading, what they are, and how many more there are. */
  doors: string;
  doorsIntro: string;
  doorsNearest: (shown: number, total: number) => string;
  /** A door without a name a player reads, as the first line of its row. */
  door: string;
  /** How far a door is, and from what. */
  away: (metres: number) => string;
  awayFromPick: string;
  awayFromView: string;
  /** The door chosen: where it is shown, what it means, and the next step. */
  doorShown: string;
  doorWhat: string;
  attachThis: string;
  attachThisHint: string;
  leaveIt: string;
  leaveItHint: string;
  /** Doors left as they are in this window, and showing them again. */
  doorsLeft: (count: number) => string;
  showAgain: string;
  /** The edits kept in the place shown. */
  kept: string;
  /** Why a tool cannot work on what is picked. */
  notReady: Record<
    "pickEdges" | "pickEdgeOrDoor" | "pickTriangles" | "pickAround" | "chooseDoor",
    string
  >;
  /** The line over the view while an edit is checked. */
  asking: string;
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
    connect: "Pick two open edges, or one and a door below: a short strip of path joins them.",
    block:
      "Take the picked triangles out of the paths, for example where a path runs through a wall.",
    fill: "Pick the edges of the paths around a gap: the area between them is covered with paths and joined to them.",
    "attach-door":
      "Choose a door below: characters walk through it from the nearest path, or from the triangle picked.",
  },
  laid: (count) => (count === 1 ? "Lays 1 new triangle." : `Lays ${count} new triangles.`),
  removed: (count) =>
    count === 1
      ? "Takes 1 triangle out of the paths."
      : `Takes ${count} triangles out of the paths.`,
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
      case "nothing-selected":
        return "No triangle is picked. Pick the triangles to take out.";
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
      case "cuts-across-edge":
        return "The outline cuts across the edge of a path, so the new paths could not join it. Draw the outline along the edges of the paths, or around them.";
      case "joins-nothing":
        return "The area touches no path, so nobody could get there. Draw it up to the edge of a path.";
      case "no-mesh-there":
        return "There are no paths in this cell to add to. New paths for a whole cell are work for the Creation Kit.";
      case "door-not-found":
        return "This door was not found here.";
      case "door-elsewhere":
        return "This door stands in another place than these paths, for example inside a house. Choose a door of this place.";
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
  doorStill: (name) => `Characters still do not use the door ${name}.`,
  aDoor: "a door without a name",
  panel: "Paths by hand",
  panelHint:
    "Pick pieces of path in the view, then a tool. Mod Mallet checks the edit and shows it here before you keep it; kept edits go into this patch's plugin of paths.",
  checking: "Mod Mallet checks the edit…",
  failed: "The paths here could not be read.",
  keep: "Keep",
  discard: "Discard",
  lost: (count) =>
    count === 1
      ? "1 place characters would no longer reach, or only by a long way"
      : `${count} places characters would no longer reach, or only by a long way`,
  gained: (count) =>
    count === 1
      ? "1 place characters reach again, or by a much shorter way"
      : `${count} places characters reach again, or by a much shorter way`,
  lostLine: (name, outcome) =>
    outcome === "longer"
      ? `${name}: a much longer way`
      : outcome === "gone"
        ? `${name}: nothing left to stand on`
        : `${name}: no longer reached`,
  gainedLine: (name, outcome) =>
    outcome === "longer"
      ? `${name}: a much shorter way`
      : outcome === "gone"
        ? `${name}: something to stand on again`
        : `${name}: reached again`,
  earlierRefused: (count) =>
    count === 1
      ? "1 earlier edit here no longer works on the paths as they are."
      : `${count} earlier edits here no longer work on the paths as they are.`,
  doors: "Doors without a path",
  doorsIntro:
    "No path leads to these doors, so characters cannot walk through them. Click one to see it in the view.",
  doorsNearest: (shown, total) => `The ${shown} nearest of ${total}.`,
  door: "Door",
  away: (metres) => `${metres} m away`,
  awayFromPick: "Measured from what you picked.",
  awayFromView: "Measured from the middle of the view.",
  doorShown: "Ringed in blue in the view.",
  doorWhat:
    "Attach it to the nearest path and characters walk through it. Many doors are meant to stay shut, locked or only for show: leave those as they are.",
  attachThis: "Attach this door",
  attachThisHint:
    "Lays a short piece of path from the nearest path, or from the triangle you picked, to the door. Mod Mallet checks it and shows it here before you keep it.",
  leaveIt: "Leave it",
  leaveItHint:
    "Nothing changes in the game; the door is no longer listed here while the window is open.",
  doorsLeft: (count) =>
    count === 1 ? "1 door left as it is." : `${count} doors left as they are.`,
  showAgain: "Show again",
  kept: "Edits kept here",
  notReady: {
    pickEdges: "Pick two open edges of the paths, or one and choose a door.",
    pickEdgeOrDoor: "Pick one open edge to lead to the door, or two edges.",
    pickTriangles: "Pick the triangles to take out.",
    pickAround: "Pick the open edges around the gap, at least two.",
    chooseDoor: "Choose a door in the panel first.",
  },
  asking: "Checking…",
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
      "Wähle zwei offene Ränder oder einen und eine Tür unten: Ein kurzer Wegstreifen verbindet sie.",
    block: "Nimmt die gewählten Dreiecke aus den Wegen, etwa wo ein Weg durch eine Wand führt.",
    fill: "Wähle die Ränder der Wege rings um eine Lücke: Die Fläche dazwischen wird mit Wegen belegt und angeschlossen.",
    "attach-door":
      "Wähle unten eine Tür: Figuren gehen vom nächsten Weg oder vom gewählten Dreieck aus hindurch.",
  },
  laid: (count) => (count === 1 ? "Legt 1 neues Dreieck." : `Legt ${count} neue Dreiecke.`),
  removed: (count) =>
    count === 1 ? "Nimmt 1 Dreieck aus den Wegen." : `Nimmt ${count} Dreiecke aus den Wegen.`,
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
      case "nothing-selected":
        return "Kein Dreieck ist gewählt. Wähle die Dreiecke, die herausgenommen werden sollen.";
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
      case "cuts-across-edge":
        return "Der Umriss schneidet den Rand eines Wegs, die neuen Wege könnten dort nicht anschließen. Zeichne den Umriss an den Rändern der Wege entlang oder um sie herum.";
      case "joins-nothing":
        return "Die Fläche berührt keinen Weg, also käme niemand hin. Zeichne sie bis an den Rand eines Wegs.";
      case "no-mesh-there":
        return "In dieser Zelle gibt es keine Wege, an die angebaut werden kann. Neue Wege für eine ganze Zelle sind Arbeit für das Creation Kit.";
      case "door-not-found":
        return "Diese Tür wurde hier nicht gefunden.";
      case "door-elsewhere":
        return "Diese Tür steht an einem anderen Ort als diese Wege, etwa in einem Haus. Wähle eine Tür dieses Orts.";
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
  doorStill: (name) => `Figuren benutzen die Tür ${name} weiterhin nicht.`,
  aDoor: "eine Tür ohne Namen",
  panel: "Wege von Hand",
  panelHint:
    "Wähle Wegstücke in der Ansicht, dann ein Werkzeug. Mod Mallet prüft die Änderung und zeigt sie hier, bevor du sie behältst; behaltene Änderungen kommen in das Wege-Plugin dieses Patches.",
  checking: "Mod Mallet prüft die Änderung…",
  failed: "Die Wege hier konnten nicht gelesen werden.",
  keep: "Behalten",
  discard: "Verwerfen",
  lost: (count) =>
    count === 1
      ? "1 Ort, den Figuren nicht mehr oder nur auf großem Umweg erreichen"
      : `${count} Orte, die Figuren nicht mehr oder nur auf großem Umweg erreichen`,
  gained: (count) =>
    count === 1
      ? "1 Ort, den Figuren wieder oder auf viel kürzerem Weg erreichen"
      : `${count} Orte, die Figuren wieder oder auf viel kürzerem Weg erreichen`,
  lostLine: (name, outcome) =>
    outcome === "longer"
      ? `${name}: ein viel längerer Weg`
      : outcome === "gone"
        ? `${name}: nichts mehr zum Daraufstehen`
        : `${name}: nicht mehr erreicht`,
  gainedLine: (name, outcome) =>
    outcome === "longer"
      ? `${name}: ein viel kürzerer Weg`
      : outcome === "gone"
        ? `${name}: wieder etwas zum Daraufstehen`
        : `${name}: wieder erreicht`,
  earlierRefused: (count) =>
    count === 1
      ? "1 frühere Änderung hier passt nicht mehr zu den Wegen, wie sie jetzt sind."
      : `${count} frühere Änderungen hier passen nicht mehr zu den Wegen, wie sie jetzt sind.`,
  doors: "Türen ohne Weg",
  doorsIntro:
    "Zu diesen Türen führt kein Weg, also können Figuren nicht hindurchgehen. Klicke eine an, um sie in der Ansicht zu sehen.",
  doorsNearest: (shown, total) => `Die ${shown} nächsten von ${total}.`,
  door: "Tür",
  away: (metres) => `${metres} m entfernt`,
  awayFromPick: "Gemessen von dem, was du gewählt hast.",
  awayFromView: "Gemessen von der Mitte der Ansicht.",
  doorShown: "In der Ansicht blau eingekreist.",
  doorWhat:
    "Schließe sie an den nächsten Weg an, dann gehen Figuren hindurch. Viele Türen sollen zu bleiben, verschlossen oder nur zur Zierde: Lass sie, wie sie sind.",
  attachThis: "Diese Tür anschließen",
  attachThisHint:
    "Legt ein kurzes Wegstück vom nächsten Weg oder vom gewählten Dreieck zur Tür. Mod Mallet prüft es und zeigt es hier, bevor du es behältst.",
  leaveIt: "So lassen",
  leaveItHint:
    "Im Spiel ändert sich nichts; die Tür steht hier nicht mehr in der Liste, solange das Fenster offen ist.",
  doorsLeft: (count) => (count === 1 ? "1 Tür so gelassen." : `${count} Türen so gelassen.`),
  showAgain: "Wieder zeigen",
  kept: "Hier behaltene Änderungen",
  notReady: {
    pickEdges: "Wähle zwei offene Ränder der Wege, oder einen und eine Tür.",
    pickEdgeOrDoor: "Wähle einen offenen Rand, der zur Tür führen soll, oder zwei Ränder.",
    pickTriangles: "Wähle die Dreiecke, die herausgenommen werden sollen.",
    pickAround: "Wähle die offenen Ränder rings um die Lücke, mindestens zwei.",
    chooseDoor: "Wähle zuerst eine Tür im Bereich unten.",
  },
  asking: "Wird geprüft…",
};

export const pathEditTexts: Record<Lang, PathEditTexts> = { en, de };
