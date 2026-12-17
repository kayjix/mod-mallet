// The words with an explanation, and what each means (see glossary.tsx).

import type { Lang } from "../i18n";

/** The words that have an explanation. */
export type TermId = "spot" | "passage" | "duel" | "patch" | "winner";

/** What each word means, in the words of someone who has never opened a modding tool. */
export const glossaryTexts: Record<Lang, Record<TermId, string>> = {
  en: {
    spot: "A place on the map where two mods put something at the same spot, so that the game can show only one of them.",
    passage:
      "Several spots that belong together, such as one building or one stretch of land, which you decide in one go.",
    duel: "Two mods that bring the same file or thing. The game can use only one version of it.",
    patch:
      "A small mod made by Mod Mallet that holds your decisions, so that your other mods stay untouched.",
    winner: "The mod whose version the game uses where two mods disagree.",
  },
  de: {
    spot: "Ein Platz auf der Karte, an dem zwei Mods etwas an dieselbe Stelle setzen, sodass das Spiel nur eines davon zeigen kann.",
    passage:
      "Mehrere Stellen, die zusammengehören, etwa ein Gebäude oder ein Stück Land, und die du auf einmal entscheidest.",
    duel: "Zwei Mods, die dieselbe Datei oder Sache mitbringen. Das Spiel kann nur eine Fassung davon nutzen.",
    patch:
      "Eine kleine Mod, die Mod Mallet erstellt und in der deine Entscheidungen stehen, damit deine anderen Mods unberührt bleiben.",
    winner: "Die Mod, deren Fassung das Spiel nutzt, wo zwei Mods sich widersprechen.",
  },
};

/** The explanation of a word in a language. */
export function glossaryText(lang: Lang, id: TermId): string {
  return glossaryTexts[lang][id];
}
