// What Mal the Rubber Mallet says on the page of paths when a place can be
// tidied: one sentence in Mal's voice with no mod or file names (those are
// in the tooltip), the answers (Show me / Hide, Do it, Another way, Don't ask
// here again), and the switch of the settings. English and German.

import type { Lang } from "./i18n";

export interface PathsMalTexts {
  /** Names the bubble for a screen reader. */
  label: string;
  /** The sentence for what lies buried, and for paths pushed out. */
  buried: string;
  slits: string;
  displaced: string;
  relay: string;
  /** The same where nothing is cut with it: the paths under the ground stay until the new ones replace them. */
  relayAlone: string;
  /** The tooltip behind ⓘ: it may name the mods. */
  buriedTip: (places: number) => string;
  displacedTip: (mods: string[]) => string;
  slitsTip: (slits: number) => string;
  relayTip: (takenOut: number, laid: number, lost: number) => string;
  /** Starts the preview in the 3D view. */
  show: string;
  showHint: string;
  /** Takes the preview away again. */
  hide: string;
  hideHint: string;
  /** The answers: accept, another way (only where there is one), and stay quiet here. */
  accept: string;
  acceptHint: string;
  another: string;
  anotherHint: string;
  notHere: string;
  notHereHint: string;
  /** Where every rung was turned down. */
  noIdeas: string;
  /** Where reading the place failed. */
  failed: string;
  retry: string;
  leave: string;
  /** What stands where Mal has been answered. */
  accepted: string;
  silent: string;
  undo: string;
  /** The place was accepted, and reads differently now. */
  changedSince: string;
  /** Reading the place takes a moment. */
  looking: string;
  /** The settings. */
  setting: string;
  settingNote: string;
  on: string;
  off: string;
  forget: string;
  forgetHint: (rejected: number) => string;
  counter: (silent: number, rejected: number) => string;
  silentList: string;
}

const en: PathsMalTexts = {
  label: "Mal's suggestion",
  buried: "Some paths here lie buried under the ground where nobody can walk. I can cut them out.",
  slits: "The paths have narrow gaps over a road here. I can close them.",
  displaced: "Another mod's paths were pushed out here for no good reason. I can bring them back.",
  relay: "Where I cut those out, the ground above is left bare. I can lay new paths over it.",
  relayAlone:
    "The only paths here lie under the ground people walk on. I can lay new ones on top of it.",
  buriedTip: (places) =>
    `${places === 1 ? "1 path triangle lies" : `${places} path triangles lie`} well below the land with nothing carrying them. Mal cuts them out; nothing near a door or a place characters walk to is touched.`,
  displacedTip: (mods) =>
    `A later mod replaced the paths of ${mods.join(", ")} without needing to. Mal grafts those paths back, only where no object or hole the later mod respected is in the way.`,
  slitsTip: (slits) =>
    `${slits === 1 ? "1 gap" : `${slits} gaps`} of at most about two metres between paths over a road. Mal lays a triangle or two over each, only where the ground is walkable, dry and free of objects, and away from doors and places characters walk to.`,
  relayTip: (takenOut, laid, lost) =>
    `The paths in the box around the bare ground are made again from the world as it is: ${takenOut === 1 ? "1 triangle" : `${takenOut} triangles`} taken out, ${laid === 1 ? "1 laid" : `${laid} laid`} anew. ${lost === 0 ? "Every place characters reach today is still reached." : `${lost} places would be lost, so this is not offered.`}`,
  show: "Show me",
  showHint: "Draws what I would change in the view; nothing is written yet.",
  hide: "Hide",
  hideHint: "Takes my drawing out of the view again.",
  accept: "Do it",
  acceptHint:
    "Puts this tidy-up into your patch. Nothing changes in the game until you install the patch.",
  another: "Another way",
  anotherHint: "Mal suggests a different repair for this place.",
  notHere: "Don't ask here again",
  notHereHint: "The place stays in Mallet your world; Mal just stays quiet here.",
  noIdeas: "I am out of ideas for this place.",
  failed: "I could not look at this place.",
  retry: "Try again",
  leave: "Leave it",
  accepted: "Repaired",
  silent: "Mal stays away here",
  undo: "Undo",
  changedSince: "Something changed here.",
  looking: "Mal is having a look…",
  setting: "Mal suggests path repairs",
  on: "On",
  off: "Off",
  settingNote:
    "On the page of paths, Mal offers to tidy places where paths lie buried or where a mod pushed another mod's paths out. Off: no hints, no bubbles, no looking in the background. Mallet your world stays usable.",
  forget: "Forget what I turned down",
  forgetHint: (rejected) =>
    rejected === 0
      ? "Nothing turned down yet."
      : `Mal may offer the ${rejected} ways you turned down again.`,
  counter: (silent, rejected) =>
    `${silent === 1 ? "1 place" : `${silent} places`} Mal stays away from · ${rejected === 1 ? "1 way" : `${rejected} ways`} turned down`,
  silentList: "Places Mal stays away from",
};

