// Texts of the height cut and band of the 3D views, kept apart from `i18n.ts`.

import type { Lang } from "./i18n";

export interface HeightCutTexts {
  /** The switch in a room's bar: what it does, as its tooltip and label. */
  toggle: string;
  /** The switch in the bar of the open world, where only the paths are cut. */
  toggleOutside: string;
  /** The switch where there are no paths with heights here to cut. */
  unavailable: string;
  /** The upper end's name for a screen reader. */
  slider: string;
  /** The lower end's name for a screen reader. */
  lowerSlider: string;
  /** The slider's tooltip where there is only a cut: how to use it, with the keys. */
  sliderHint: string;
  /** The slider's tooltip with a band: both ends and how to use them. */
  bandHint: string;
  /** The switch on the slider: fade what lies above the line instead of cutting it away. */
  fade: string;
  fadeOnHint: string;
  fadeOffHint: string;
  /** What the upper end's value is, for a screen reader. */
  valueText: (metres: string) => string;
  /** What the lower end's value is, for a screen reader. */
  lowerValueText: (metres: string) => string;
}

export const heightCutTexts: Record<Lang, HeightCutTexts> = {
  en: {
    toggle: "Cut away from above, and show paths only between two heights",
    toggleOutside: "Show paths only between two heights",
    unavailable: "No paths with heights here to cut",
    slider: "Upper end of the cut",
    lowerSlider: "Lower end: paths below it are left out",
    sliderHint:
      "Everything above this height is cut away. Up and down arrow keys or the wheel move it by a metre, Shift by five, Home goes to the top, End to the bottom. Double-click a spot in the view to cut just above it.",
    bandHint:
      "The upper end cuts away everything above it (outdoors: only paths). The lower end leaves out the paths below it; at the bottom it is off. Drag an end, or use the arrow keys or the wheel over it: a metre a step, Shift five, Home and End to the ends. Double-click a spot in the view to set the level there: 2.5 m above it, and 1 m below it where the lower end is on.",
    fade: "Fade what lies above",
    fadeOnHint:
      "What lies above the line is faded: light and see-through, so that the paths below stay readable. Click to cut it away instead.",
    fadeOffHint:
      "What lies above the line is cut away. Click to fade it instead: light and see-through, so that the paths below stay readable.",
    valueText: (metres) => `${metres} above the lowest point`,
    lowerValueText: (metres) => `${metres} above the lowest point; paths below are left out`,
  },
  de: {
    toggle: "Von oben wegschneiden und Wege nur zwischen zwei Höhen zeigen",
    toggleOutside: "Wege nur zwischen zwei Höhen zeigen",
    unavailable: "Hier gibt es keine Wege mit Höhen zum Schneiden",
    slider: "Oberes Ende des Schnitts",
    lowerSlider: "Unteres Ende: Wege darunter werden weggelassen",
    sliderHint:
      "Alles oberhalb dieser Höhe wird weggeschnitten. Pfeil hoch und runter oder das Mausrad bewegen sie um einen Meter, mit Umschalt um fünf, Pos1 geht nach oben, Ende nach unten. Ein Doppelklick auf eine Stelle im Bild schneidet knapp darüber.",
    bandHint:
      "Das obere Ende schneidet alles darüber weg (draußen: nur Wege). Das untere Ende lässt die Wege darunter weg; ganz unten ist es aus. Zieh ein Ende, oder nimm die Pfeiltasten oder das Mausrad darüber: ein Meter pro Schritt, mit Umschalt fünf, Pos1 und Ende zu den Enden. Ein Doppelklick auf eine Stelle im Bild legt die Höhe dort fest: 2,5 m darüber und, wo das untere Ende an ist, 1 m darunter.",
    fade: "Was darüber liegt, ausblenden",
    fadeOnHint:
      "Was über der Linie liegt, wird ausgeblendet: hell und durchscheinend, damit die Wege darunter lesbar bleiben. Ein Klick schneidet es stattdessen weg.",
    fadeOffHint:
      "Was über der Linie liegt, wird weggeschnitten. Ein Klick blendet es stattdessen aus: hell und durchscheinend, damit die Wege darunter lesbar bleiben.",
    valueText: (metres) => `${metres} über dem tiefsten Punkt`,
    lowerValueText: (metres) =>
      `${metres} über dem tiefsten Punkt; Wege darunter werden weggelassen`,
  },
};
