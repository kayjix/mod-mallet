// Texts of the stacked doors (ADR 0067): kept apart from `i18n.ts`, for
// someone who installs mods but has never opened a modding tool.

import type { Lang } from "./i18n";

export interface DoorTexts {
  /** How many doors stand at the spot. */
  intro: (count: number) => string;
  flicker: string;
  front: string;
  /** How far a door stands from the one suggested to keep. */
  away: (centimetres: number) => string;
  leadsTo: (place: string) => string;
  opensOnly: string;
  leadsBack: string;
  leadsElsewhere: string;
  walkable: string;
  notWalkable: string;
  otherSideWalkable: string;
  otherSideNotWalkable: string;
  suggested: string;
  suggestedHint: string;
  mergeInto: string;
  /** The game's own door kept, the mods' doors hidden: the bar's "Original game". */
  originalGameDoor: string;
  /** Why "Original game" cannot be picked where no door of the game stands. */
  noGameDoor: string;
  merged: string;
  keepAll: string;
  keptAll: string;
  /** The heading of what keeping one door means, the door named by its mod. */
  ifKept: (mod: string) => string;
  usersMove: (from: string, to: string) => string;
  /** The door in `place` leads to the door of the mod `to`. */
  otherSide: (place: string, to: string) => string;
  arrivalMoves: string;
  paths: (count: number, to: string) => string;
  lost: (place: string, from: string) => string;
  nothingElse: string;
  /** Where the teleports go: the plugin of moves. */
  viaMoves: string;
  /** Where the re-attached paths go: the plugin of paths. */
  viaPaths: string;
  /** No path leads through this door; keeping it re-attaches those of the others. */
  keptNotOnPaths: string;
  /** What the check of the ways says about the kept door (ADR 0088). */
  reachOk: (door: string) => string;
  reachNotThrough: (door: string) => string;
  reachNone: (door: string) => string;
  /** No door of the group was on the paths before either. */
  reachNoneAll: string;
  /** The summary of the check, short. */
  reachOkShort: string;
  reachBadShort: string;
  reachOtherShort: string;
  /** In the list of moves: a door led to another door. */
  ledTo: (door: string) => string;
  /** Looks at one door alone in the 3D view. */
  lookAlone: string;
  /** Makes one door blink in the 3D view. */
  locate: string;
  showAgain: string;
  /** Every door of the spot is hidden. */
  wayLost: string;
  /** A spot's choice that keeps one door, in the worklist. */
  statusKept: (door: string) => string;
  /** The collisions of the mods whose doors these are. */
  pairLink: (first: string, second: string) => string;
  /** The version the game uses is another plugin's. */
  changedBy: (plugin: string) => string;
  /** A door whose way leads to a door that is not there. */
  broken: string;
  /** The doors lead to places apart. */
  apart: string;
  keepOnly: string;
  keptOnly: string;
  /** Where the kept door leads, and that the door there leads back. */
  outcomeLeadsBack: (place: string) => string;
  /** Where the kept door leads; the door there leads elsewhere. */
  outcomeLeads: (place: string) => string;
  /** The kept door leads nowhere, as none of them did. */
  outcomeOpensOnly: string;
  /** A door named by its mod. */
  doorOf: (mod: string) => string;
  /** The other side of the way, in `place`, keeps the matching door `door` as well. */
  acrossSame: (place: string, door: string) => string;
  /** The other side, in `place`, keeps another door, `there`; the way still works. */
  acrossOther: (place: string, there: string) => string;
  /** The other side, in `place`, keeps `door`; nothing is decided here yet: a suggestion. */
  acrossOpen: (place: string, door: string) => string;
  /** This side is decided, the other, in `place`, is open: a suggestion to keep `door` there. */
  acrossSuggest: (place: string, door: string) => string;
  /** Takes the suggestion on the other side. */
  acrossMatchThere: string;
  /** Takes the suggestion here. */
  acrossMatchHere: string;
  /** The kept door leads to a door the user's decisions hide otherwise. */
  leadsToHidden: (door: string) => string;
  /** The user merged these doors by hand. */
  byHand: string;
  /** Takes back a merge made by hand. */
  undoByHand: string;
}

