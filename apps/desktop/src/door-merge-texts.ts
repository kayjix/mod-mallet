// Texts of merging two doors by hand (ADR 0067), for someone who installs
// mods but has never opened a modding tool.

import type { DoorRefusal } from "./generated/door-preview";
import type { Lang } from "./i18n";

export interface DoorMergeTexts {
  /** The button on a door's card. */
  start: string;
  startHint: string;
  /** While the other door is to be picked. */
  pickOther: string;
  cancel: string;
  /** The heading of what merging two doors means. */
  heading: (first: string, second: string) => string;
  explain: string;
  asking: string;
  /** No scan kept its doors yet. */
  noScan: string;
  /** Why two doors cannot be merged. */
  refused: Record<DoorRefusal, string>;
  /** Keeping this door would hide one a quest names. */
  questDoor: (door: string) => string;
  questShort: string;
}

export const doorMergeTexts: Record<Lang, DoorMergeTexts> = {
  en: {
    start: "Merge with another door…",
    startHint:
      "Two doors in one doorway, which the scan did not find: pick the other one, then choose which stays. The other is hidden, and every way that led to it leads to the one that stays.",
    pickOther: "Now pick the other door in the view.",
    cancel: "Cancel",
    heading: (first, second) => `Merge ${first} and ${second}`,
    explain:
      "Choose the door that stays. The other is hidden; the doors on the other side and the paths of characters are led to the one that stays. The next scan shows them as one doorway.",
    asking: "Looking at both doors…",
    noScan: "Scan once more first: the doors of the last scan are not at hand.",
    refused: {
      missing:
        "One of them is not a door the game shows: it is switched off, gone since the last scan, or no door at all.",
      same: "That is the same door.",
      unseen:
        "One of them has no model, so nobody sees it: a mod keeps such a door for quests where it took the game's away. Leave it as it is.",
      "other-place":
        "They are not in the same place: one is inside and the other outside, or they are in different rooms.",
      "far-apart": "They stand too far apart to be one doorway.",
      "lead-apart":
        "They lead to different places, and the game can take you to only one. Merging them would lose a way; keep both.",
      "one-way": "These are the two ends of one way: one leads to the other.",
    },
    questDoor: (door) =>
      `A quest names ${door}, so it must stay. Keep that one, or leave the doors as they are.`,
    questShort: "A quest names this door: it must stay.",
  },
  de: {
    start: "Mit einer anderen Tür zusammenlegen…",
    startHint:
      "Zwei Türen in einem Durchgang, die der Scan nicht gefunden hat: Wähle die andere, dann, welche bleibt. Die andere wird ausgeblendet, und jeder Weg, der zu ihr führte, führt zu der, die bleibt.",
    pickOther: "Wähle jetzt die andere Tür in der Ansicht.",
    cancel: "Abbrechen",
    heading: (first, second) => `${first} und ${second} zusammenlegen`,
    explain:
      "Wähle die Tür, die bleibt. Die andere wird ausgeblendet; die Türen auf der anderen Seite und die Wege der Figuren führen dann zu der, die bleibt. Der nächste Scan zeigt beide als einen Durchgang.",
    asking: "Sehe mir beide Türen an…",
    noScan: "Scanne erst noch einmal: Die Türen des letzten Scans liegen nicht vor.",
    refused: {
      missing:
        "Eine davon ist keine Tür, die das Spiel zeigt: Sie ist abgeschaltet, seit dem letzten Scan weg, oder gar keine Tür.",
      same: "Das ist dieselbe Tür.",
      unseen:
        "Eine davon hat kein Modell, niemand sieht sie: Eine Mod behält so eine Tür für Quests, wo sie die des Spiels weggenommen hat. Lass sie, wie sie ist.",
      "other-place":
        "Sie sind nicht am selben Ort: Eine ist drinnen und die andere draußen, oder sie sind in verschiedenen Räumen.",
      "far-apart": "Sie stehen zu weit auseinander, um ein Durchgang zu sein.",
      "lead-apart":
        "Sie führen an verschiedene Orte, und das Spiel kann dich nur an einen bringen. Sie zusammenzulegen kostete einen Weg; behalte beide.",
      "one-way": "Das sind die beiden Enden eines Wegs: Die eine führt zur anderen.",
    },
    questDoor: (door) =>
      `Eine Quest nennt ${door}, sie muss also bleiben. Behalte diese, oder lass die Türen, wie sie sind.`,
    questShort: "Eine Quest nennt diese Tür: Sie muss bleiben.",
  },
};
