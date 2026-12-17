// Texts of the tools every 3D view shares: kept apart from `i18n.ts`, as
// every package does.

import type { Lang } from "./i18n";

export interface ViewToolTexts {
  markings: string;
  /** What the switch does, with its key on Map collisions as bound now (none: "" leaves it out). */
  markingsHint: (key: string) => string;
  /** What the markings mean where the page says nothing of its own. */
  legendCollisions: string;
  legendHidden: string;
  trees: string;
  treesHint: string;
  /** The switch of the objects' names (the T of the views' toolbar), with its key as bound now. */
  names: string;
  /** What each state of the switch writes. */
  namesState: Record<"off" | "places" | "all", string>;
  /** What the switch does; `places` tells whether the view has places to name. */
  namesHint: (key: string, places: boolean) => string;
  zoomIn: string;
  zoomOut: string;
  fromAbove: string;
  showAll: string;
}

export const viewToolTexts: Record<Lang, ViewToolTexts> = {
  en: {
    markings: "Markings",
    markingsHint: (key) =>
      `Off: the place as the game would show it, nothing tinted and what the patch hides left out. The same in every 3D view.${key === "" ? "" : ` Key ${key} on Map collisions.`}`,
    legendCollisions: "Parts of collisions",
    legendHidden: "Red and see-through: what the patch hides.",
    trees: "Show trees",
    treesHint:
      "Trees, plants and grass placed near. Off, they are left out, so that they do not hide what mods built. The same in every 3D view.",
    names: "Names",
    namesState: { off: "off", places: "places only", all: "everything" },
    namesHint: (key, places) =>
      `${places ? "Click to go through: no names (what is pointed at is named in a tooltip), the names of places, the names of everything." : "Click to switch: no names (what is pointed at is named in a tooltip), or the names of all marked objects."} The same in every 3D view.${key === "" ? "" : ` Key ${key}.`}`,
    zoomIn: "Closer",
    zoomOut: "Farther",
    fromAbove: "From above",
    showAll: "Show all",
  },
  de: {
    markings: "Markierungen",
    markingsHint: (key) =>
      `Aus: der Ort, wie das Spiel ihn zeigt, nichts eingefärbt und was der Patch ausblendet weggelassen. In jeder 3D-Ansicht gleich.${key === "" ? "" : ` Taste ${key} in Karten-Kollisionen.`}`,
    legendCollisions: "Teile von Kollisionen",
    legendHidden: "Rot und durchscheinend: was der Patch ausblendet.",
    trees: "Bäume zeigen",
    treesHint:
      "Bäume, Pflanzen und Gras in der Nähe. Aus, bleiben sie weg, damit sie nicht verdecken, was Mods gebaut haben. In jeder 3D-Ansicht gleich.",
    names: "Namen",
    namesState: { off: "aus", places: "nur Orte", all: "alles" },
    namesHint: (key, places) =>
      `${places ? "Klick schaltet weiter: keine Namen (was der Zeiger trifft, steht in einem Tooltip), die Namen der Orte, die Namen von allem." : "Klick schaltet um: keine Namen (was der Zeiger trifft, steht in einem Tooltip) oder die Namen aller markierten Objekte."} In jeder 3D-Ansicht gleich.${key === "" ? "" : ` Taste ${key}.`}`,
    zoomIn: "Näher",
    zoomOut: "Weiter weg",
    fromAbove: "Von oben",
    showAll: "Alles zeigen",
  },
};