export const doorTexts: Record<Lang, DoorTexts> = {
  en: {
    intro: (count) => `${count} doors stand on almost the same spot; you open the one in front.`,
    flicker: "Two of them overlap exactly and flicker.",
    front: "in front",
    away: (centimetres) => `${centimetres} cm from the first`,
    leadsTo: (place) => `Leads to ${place}`,
    opensOnly: "Only opens; leads nowhere else",
    leadsBack: "The door there leads back here",
    leadsElsewhere: "The door there leads back through another door",
    walkable: "Characters walk through it",
    notWalkable: "No path of the characters goes through it",
    otherSideWalkable: "and through the door on the other side",
    otherSideNotWalkable: "but not through the door on the other side",
    suggested: "Suggested",
    suggestedHint:
      "Its other side leads back, characters walk through it, and the most other things lead to it.",
    mergeInto: "Merge into this one",
    originalGameDoor: "Keep the game's own door; the patch hides the mods' doors here.",
    noGameDoor: "The game has no door here to go back to.",
    merged: "Kept; the others are hidden",
    keepAll: "Keep all of them",
    keptAll: "All of them stay",
    ifKept: (mod) => `Door of ${mod} kept:`,
    usersMove: (from, to) => `Characters who used ${from} now use ${to}.`,
    otherSide: (place, to) => `The door in ${place} leads to the door of ${to} instead.`,
    arrivalMoves: "You come out in front of it.",
    paths: (count, to) =>
      count === 1
        ? `1 path of the characters is re-attached to ${to}.`
        : `${count} paths of the characters are re-attached to ${to}.`,
    lost: (place, from) => `${place} can then no longer be entered here: only ${from} led there.`,
    nothingElse: "Hiding is all it takes: nothing else used the other doors.",
    viaMoves:
      "The patch hides the other doors. Leading the doors on the other side to the kept one goes into the plugin Mod Mallet - Moves: write and install it on the patch page.",
    viaPaths:
      "Re-attaching the paths goes into the plugin Mod Mallet - Paths of the patch, which is written and installed with it on the patch page. Until then characters walk to where the hidden door stood, right beside the kept one.",
    keptNotOnPaths:
      "Keeping it re-attaches the paths of the other doors to it, so that characters walk through it.",
    reachOk: (door) =>
      `Checked on the paths as the patch leaves them: characters reach ${door} and walk through it.`,
    reachNotThrough: (door) =>
      `Checked on the paths as the patch leaves them: characters reach ${door}, but no path leads on from the door on the other side.`,
    reachNone: (door) =>
      `Checked on the paths as the patch leaves them: no path of the characters leads to ${door}. They will not use it; keeping another door may be better.`,
    reachNoneAll:
      "No path of the characters leads through any of these doors, before or after: they go their own way here. Open Cities, for example, gives them a hidden door of its own nearby. Nothing needs re-attaching.",
    reachOkShort: "Characters use it",
    reachBadShort: "Characters cannot use it",
    reachOtherShort: "Characters go another way",
    ledTo: (door) => `leads to the door ${door}`,
    lookAlone: "Look at this door alone in the view; the others show as ghosts",
    locate: "Show where this door is: it blinks in the view for a moment",
    showAgain: "Show again",
    wayLost:
      "Every door here is hidden, so the way in is lost. The check of the ways below shows where characters can no longer go; the repair of the paths is on the patch page.",
    statusKept: (door) => `${door} kept`,
    pairLink: (first, second) => `Everything ${first} and ${second} collide at`,
    changedBy: (plugin) => `as ${plugin} has it`,
    broken: "Leads to a door that is not there, so it only opens",
    apart:
      "These doors lead to different places; the game can't take you to both. Keep both, or keep one with its own way and give up the other's.",
    keepOnly: "Keep only this one",
    keptOnly: "Kept with its own way; the others are hidden",
    outcomeLeadsBack: (place) => `It leads to ${place} and back.`,
    outcomeLeads: (place) => `It leads to ${place}.`,
    outcomeOpensOnly: "It only opens, like all of them.",
    doorOf: (mod) => `the door of ${mod}`,
    acrossSame: (place, door) =>
      `The other side of this way, in ${place}, keeps ${door} as well, so you go through and back by the same doors.`,
    acrossOther: (place, there) =>
      `The other side, in ${place}, keeps ${there}. That works: the two kept doors are led to each other.`,
    acrossOpen: (place, door) =>
      `On the other side, in ${place}, you kept ${door}. Keep its partner here too? Only if you like: each side can keep another mod's door.`,
    acrossSuggest: (place, door) =>
      `Also keep ${door} on the other side, in ${place}? Only if you like: each side can keep another mod's door.`,
    acrossMatchThere: "Keep it there too",
    acrossMatchHere: "Keep it here too",
    leadsToHidden: (door) =>
      `It leads to ${door}, which your decisions hide. Through a hidden door there is no way back: show it again, or keep a door there.`,
    byHand: "You put these doors together by hand.",
    undoByHand: "Take apart again",
  },
  de: {
    intro: (count) => `${count} Türen stehen fast an derselben Stelle; du öffnest die vordere.`,
    flicker: "Zwei davon decken sich genau und flackern.",
    front: "vorne",
    away: (centimetres) => `${centimetres} cm von der ersten`,
    leadsTo: (place) => `Führt nach ${place}`,
    opensOnly: "Geht nur auf; führt nirgendwohin",
    leadsBack: "Die Tür dort führt hierher zurück",
    leadsElsewhere: "Die Tür dort führt durch eine andere Tür zurück",
    walkable: "Figuren gehen durch sie hindurch",
    notWalkable: "Kein Weg der Figuren führt durch sie",
    otherSideWalkable: "und durch die Tür auf der anderen Seite",
    otherSideNotWalkable: "aber nicht durch die Tür auf der anderen Seite",
    suggested: "Vorschlag",
    suggestedHint:
      "Ihre andere Seite führt zurück, Figuren gehen durch sie, und am meisten anderes führt zu ihr.",
    mergeInto: "In diese zusammenführen",
    originalGameDoor: "Die Tür des Spiels bleibt; der Patch blendet die Türen der Mods hier aus.",
    noGameDoor: "Das Spiel hat hier keine Tür, zu der man zurückkehren könnte.",
    merged: "Behalten; die anderen sind ausgeblendet",
    keepAll: "Alle behalten",
    keptAll: "Alle bleiben",
    ifKept: (mod) => `Tür von ${mod} behalten:`,
    usersMove: (from, to) => `Figuren, die ${from} benutzt haben, benutzen jetzt ${to}.`,
    otherSide: (place, to) => `Die Tür in ${place} führt stattdessen zur Tür von ${to}.`,
    arrivalMoves: "Du kommst vor ihr heraus.",
    paths: (count, to) =>
      count === 1
        ? `1 Weg der Figuren wird an ${to} neu angeschlossen.`
        : `${count} Wege der Figuren werden an ${to} neu angeschlossen.`,
    lost: (place, from) =>
      `${place} ist dann hier nicht mehr zu betreten: Nur ${from} führte dorthin.`,
    nothingElse: "Ausblenden genügt: Nichts anderes hat die anderen Türen benutzt.",
    viaMoves:
      "Der Patch blendet die anderen Türen aus. Die Türen auf der anderen Seite zur behaltenen zu führen, kommt in das Plugin Mod Mallet - Moves: Schreibe und installiere es auf der Patch-Seite.",
    viaPaths:
      "Das neue Anschließen der Wege kommt in das Plugin Mod Mallet - Paths des Patches, das mit ihm auf der Patch-Seite geschrieben und installiert wird. Bis dahin gehen die Figuren dorthin, wo die ausgeblendete Tür stand, direkt neben der behaltenen.",
    keptNotOnPaths:
      "Wenn du sie behältst, werden die Wege der anderen Türen an sie angeschlossen, sodass Figuren durch sie gehen.",
    reachOk: (door) =>
      `Geprüft an den Wegen, wie der Patch sie hinterlässt: Figuren erreichen ${door} und gehen durch sie hindurch.`,
    reachNotThrough: (door) =>
      `Geprüft an den Wegen, wie der Patch sie hinterlässt: Figuren erreichen ${door}, aber von der Tür auf der anderen Seite führt kein Weg weiter.`,
    reachNone: (door) =>
      `Geprüft an den Wegen, wie der Patch sie hinterlässt: Kein Weg der Figuren führt zu ${door}. Sie werden sie nicht benutzen; eine andere Tür zu behalten ist vielleicht besser.`,
    reachNoneAll:
      "Kein Weg der Figuren führt durch eine dieser Türen, weder vorher noch nachher: Sie gehen hier ihren eigenen Weg. Open Cities zum Beispiel gibt ihnen in der Nähe eine eigene, unsichtbare Tür. Nichts muss neu angeschlossen werden.",
    reachOkShort: "Figuren benutzen sie",
    reachBadShort: "Figuren können sie nicht benutzen",
    reachOtherShort: "Figuren gehen einen anderen Weg",
    ledTo: (door) => `führt zur Tür ${door}`,
    lookAlone: "Nur diese Tür in der Ansicht zeigen; die anderen erscheinen als Geister",
    locate: "Zeigen, wo diese Tür ist: Sie blinkt kurz in der Ansicht",
    showAgain: "Wieder zeigen",
    wayLost:
      "Alle Türen hier sind ausgeblendet, der Weg hinein ist also verloren. Die Prüfung der Wege unten zeigt, wohin Figuren nicht mehr kommen; die Reparatur der Wege steht auf der Patch-Seite.",
    statusKept: (door) => `${door} behalten`,
    pairLink: (first, second) => `Alles, wo ${first} und ${second} kollidieren`,
    changedBy: (plugin) => `wie ${plugin} sie hat`,
    broken: "Führt zu einer Tür, die es nicht gibt, und geht deshalb nur auf",
    apart:
      "Diese Türen führen an verschiedene Orte; das Spiel kann dich nicht an beide bringen. Behalte beide, oder behalte eine mit ihrem eigenen Weg und gib den der anderen auf.",
    keepOnly: "Nur diese behalten",
    keptOnly: "Mit ihrem eigenen Weg behalten; die anderen sind ausgeblendet",
    outcomeLeadsBack: (place) => `Sie führt nach ${place} und zurück.`,
    outcomeLeads: (place) => `Sie führt nach ${place}.`,
    outcomeOpensOnly: "Sie geht nur auf, wie alle hier.",
    doorOf: (mod) => `die Tür von ${mod}`,
    acrossSame: (place, door) =>
      `Die andere Seite dieses Wegs, in ${place}, behält auch ${door}; du gehst also durch dieselben Türen hin und zurück.`,
    acrossOther: (place, there) =>
      `Die andere Seite, in ${place}, behält ${there}. Das geht: Die beiden behaltenen Türen werden zueinander geführt.`,
    acrossOpen: (place, door) =>
      `Auf der anderen Seite, in ${place}, hast du ${door} behalten. Hier auch ihr Gegenstück behalten? Nur wenn du magst: Jede Seite kann die Tür einer anderen Mod behalten.`,
    acrossSuggest: (place, door) =>
      `Auf der anderen Seite, in ${place}, auch ${door} behalten? Nur wenn du magst: Jede Seite kann die Tür einer anderen Mod behalten.`,
    acrossMatchThere: "Dort auch behalten",
    acrossMatchHere: "Hier auch behalten",
    leadsToHidden: (door) =>
      `Sie führt zu ${door}, die deine Entscheidungen ausblenden. Durch eine ausgeblendete Tür gibt es keinen Rückweg: Zeig sie wieder, oder behalte dort eine Tür.`,
    byHand: "Du hast diese Türen von Hand zusammengelegt.",
    undoByHand: "Wieder trennen",
  },
};