const de: PathsMalTexts = {
  label: "Mals Vorschlag",
  buried:
    "Hier liegen Wege vergraben unter dem Boden, auf denen niemand gehen kann. Ich kann sie herausschneiden.",
  slits: "Die Wege haben hier schmale Lücken über einer Straße. Ich kann sie schließen.",
  displaced: "Die Wege einer anderen Mod wurden hier ohne Not verdrängt. Ich kann sie zurückholen.",
  relay: "Wo ich sie herausschneide, bleibt der Boden darüber ohne Wege. Ich kann dort neue legen.",
  relayAlone:
    "Die einzigen Wege liegen hier unter dem Boden, auf dem Figuren gehen. Ich kann neue darauf legen.",
  buriedTip: (places) =>
    `${places === 1 ? "1 Wegdreieck liegt" : `${places} Wegdreiecke liegen`} weit unter dem Land, und nichts trägt sie. Mal schneidet sie heraus; nichts in der Nähe einer Tür oder eines Ziels von Figuren wird angefasst.`,
  displacedTip: (mods) =>
    `Eine spätere Mod hat die Wege von ${mods.join(", ")} ersetzt, ohne es zu brauchen. Mal pfropft diese Wege wieder auf, nur wo kein Objekt und kein Loch im Weg ist, das die spätere Mod beachtet hat.`,
  slitsTip: (slits) =>
    `${slits === 1 ? "1 Lücke" : `${slits} Lücken`} von höchstens etwa zwei Metern zwischen Wegen über einer Straße. Mal legt über jede ein oder zwei Dreiecke, nur wo der Boden begehbar, trocken und frei von Objekten ist und weit von Türen und Zielen von Figuren liegt.`,
  relayTip: (takenOut, laid, lost) =>
    `Die Wege im Kasten um den freien Boden werden aus der Welt, wie sie ist, neu gemacht: ${takenOut === 1 ? "1 Dreieck" : `${takenOut} Dreiecke`} herausgenommen, ${laid === 1 ? "1 Dreieck" : `${laid} Dreiecke`} neu gelegt. ${lost === 0 ? "Jedes Ziel, das Figuren heute erreichen, wird weiter erreicht." : `${lost} Ziele gingen verloren, darum wird das nicht angeboten.`}`,
  show: "Zeig mal",
  showHint: "Zeichnet in der Ansicht, was ich ändern würde; noch wird nichts geschrieben.",
  hide: "Ausblenden",
  hideHint: "Nimmt meine Zeichnung wieder aus der Ansicht.",
  accept: "Mach das",
  acceptHint:
    "Nimmt diese Aufräumarbeit in deinen Patch auf. Im Spiel ändert sich erst etwas, wenn du den Patch installierst.",
  another: "Anders lösen",
  anotherHint: "Mal schlägt für diesen Ort eine andere Reparatur vor.",
  notHere: "Hier nicht mehr fragen",
  notHereHint: "Der Ort bleibt in Mallet your world; Mal ist hier nur still.",
  noIdeas: "Mir fällt für diesen Ort nichts mehr ein.",
  failed: "Ich konnte mir diesen Ort nicht ansehen.",
  retry: "Nochmal versuchen",
  leave: "Lassen",
  accepted: "Repariert",
  silent: "Mal bleibt hier weg",
  undo: "Rückgängig",
  changedSince: "Hier hat sich etwas geändert.",
  looking: "Mal schaut kurz hin …",
  setting: "Mal schlägt Weg-Reparaturen vor",
  on: "An",
  off: "Aus",
  settingNote:
    "Auf der Seite der Wege bietet Mal an, Orte aufzuräumen, an denen Wege unter dem Boden liegen oder eine Mod die Wege einer anderen verdrängt hat. Aus: keine Hinweise, keine Blasen, kein Hinsehen im Hintergrund. Mallet your world bleibt benutzbar.",
  forget: "Vergessen, was ich abgelehnt habe",
  forgetHint: (rejected) =>
    rejected === 0
      ? "Noch nichts abgelehnt."
      : `Mal darf die ${rejected} abgelehnten Wege wieder anbieten.`,
  counter: (silent, rejected) =>
    `${silent === 1 ? "1 Ort" : `${silent} Orte`}, bei denen Mal schweigt · ${rejected === 1 ? "1 Weg" : `${rejected} Wege`} abgelehnt`,
  silentList: "Orte, bei denen Mal schweigt",
};

export const pathsMalTexts: Record<Lang, PathsMalTexts> = { en, de };
