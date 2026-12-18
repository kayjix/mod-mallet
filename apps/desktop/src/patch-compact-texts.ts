// The texts of the compact patch page (package 7.9): the list of decisions
// with its search and bulk actions, the read-back proofs, and the folded
// sections around them.

import { useSession } from "./Actions";
import type { PatchClash } from "./generated/written-patch";
import type { Lang } from "./i18n";
import type { ProofKind } from "./repair-proofs";

export interface PatchCompactTexts {
  /** The search field over a patch's decisions. */
  search: string;
  /** How many of the decisions the search leaves. */
  matching: (shown: number, total: number) => string;
  noMatch: string;
  /** What the picked entries are, and the bulk actions. */
  picked: (count: number) => string;
  pickEntry: (text: string) => string;
  pickAll: (what: string) => string;
  clearPicked: string;
  leaveOut: string;
  leaveOutHint: string;
  includeAgain: string;
  includeAgainHint: string;
  /** The button of one entry that leaves it out of the patch or takes it back in. */
  leaveOutOne: string;
  includeOne: string;
  /** The mods the patch is about, folded. */
  modsProblems: (count: number) => string;
  /** A count of the patches that disagree. */
  disagreeing: (count: number) => string;
  /** The read-back after writing. */
  proofsTitle: string;
  proofsNote: string;
  proofsAll: (total: number) => string;
  proofsSome: (proven: number, total: number) => string;
  proofKind: Record<ProofKind, string>;
  proofKindCount: (kind: string, proven: number, total: number) => string;
  proofOk: string;
  proofNot: string;
  proofNotNote: string;
  proofLost: (count: number) => string;
  proofNoReach: string;
  /** Where the patch just written decides the same thing as another one, differently. */
  clashes: (count: number) => string;
  /** The explanation behind the notice, for its details. */
  clashesNote: string;
  clashLine: (patch: string, kind: PatchClash["kind"], record: string) => string;
}

const en: PatchCompactTexts = {
  search: "Search the decisions",
  matching: (shown, total) => `${shown} of ${total}`,
  noMatch: "No decision matches this search.",
  picked: (count) => (count === 1 ? "1 decision picked" : `${count} decisions picked`),
  pickEntry: (text) => `Pick: ${text}`,
  pickAll: (what) => `Pick everything of ${what}`,
  clearPicked: "Clear",
  leaveOut: "Leave out",
  leaveOutHint:
    "Leaves the picked decisions out of the patch when it is written. They stay in the list, struck through, and can be included again.",
  includeAgain: "Include again",
  includeAgainHint: "Puts the picked decisions back into the patch.",
  leaveOutOne: "Leave this decision out of the patch",
  includeOne: "Put this decision back into the patch",
  modsProblems: (count) => `${count} not in the game`,
  disagreeing: (count) => `${count} disagree`,
  proofsTitle: "Read back after writing",
  proofsNote:
    "After the patch was written, its plugin of paths was read back as the game will read it: every mesh is there as planned, and the places characters reached before are still reached.",
  proofsAll: (total) =>
    total === 1
      ? "Read back: the repair works as planned."
      : `Read back: all ${total} repairs work as planned.`,
  proofsSome: (proven, total) => `Read back: ${proven} of ${total} repairs work as planned.`,
  proofKind: {
    between: "Between mods",
    "over-hidden": "Over hidden objects",
    carried: "Carried with moves",
    build: "Built",
    relay: "Laid anew",
    edit: "Edited by hand",
    world: "Mallet your world",
  },
  proofKindCount: (kind, proven, total) => `${kind}: ${proven} of ${total}`,
  proofOk: "as planned",
  proofNot: "not as planned",
  proofNotNote:
    "Its meshes did not all read back as planned, so the game may not use this repair. Write the patch again; if it stays so, leave this repair out.",
  proofLost: (count) =>
    count === 1 ? "1 place is no longer reached" : `${count} places are no longer reached`,
  proofNoReach: "the places around it could not be looked at",
  clashes: (count) =>
    count === 1
      ? "Another of your patches decides one thing differently."
      : `Other patches of yours decide ${count} things differently.`,
  clashesNote: "The game uses all of these patches, and what loads later wins where they differ.",
  clashLine: (patch, kind, record) =>
    `${patch}: ${
      {
        "same-key": "decides it another way",
        "hidden-and-moved": "hides what this patch moves, or the other way round",
        "moved-and-taken-back": "moves what the other takes back to the game's version",
        "paths-repaired-twice": "repairs the same paths in another way",
      }[kind]
    } (${record})`,
};

