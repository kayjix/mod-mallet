// What Mal the Rubber Mallet says on the page of paths when a place can be
// tidied: one sentence in Mal's voice with no mod or file names (those are
// in the tooltip), three answers, and the switch of the settings. English
// and German.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";

export interface PathsMalTexts {
  /** Names the bubble for a screen reader. */
  label: string;
  /** The sentence for what lies buried, and for paths pushed out. */
  buried: string;
  displaced: string;
  /** The tooltip behind ⓘ: it may name the mods. */
  buriedTip: (places: number) => string;
  displacedTip: (mods: string[]) => string;
  /** Starts the preview in the 3D view. */
  show: string;
  showHint: string;
  /** The three answers. */
  perfect: string;
  perfectHint: string;
  again: string;
  againHint: string;
  notHere: string;
  notHereHint: string;
  /** Where every rung was turned down. */
  noIdeas: string;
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
  buried: "I could tidy up the paths here: some of them sit under the ground.",
  displaced: "Another mod's paths were pushed out here for no good reason. I can bring them back.",
  buriedTip: (places) =>
    `${places === 1 ? "1 path triangle lies" : `${places} path triangles lie`} well below the land with nothing carrying them. Mal cuts them out; nothing near a door or a place characters walk to is touched.`,
  displacedTip: (mods) =>
    `A later mod replaced the paths of ${mods.join(", ")} without needing to. Mal grafts those paths back, only where no object or hole the later mod respected is in the way.`,
  show: "Show me",
  showHint: "Draws what I would change in the view; nothing is written yet.",
  perfect: "Perfect",
  perfectHint: "Keep this in your patch. You can take it back any time.",
  again: "Nonsense, again",
  againHint: "Try the next way. I will not offer this one here again.",
  notHere: "Not here any more",
  notHereHint: "I stay quiet about this place for good. It stays in the list of Mallet your world.",
  noIdeas: "I am out of ideas for this place.",
  leave: "Leave it",
  accepted: "Repaired",
  silent: "Mal stays away here",
  undo: "Undo",
  changedSince: "Something changed here since.",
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
  buried: "Ich könnte die Wege hier aufräumen: Manche liegen unter dem Boden.",
  displaced: "Die Wege einer anderen Mod wurden hier ohne Not verdrängt. Ich kann sie zurückholen.",
  buriedTip: (places) =>
    `${places === 1 ? "1 Wegdreieck liegt" : `${places} Wegdreiecke liegen`} weit unter dem Land, und nichts trägt sie. Mal schneidet sie heraus; nichts in der Nähe einer Tür oder eines Ziels von Figuren wird angefasst.`,
  displacedTip: (mods) =>
    `Eine spätere Mod hat die Wege von ${mods.join(", ")} ersetzt, ohne es zu brauchen. Mal pfropft diese Wege wieder auf, nur wo kein Objekt und kein Loch im Weg ist, das die spätere Mod beachtet hat.`,
  show: "Zeig mal",
  showHint: "Zeichnet in der Ansicht, was ich ändern würde; noch wird nichts geschrieben.",
  perfect: "Perfekt",
  perfectHint: "Übernimmt das in deinen Patch. Du kannst es jederzeit zurücknehmen.",
  again: "Quatsch, nochmal",
  againHint: "Probiert den nächsten Weg. Diesen biete ich hier nicht wieder an.",
  notHere: "Hier nicht mehr",
  notHereHint:
    "Ich bleibe bei diesem Ort für immer still. Er bleibt in der Liste von Mallet your world.",
  noIdeas: "Mir fällt für diesen Ort nichts mehr ein.",
  leave: "Lassen",
  accepted: "Repariert",
  silent: "Mal bleibt hier weg",
  undo: "Rückgängig",
  changedSince: "Seitdem hat sich hier etwas geändert.",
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

export function usePathsMalTexts(): PathsMalTexts {
  return pathsMalTexts[useSession().lang];
}
