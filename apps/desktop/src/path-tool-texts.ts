// Texts of the places of the tools of paths in the 3D views (ADR 0095),
// kept apart from `i18n.ts` like the texts of every newer part of the window.

import type { Lang } from "./i18n";
import type { PathToolId } from "./path-tools";

export interface PathToolTexts {
  names: Record<PathToolId, string>;
  notYet: string;
}

export const pathToolTexts: Record<Lang, PathToolTexts> = {
  en: {
    names: {
      "paths.connect": "Connect pieces of path",
      "paths.block": "Block pieces of path",
      "paths.fill": "Fill a gap in the paths",
      "paths.door": "Attach paths to a door",
    },
    notYet: "Not built yet: it comes with a later version.",
  },
  de: {
    names: {
      "paths.connect": "Wegstücke verbinden",
      "paths.block": "Wegstücke sperren",
      "paths.fill": "Eine Lücke in den Wegen füllen",
      "paths.door": "Wege an eine Tür anschließen",
    },
    notYet: "Noch nicht gebaut: Es kommt mit einer späteren Version.",
  },
};