const de: PatchCompactTexts = {
  search: "Entscheidungen durchsuchen",
  matching: (shown, total) => `${shown} von ${total}`,
  noMatch: "Keine Entscheidung passt zu dieser Suche.",
  picked: (count) => (count === 1 ? "1 Entscheidung gewählt" : `${count} Entscheidungen gewählt`),
  pickEntry: (text) => `Wählen: ${text}`,
  pickAll: (what) => `Alles von ${what} wählen`,
  clearPicked: "Aufheben",
  leaveOut: "Weglassen",
  leaveOutHint:
    "Lässt die gewählten Entscheidungen beim Schreiben des Patches weg. Sie bleiben durchgestrichen in der Liste und können wieder aufgenommen werden.",
  includeAgain: "Wieder aufnehmen",
  includeAgainHint: "Nimmt die gewählten Entscheidungen wieder in den Patch auf.",
  leaveOutOne: "Diese Entscheidung aus dem Patch weglassen",
  includeOne: "Diese Entscheidung wieder in den Patch aufnehmen",
  modsProblems: (count) => `${count} nicht im Spiel`,
  disagreeing: (count) => `${count} uneins`,
  proofsTitle: "Nach dem Schreiben zurückgelesen",
  proofsNote:
    "Nach dem Schreiben wurde das Plugin der Wege so zurückgelesen, wie das Spiel es liest: Jedes Netz ist wie geplant da, und die Orte, die Figuren vorher erreichten, werden weiter erreicht.",
  proofsAll: (total) =>
    total === 1
      ? "Zurückgelesen: Die Reparatur wirkt wie geplant."
      : `Zurückgelesen: Alle ${total} Reparaturen wirken wie geplant.`,
  proofsSome: (proven, total) =>
    `Zurückgelesen: ${proven} von ${total} Reparaturen wirken wie geplant.`,
  proofKind: {
    between: "Zwischen Mods",
    "over-hidden": "Unter versteckten Objekten",
    carried: "Mit Verschiebungen mitgenommen",
    build: "Gebaut",
    relay: "Neu verlegt",
    edit: "Von Hand bearbeitet",
    world: "Mallet your world",
  },
  proofKindCount: (kind, proven, total) => `${kind}: ${proven} von ${total}`,
  proofOk: "wie geplant",
  proofNot: "nicht wie geplant",
  proofNotNote:
    "Nicht alle Netze wurden wie geplant zurückgelesen, das Spiel nutzt diese Reparatur also vielleicht nicht. Schreib den Patch neu; bleibt es so, lass diese Reparatur weg.",
  proofLost: (count) =>
    count === 1 ? "1 Ort wird nicht mehr erreicht" : `${count} Orte werden nicht mehr erreicht`,
  proofNoReach: "die Orte ringsum konnten nicht angesehen werden",
  clashes: (count) =>
    count === 1
      ? "Ein anderer deiner Patches entscheidet eine Sache anders."
      : `Andere deiner Patches entscheiden ${count} Dinge anders.`,
  clashesNote:
    "Das Spiel nutzt alle diese Patches, und was später lädt, gewinnt, wo sie sich unterscheiden.",
  clashLine: (patch, kind, record) =>
    `${patch}: ${
      {
        "same-key": "entscheidet es anders",
        "hidden-and-moved": "versteckt, was dieser Patch verschiebt, oder umgekehrt",
        "moved-and-taken-back": "verschiebt, was der andere auf die Fassung des Spiels zurücksetzt",
        "paths-repaired-twice": "repariert dieselben Wege anders",
      }[kind]
    } (${record})`,
};

export const patchCompactTexts: Record<Lang, PatchCompactTexts> = { en, de };

/** The texts in the window's language. */
export function usePatchCompactTexts(): PatchCompactTexts {
  return patchCompactTexts[useSession().lang];
}
