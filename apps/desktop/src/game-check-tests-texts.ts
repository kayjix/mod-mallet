// The texts of the test places in the check list for the game (package 23),
// in every language of the app.

import type { TestGroup } from "./game-check-tests.ts";
import type { Lang } from "./i18n";

/** What the test places say. */
export interface TestPlaceTexts {
  /** The optional group's title in the check list. */
  title: string;
  /** What the group is for, as a tooltip. */
  hint: string;
  group: Record<TestGroup, string>;
  /** The name of a place by its id. */
  name: Record<string, string>;
  /** What to do and look for there. */
  look: Record<string, string>;
  /** Said where a place has no result yet. */
  summary: (fine: number, total: number, notFine: number) => string;
  /** The overview's tile: places that were not fine in the game. */
  waitNotFine: string;
  /** A mark's tooltip on a page: where it was not fine, and what was written. */
  markTitle: (date: string, note: string | undefined) => string;
}

const en: TestPlaceTexts = {
  title: "Test places",
  hint: "Optional. Places that are worth a look in the game whatever the patch wrote: stand there, look as described, and say whether it was fine.",
  group: {
    harbour: "Harbour and walking paths",
    more: "Also worth a look",
  },
  name: {
    "solitude-harbour": "Solitude harbour",
    "rift-retreat": "Rift Retreat",
    "windhelm-palace": "Windhelm, the palace",
    "raven-rock": "Raven Rock",
    honningbrew: "Honningbrew Meadery",
  },
  look: {
    "solitude-harbour":
      "Walk from the pier onto the boat and along the quay to the East Empire Company warehouse. The ship and its crates stand in one piece, nothing flickers, and you can walk where the pier meets the boat.",
    "rift-retreat":
      "Walk around the tower and through its door. Watch someone walk to the tower: they reach the door and do not stop at the wall.",
    "windhelm-palace":
      "Go up to the palace gate and watch a guard walk through it. The doors open once and the guard does not get stuck in the gateway.",
    "raven-rock":
      "Walk through the town and to its gate. People and guards cross the town without stopping, and the doors lead where they should.",
    honningbrew:
      "Step through the door and look around the meadery. Furniture and barrels stand clear of each other, and someone can walk between them.",
  },
  summary: (fine, total, notFine) =>
    `${fine} of ${total} fine${notFine > 0 ? `, ${notFine} not fine` : ""}`,
  waitNotFine: "Places that were not fine in the game",
  markTitle: (date, note) =>
    `Not fine in the game, marked on ${date}${note === undefined ? "" : `: ${note}`}`,
};

const de: TestPlaceTexts = {
  title: "Testorte",
  hint: "Freiwillig. Orte, die einen Blick im Spiel wert sind, egal was der Patch geschrieben hat: hingehen, wie beschrieben schauen und sagen, ob es gepasst hat.",
  group: {
    harbour: "Hafen und Wege",
    more: "Auch einen Blick wert",
  },
  name: {
    "solitude-harbour": "Hafen von Einsamkeit",
    "rift-retreat": "Rift Retreat",
    "windhelm-palace": "Windhelm, der Palast",
    "raven-rock": "Rabenfels",
    honningbrew: "Honningbrau-Metbrauerei",
  },
  look: {
    "solitude-harbour":
      "Geh vom Steg auf das Boot und am Kai entlang zum Lagerhaus der Ostimperialen Handelsgesellschaft. Schiff und Kisten stehen heil da, nichts flackert, und du kannst dort gehen, wo Steg und Boot sich treffen.",
    "rift-retreat":
      "Geh um den Turm herum und durch seine Tür. Schau, wie jemand zum Turm läuft: Er erreicht die Tür und bleibt nicht an der Wand stehen.",
    "windhelm-palace":
      "Geh zum Tor des Palasts und schau, wie eine Wache hindurchläuft. Die Türen öffnen sich einmal, und die Wache bleibt nicht im Torweg hängen.",
    "raven-rock":
      "Geh durch die Stadt bis zum Tor. Leute und Wachen durchqueren die Stadt, ohne stehen zu bleiben, und die Türen führen dahin, wohin sie sollen.",
    honningbrew:
      "Tritt durch die Tür und sieh dich in der Brauerei um. Möbel und Fässer stehen frei voneinander, und man kann dazwischen gehen.",
  },
  summary: (fine, total, notFine) =>
    `${fine} von ${total} in Ordnung${notFine > 0 ? `, ${notFine} passt nicht` : ""}`,
  waitNotFine: "Orte, die im Spiel nicht gepasst haben",
  markTitle: (date, note) =>
    `Im Spiel hat es nicht gepasst, am ${date} markiert${note === undefined ? "" : `: ${note}`}`,
};

/** The texts of the test places in every language. */
export const testPlaceTexts: Record<Lang, TestPlaceTexts> = { en, de };
