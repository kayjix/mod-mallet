// Texts of the height cut of the room views, kept apart from `i18n.ts`.

import type { Lang } from "./i18n";

export interface HeightCutTexts {
  /** The switch in the bar: what it does, as its tooltip and label. */
  toggle: string;
  /** The slider's name for a screen reader. */
  slider: string;
  /** The slider's tooltip: how to use it, with the keys. */
  sliderHint: string;
  /** What the slider's value is, for a screen reader. */
  valueText: (metres: string) => string;
}

export const heightCutTexts: Record<Lang, HeightCutTexts> = {
  en: {
    toggle: "Cut away from above",
    slider: "Height of the cut",
    sliderHint:
      "Everything above this height is cut away. Up and down arrow keys or the wheel move it by a metre, Shift by five, Home goes to the top, End to the bottom. Double-click a spot in the view to cut just above it.",
    valueText: (metres) => `${metres} above the lowest floor`,
  },
  de: {
    toggle: "Von oben wegschneiden",
    slider: "Höhe des Schnitts",
    sliderHint:
      "Alles oberhalb dieser Höhe wird weggeschnitten. Pfeil hoch und runter oder das Mausrad bewegen sie um einen Meter, mit Umschalt um fünf, Pos1 geht nach oben, Ende nach unten. Ein Doppelklick auf eine Stelle im Bild schneidet knapp darüber.",
    valueText: (metres) => `${metres} über dem tiefsten Boden`,
  },
};
