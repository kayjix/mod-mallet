// Texts of the menu for how the page of paths draws the nets that lie over
// each other, kept apart from `i18n.ts`.

import type { Lang } from "./i18n";
import type { NetsMode } from "./paths-display";

export interface PathsDisplayTexts {
  /** The menu button: what it opens, as its tooltip and label. */
  menu: string;
  /** The row of the nets that lie over each other. */
  netsName: string;
  /** The modes, short, as the options of that row. */
  modes: Record<NetsMode, string>;
  /** The modes, in a tooltip each. */
  modeTips: Record<NetsMode, string>;
  /** The switch for what a repair takes out, short. */
  hideTakenOut: string;
  /** The same, in its tooltip. */
  hideTakenOutTip: string;
  /** The switch of the height band, short; its tooltip is the cut's own. */
  band: string;
}

export const pathsDisplayTexts: Record<Lang, PathsDisplayTexts> = {
  en: {
    menu: "How the paths are drawn: the nets lying over each other, what a repair takes out, a height band",
    netsName: "Paths lying over each other",
    modes: { all: "All", repair: "Repair", game: "Game" },
    modeTips: {
      all: "Show all the nets lying over each other",
      repair: "Show only the net the repair lays",
      game: "Show only the net the game has",
    },
    hideTakenOut: "Leave out what the repair takes out",
    hideTakenOutTip: "Leave out the paths the repair takes out, so that only the new ones show",
    band: "Only between two heights",
  },
  de: {
    menu: "Wie die Wege gezeichnet werden: übereinanderliegende Netze, was eine Reparatur herausnimmt, ein Höhenband",
    netsName: "Übereinanderliegende Wege",
    modes: { all: "Alle", repair: "Reparatur", game: "Spiel" },
    modeTips: {
      all: "Alle übereinanderliegenden Netze zeigen",
      repair: "Nur das Netz zeigen, das die Reparatur legt",
      game: "Nur das Netz zeigen, das das Spiel hat",
    },
    hideTakenOut: "Herausgenommene weglassen",
    hideTakenOutTip:
      "Die Wege weglassen, die die Reparatur herausnimmt, damit nur die neuen zu sehen sind",
    band: "Nur zwischen zwei Höhen",
  },
};
