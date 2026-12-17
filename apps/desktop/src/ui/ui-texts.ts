// The few words of the shared UI kit itself (ADR 0077): what a screen
// reader hears for a note's sign, the kit's undo button, and the words
// around a sorting button and a note that opens.

import type { Lang } from "../i18n";

/** The tones a note, a chip or a status can have. */
export type Tone = "info" | "ok" | "warning" | "danger" | "neutral";

export interface UiTexts {
  /** What each tone's sign means, read before the note's text. */
  tone: Record<Tone, string>;
  /** The button that takes a just made change back. */
  undo: string;
  /** The sorting button's tooltip: the order now, and that a click changes it. */
  sortedBy: (order: string) => string;
  /** On a note that opens: to read the rest. */
  more: string;
  /** A group of notices gathered into one line: "2 things need you". */
  notices: (count: number) => string;
  /** The menu of optional actions behind an ellipsis. */
  moreActions: string;
  /** The button that shows the rest of a capped list. */
  showMore: (left: number) => string;
  /** The button that folds a long list back to its first items. */
  showFewer: string;
  /** Where a page of a list lies: "21–40 of 57". */
  range: (from: number, to: number, total: number) => string;
  previousPage: string;
  nextPage: string;
  /** What the pager is, for a screen reader. */
  pager: string;
}

export const uiTexts: Record<Lang, UiTexts> = {
  en: {
    tone: {
      info: "Note",
      ok: "Done",
      warning: "Careful",
      danger: "Problem",
      neutral: "",
    },
    undo: "Undo",
    sortedBy: (order) => `Sorted: ${order}. Click for the next order.`,
    more: "More",
    notices: (count) => `${count} things need you`,
    moreActions: "More actions",
    showMore: (left) => `Show ${left} more`,
    showFewer: "Show fewer",
    range: (from, to, total) => `${from}–${to} of ${total}`,
    previousPage: "Previous page",
    nextPage: "Next page",
    pager: "Pages",
  },
  de: {
    tone: {
      info: "Hinweis",
      ok: "Erledigt",
      warning: "Vorsicht",
      danger: "Problem",
      neutral: "",
    },
    undo: "Rückgängig",
    sortedBy: (order) => `Sortiert: ${order}. Klick für die nächste Reihenfolge.`,
    more: "Mehr",
    notices: (count) => (count === 1 ? "1 Ding braucht dich" : `${count} Dinge brauchen dich`),
    moreActions: "Weitere Aktionen",
    showMore: (left) => `${left} weitere zeigen`,
    showFewer: "Weniger zeigen",
    range: (from, to, total) => `${from}–${to} von ${total}`,
    previousPage: "Vorherige Seite",
    nextPage: "Nächste Seite",
    pager: "Seiten",
  },
};
