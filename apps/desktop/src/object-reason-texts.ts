// The texts of an object's reason (ADR 0102): one short line that says why
// the patch hides, moves or keeps an object, and the few actions beside it.
// Kept apart from `i18n.ts`, like the other pages' texts.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";

export interface ObjectReasonTexts {
  /** Hidden by the decision of its spot, named by its objects. */
  spot: (spot: string) => string;
  /** Hidden by the decision of its two mods as a whole. */
  pair: (first: string, second: string) => string;
  door: string;
  passage: (title: string) => string;
  /** Hidden with one mod's objects around a spot. */
  around: (spot: string) => string;
  /** Hidden on its own before notes were kept, close to a spot decided against its mod. */
  near: (spot: string) => string;
  together: (name: string) => string;
  /** Left hidden when a decision was taken back for another object only. */
  decision: (spot: string) => string;
  /** Hidden on its own, picked by hand. */
  hand: string;
  /** Hidden on its own, how not known. */
  own: string;
  orphan: string;
  /** What the line says more in its tooltip, for an object without a conflict. */
  orphanHint: string;
  moved: string;
  /** Kept, at a spot decided otherwise or by hand. */
  keptAt: (spot: string) => string;
  /** Left standing by its passage's decision, as the game relies on it. */
  held: (title: string) => string;
  shownAgain: string;
  untouched: string;
  /** The patch a decision is in, where it is not the one edited. */
  inPatch: (patch: string) => string;
  /** That its spot is pinned to solve later. */
  pinned: string;
  goToConflict: string;
  /** Showing it again where a pair's or a passage's decision hid it: for it only. */
  showOnly: string;
  showOnlyHint: string;
  /** The group of a place's objects the patch hides without a conflict. */
  withoutConflict: string;
  withoutConflictHint: string;
  /** What a click on their sign does. */
  flashHint: string;
  showAgain: string;
  /** The warnings of the card in a few words; the longer text is behind their ⓘ. */
  carefulShort: string;
  lockedShort: string;
  gameShort: string;
  /** The origin of a game object a mod changed, as a chip next to its plugin. */
  gameChangedShort: string;
  waitingShort: string;
  /** An object by its number, where its name is not known. */
  unnamed: (plugin: string, id: string) => string;
}

const en: ObjectReasonTexts = {
  spot: (spot) => `Hidden by your decision at ${spot}`,
  pair: (first, second) => `Hidden with the pair ${first} · ${second}, decided as a whole`,
  door: "Hidden: its stacked doors were merged into one",
  passage: (title) => `Hidden with the passage “${title}”`,
  around: (spot) => `Hidden with what stood around ${spot}`,
  near: (spot) => `Hidden on its own, close to ${spot}`,
  together: (name) => `Hidden together with ${name}`,
  decision: (spot) => `Still hidden from the decision at ${spot}`,
  hand: "Hidden on its own, by hand",
  own: "Hidden on its own",
  orphan: "Hidden, no conflict left",
  orphanHint:
    "No collision involves it any more, for example because the other mod was removed. The patch still hides it.",
  moved: "Moved a little by the patch",
  keptAt: (spot) => `Kept at ${spot}`,
  held: (title) => `Stays with the passage “${title}”: the game relies on it`,
  shownAgain: "Shown again on purpose",
  untouched: "Not changed by the patch",
  inPatch: (patch) => `in “${patch}”`,
  pinned: "Pinned to solve later",
  goToConflict: "Go to conflict",
  showOnly: "Show only this one",
  showOnlyHint:
    "Takes the decision back for this object alone. Everything else it hides stays hidden.",
  withoutConflict: "Hidden without a conflict",
  withoutConflictHint:
    "Objects the patch hides here although no collision involves them. Check them and show again what should stay.",
  flashHint: "Click to make them glow in the 3D view.",
  showAgain: "Show it again",
  carefulShort: "The game may miss it",
  lockedShort: "The game needs this object",
  gameShort: "Part of the game itself",
  gameChangedShort: "Game object, changed by a mod",
  waitingShort: "Waits for a switched-off mod",
  unnamed: (plugin, id) => `${plugin} ${id}`,
};

const de: ObjectReasonTexts = {
  spot: (spot) => `Ausgeblendet durch deine Entscheidung bei ${spot}`,
  pair: (first, second) => `Ausgeblendet mit dem Paar ${first} · ${second}, als Ganzes entschieden`,
  door: "Ausgeblendet: die übereinander liegenden Türen wurden zu einer",
  passage: (title) => `Ausgeblendet mit der Passage „${title}“`,
  around: (spot) => `Ausgeblendet mit dem, was um ${spot} stand`,
  near: (spot) => `Einzeln ausgeblendet, nahe bei ${spot}`,
  together: (name) => `Zusammen mit ${name} ausgeblendet`,
  decision: (spot) => `Noch ausgeblendet von der Entscheidung bei ${spot}`,
  hand: "Einzeln ausgeblendet, von Hand",
  own: "Einzeln ausgeblendet",
  orphan: "Ausgeblendet, kein Konflikt mehr",
  orphanHint:
    "Keine Kollision betrifft es mehr, zum Beispiel weil die andere Mod entfernt wurde. Der Patch blendet es trotzdem aus.",
  moved: "Vom Patch ein wenig verschoben",
  keptAt: (spot) => `Behalten bei ${spot}`,
  held: (title) => `Bleibt bei der Passage „${title}“: Das Spiel stützt sich darauf`,
  shownAgain: "Absichtlich wieder gezeigt",
  untouched: "Vom Patch nicht verändert",
  inPatch: (patch) => `in „${patch}“`,
  pinned: "Gemerkt, später selbst lösen",
  goToConflict: "Zum Konflikt",
  showOnly: "Nur dieses zeigen",
  showOnlyHint:
    "Nimmt die Entscheidung nur für dieses Objekt zurück. Alles andere, was sie ausblendet, bleibt ausgeblendet.",
  withoutConflict: "Ohne Konflikt ausgeblendet",
  withoutConflictHint:
    "Objekte, die der Patch hier ausblendet, obwohl keine Kollision sie betrifft. Prüfe sie und zeige wieder, was bleiben soll.",
  flashHint: "Ein Klick lässt sie in der 3D-Ansicht aufleuchten.",
  showAgain: "Wieder zeigen",
  carefulShort: "Das Spiel könnte es vermissen",
  lockedShort: "Das Spiel braucht dieses Objekt",
  gameShort: "Teil des Spiels selbst",
  gameChangedShort: "Spielobjekt, von einer Mod geändert",
  waitingShort: "Wartet auf eine ausgeschaltete Mod",
  unnamed: (plugin, id) => `${plugin} ${id}`,
};

export const objectReasonTexts: Record<Lang, ObjectReasonTexts> = { en, de };

/** The texts of an object's reason, in the session's language. */
export function useObjectReasonTexts(): ObjectReasonTexts {
  return objectReasonTexts[useSession().lang];
}
