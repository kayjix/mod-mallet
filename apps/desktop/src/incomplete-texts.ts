// The words of the quiet chips that say a result is incomplete: how many
// things could not be read, found or built, with the reason in the ⓘ.

import type { Lang } from "./i18n";

/** What one chip says, by what is missing. */
export interface IncompleteTexts {
  /** Plugins, archives or files that could not be read for a view. */
  unreadable: (count: number) => string;
  unreadableInfo: (names: readonly string[]) => string;
  /** A layer of a view that could not be made or loaded. */
  viewFailed: (count: number) => string;
  viewFailedInfo: (what: readonly string[]) => string;
  /** Regions of paths that could not be built. */
  buildsFailed: (count: number) => string;
  buildsFailedInfo: string;
  /** Moved objects whose place or model was not found. */
  movesNotFound: (count: number) => string;
  movesNotFoundInfo: string;
  /** Standing objects left out of what new paths must not run into. */
  standingLeftOut: (count: number) => string;
  standingLeftOutInfo: string;
  /** Names of the layers of a view. */
  layers: Record<ViewLayer, string>;
}

/** The parts of a 3D view that can fail on their own. */
export type ViewLayer =
  "objects" | "land" | "level" | "paths" | "area" | "ground" | "groundTextures";

const SHOWN_NAMES = 8;

/** The names for a tooltip: the first few, then how many more. */
function listed(names: readonly string[], more: (n: number) => string): string {
  const head = names.slice(0, SHOWN_NAMES).join(", ");
  return names.length > SHOWN_NAMES ? `${head}, ${more(names.length - SHOWN_NAMES)}` : head;
}

const en: IncompleteTexts = {
  unreadable: (n) => `${n} not read`,
  unreadableInfo: (names) =>
    `${listed(names, (n) => `and ${n} more`)} could not be read. What is missing here may be there all the same.`,
  viewFailed: (n) => `${n} ${n === 1 ? "part" : "parts"} missing`,
  viewFailedInfo: (what) =>
    `${what.join(", ")} could not be made or loaded, so the view is drawn without ${what.length === 1 ? "it" : "them"}. See the log for the reason.`,
  buildsFailed: (n) => `${n} not built`,
  buildsFailedInfo:
    "Some regions of paths to build could not be worked out here. The ways are drawn as if those were not built.",
  movesNotFound: (n) => `${n} not found`,
  movesNotFoundInfo:
    "Some moved objects could not be found, or their model could not be read, so their paths are not carried along.",
  standingLeftOut: (n) => `${n} not checked`,
  standingLeftOutInfo:
    "So many objects stand near the moved ones that the farthest were left out of what new paths must not run into. The paths laid may run into them.",
  layers: {
    objects: "the objects",
    land: "the land",
    level: "the distant view",
    paths: "the paths",
    area: "the places",
    ground: "the ground of some cells",
    groundTextures: "some ground textures",
  },
};

const de: IncompleteTexts = {
  unreadable: (n) => `${n} nicht gelesen`,
  unreadableInfo: (names) =>
    `${listed(names, (n) => `und ${n} weitere`)} ließen sich nicht lesen. Was hier fehlt, kann trotzdem da sein.`,
  viewFailed: (n) => `${n} ${n === 1 ? "Teil fehlt" : "Teile fehlen"}`,
  viewFailedInfo: (what) =>
    `${what.join(", ")} ließ${what.length === 1 ? "" : "en"} sich nicht machen oder laden, die Ansicht wird ohne ${what.length === 1 ? "das" : "sie"} gezeichnet. Den Grund nennt das Protokoll.`,
  buildsFailed: (n) => `${n} nicht gebaut`,
  buildsFailedInfo:
    "Einige Wegbereiche, die gebaut werden sollten, ließen sich hier nicht berechnen. Die Wege sind gezeichnet, als wären sie nicht gebaut.",
  movesNotFound: (n) => `${n} nicht gefunden`,
  movesNotFoundInfo:
    "Einige verschobene Objekte wurden nicht gefunden oder ihr Modell ließ sich nicht lesen, darum gehen ihre Wege nicht mit.",
  standingLeftOut: (n) => `${n} nicht geprüft`,
  standingLeftOutInfo:
    "Bei den verschobenen Objekten stehen so viele andere, dass die entferntesten nicht geprüft wurden, wenn neue Wege nirgends anstoßen sollen. Die gelegten Wege können daran anstoßen.",
  layers: {
    objects: "die Objekte",
    land: "das Land",
    level: "die Fernsicht",
    paths: "die Wege",
    area: "die Orte",
    ground: "der Boden einiger Zellen",
    groundTextures: "einige Bodentexturen",
  },
};

/** The chip texts in `lang`. */
export const incompleteTexts: Record<Lang, IncompleteTexts> = { en, de };
