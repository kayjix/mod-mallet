// The words of the hidden mini-game, in English and German.

import { useSession } from "./Actions";
import type { Lang } from "./i18n";

export interface HammerGameTexts {
  title: string;
  close: string;
  /** What the game is and how it is played, for the ⓘ. */
  how: string;
  promptAngle: string;
  promptPower: string;
  promptFly: string;
  distance: (metres: number) => string;
  best: (metres: number) => string;
  resultTitle: (metres: number) => string;
  newBest: string;
  place: (place: number) => string;
  noPlace: string;
  listTitle: string;
  again: string;
  /** The one hidden result of the search. */
  searchTitle: string;
  searchDetail: string;
  /** The names of the things on the way, for the screen reader. */
  stageLabel: string;
}

const en: HammerGameTexts = {
  title: "Mal's Cabbage Toss",
  close: "Close",
  how: "Mal wants to send the grumpy cabbage as far as it will go. Click (or press Space) to lift the mallet and choose the angle, click again at the right moment to swing. The cabbage rolls off the cliff. Red mushrooms bounce it up, ice lets it slide, the friendly mammoth flings it ahead, and bee hives and thorn bushes stop it dead. Esc closes the game.",
  promptAngle: "Click to lift the mallet",
  promptPower: "Click to swing!",
  promptFly: "",
  distance: (metres) => `${metres.toFixed(1)} m`,
  best: (metres) => `Best ${metres.toFixed(1)} m`,
  resultTitle: (metres) => `${metres.toFixed(1)} metres`,
  newBest: "A new best!",
  place: (place) => `Place ${place} on your list`,
  noPlace: "Not on the list this time.",
  listTitle: "Your best throws",
  again: "Throw again",
  searchTitle: "Hammer time!",
  searchDetail: "A little something with the mallet",
  stageLabel: "Mal swings a mallet at a grumpy cabbage on a snowy cliff",
};

const de: HammerGameTexts = {
  title: "Mals Kohlwurf",
  close: "Schließen",
  how: "Mal will den mürrischen Kohlkopf so weit wie möglich schicken. Klicke (oder drücke die Leertaste), um den Hammer zu heben und den Winkel zu wählen, und klicke im richtigen Moment noch einmal zum Schlag. Der Kohlkopf rollt von der Klippe. Rote Pilze lassen ihn hochspringen, auf Eis rutscht er weit, der freundliche Mammut-Hügel schleudert ihn voran, Bienenstöcke und Dornenbüsche bremsen ihn aus. Mit Esc schließt du das Spiel.",
  promptAngle: "Klicken, um den Hammer zu heben",
  promptPower: "Klicken zum Schlag!",
  promptFly: "",
  distance: (metres) => `${metres.toFixed(1).replace(".", ",")} m`,
  best: (metres) => `Bestwert ${metres.toFixed(1).replace(".", ",")} m`,
  resultTitle: (metres) => `${metres.toFixed(1).replace(".", ",")} Meter`,
  newBest: "Neuer Bestwert!",
  place: (place) => `Platz ${place} auf deiner Liste`,
  noPlace: "Diesmal nicht auf der Liste.",
  listTitle: "Deine besten Würfe",
  again: "Nochmal werfen",
  searchTitle: "Hammerzeit!",
  searchDetail: "Eine kleine Überraschung mit dem Hammer",
  stageLabel:
    "Mal schwingt einen Hammer gegen einen mürrischen Kohlkopf auf einer verschneiten Klippe",
};

export const hammerGameTexts: Record<Lang, HammerGameTexts> = { en, de };

export function useHammerGameTexts(): HammerGameTexts {
  return hammerGameTexts[useSession().lang];
}
