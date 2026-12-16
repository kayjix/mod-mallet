// The texts of "Next up" on the overview, where the Tasks page
// went, in every language.

import type { Lang } from "./i18n";

export interface NextUpTexts {
  title: string;
  /** Says the list is cut: the rest is under "everything that is open". */
  more: string;
  showAll: string;
  hideAll: string;
  allTitle: string;
  toolbox: (count: number) => string;
}

const en: NextUpTexts = {
  title: "Next up",
  more: "There is more to do after these.",
  showAll: "Show everything that is open",
  hideAll: "Hide the full list",
  allTitle: "Everything that is open",
  toolbox: (count) =>
    count === 1
      ? "1 tool in the toolbox needs a look."
      : `${count} tools in the toolbox need a look.`,
};

const de: NextUpTexts = {
  title: "Als Nächstes",
  more: "Nach diesen gibt es noch mehr zu tun.",
  showAll: "Alles zeigen, was offen ist",
  hideAll: "Die ganze Liste einklappen",
  allTitle: "Alles, was offen ist",
  toolbox: (count) =>
    count === 1
      ? "1 Werkzeug in der Werkzeugkiste braucht einen Blick."
      : `${count} Werkzeuge in der Werkzeugkiste brauchen einen Blick.`,
};

export const nextUpTexts: Record<Lang, NextUpTexts> = { en, de };
