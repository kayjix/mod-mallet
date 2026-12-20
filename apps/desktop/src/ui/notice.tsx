// The one component for what a page says about itself (ADR 0121). A notice
// is a row, not a banner: it sits as one compact line at the head of what it
// is about, with its tone's sign. The tones differ by form, not only by
// colour: info and ok are one quiet line with a small sign and no box,
// warning is a box with an amber edge, danger a red box that is kept for
// "the game crashes" and "the patch does not work". One sentence in player
// words, at most one button; names and numbers go into `details`, behind
// an (i). It has three forms: the block (a sign and
// its text, the default), the row (the text and its buttons on one line) and
// the folded one (`summary`: one line that opens to the rest). In a card
// that keeps its height (`badge`) it is a small badge that opens or shows
// what it is about, unless the page shows its notes in full. Several are
// gathered by a `NoticeGroup` into "2 notices".

import { createContext, type ReactNode, useContext, useState } from "react";
import { useSession } from "../Actions";
import { InfoTip } from "../info-tip";
import { spotNotesTexts } from "../spot-notes-texts";
import { DisclosureMark } from "./disclosure";
import { ChevronIcon, ToneIcon } from "./icons";
import { type Tone, uiTexts } from "./ui-texts";

import "../spot-notes.css";

/** Whether the notices of a card are shown in full; badges where false. */
export const NotesInFull = createContext(true);

/** Whether the notices around are shown in full. */
export function useNotesInFull(): boolean {
  return useContext(NotesInFull);
}

/** What a notice shows instead of itself where the card is short of room. */
export interface NoticeBadge {
  /** The one short line on the badge. */
  summary: string;
  /** The notice in plain words, for the badge's tooltip. */
  hint: string;
  /** A sign for the badge; a dot of the tone where none is given. */
  icon?: ReactNode;
  /**
   * Shows what the notice is about in the 3D view, such as the ways that
   * change: the badge then switches that on and off instead of opening.
   */
  onShow?: () => void;
  /** Whether that is shown. */
  shown?: boolean;
}

/**
 * Something the page says about itself, with the sign of its tone: a hint
 * (info), something done (ok), something to be careful about (warning) or
 * a problem (danger). A `role` of status or alert makes a screen reader say
 * it when it appears; alertdialog asks something. With a `summary` it is
 * one line that opens to the rest; with a `badge` it is a badge where the
 * notices are not shown in full.
 */
export function Notice({
  tone = "info",
  role = "note",
  row = false,
  summary,
  badge,
  actions,
  details,
  className,
  children,
}: {
  tone?: Tone;
  role?: "note" | "status" | "alert" | "alertdialog";
  /** One line with its buttons beside it, where room is short. */
  row?: boolean;
  /** The one line shown while closed; the children are what opens below it. */
  summary?: ReactNode;
  /** The badge it shrinks to where the card keeps its height. */
  badge?: NoticeBadge;
  /** Buttons that do something about it, below the text. */
  actions?: ReactNode;
  /** Names and numbers the sentence leaves out, in a tooltip behind an (i). */
  details?: string;
  className?: string;
  children: ReactNode;
}) {
  const { lang } = useSession();
  const full = useNotesInFull();
  const [open, setOpen] = useState(false);
  if (badge !== undefined) {
    if (full) {
      return <>{children}</>;
    }
    const t = spotNotesTexts[lang];
    const shows = badge.onShow !== undefined;
    return (
      <>
        <button
          type="button"
          className="note-badge"
          data-tone={tone}
          aria-pressed={shows ? badge.shown : undefined}
          aria-expanded={shows ? undefined : open}
          title={`${badge.hint}\n${shows ? t.showHint : t.openHint}`}
          onClick={shows ? badge.onShow : () => setOpen(!open)}
        >
          {badge.icon ?? <span className="note-dot" aria-hidden="true" />}
          <span className="note-summary">{badge.summary}</span>
        </button>
        {!shows && open && <div className="note-open">{children}</div>}
      </>
    );
  }
  const said = uiTexts[lang].tone[tone];
  const own = className === undefined ? "note" : `note ${className}`;
  if (summary !== undefined) {
    return (
      <details className={own} data-tone={tone} data-opens="" role={role}>
        <summary className="note-summary-line">
          <ToneIcon tone={tone} />
          {said !== "" && <span className="visually-hidden">{said}: </span>}
          <span className="note-summary-text">{summary}</span>
          <span className="note-more" title={uiTexts[lang].more}>
            <ChevronIcon />
          </span>
        </summary>
        <div className="note-body">
          {children}
          {details !== undefined && <InfoTip text={details} />}
          {actions && <div className="note-actions">{actions}</div>}
        </div>
      </details>
    );
  }
  return (
    <div className={own} data-tone={tone} data-compact={row ? "" : undefined} role={role}>
      <ToneIcon tone={tone} />
      <div className="note-body">
        {said !== "" && <span className="visually-hidden">{said}: </span>}
        {details === undefined ? (
          <>
            {children}
            {actions && <div className="note-actions">{actions}</div>}
          </>
        ) : (
          <div className="note-text">
            {children}
            <InfoTip text={details} />
            {actions && <div className="note-actions">{actions}</div>}
          </div>
        )}
      </div>
    </div>
  );
}

/** The notices of one card: a row of badges, or the notices in full one below the other. */
export function NoticeRow({ children }: { children: ReactNode }) {
  const full = useNotesInFull();
  return (
    <div className="note-row" data-full={full || undefined}>
      {children}
    </div>
  );
}

/**
 * Notices gathered into one line, "2 notices", that opens to them. One
 * notice alone is shown as it is. The group starts closed unless the caller sets
 * `startOpen`, as it does where one notice is a warning or a problem.
 */
export function NoticeGroup({
  count,
  startOpen = false,
  children,
}: {
  /** How many notices are inside. */
  count: number;
  startOpen?: boolean;
  children: ReactNode;
}) {
  const { lang } = useSession();
  const [open, setOpen] = useState(startOpen);
  if (count <= 1) {
    return <>{children}</>;
  }
  return (
    <div className="notice-group">
      <button
        type="button"
        className="notice-group-head"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <DisclosureMark open={open} />
        {uiTexts[lang].notices(count)}
      </button>
      {open && <div className="notice-group-body">{children}</div>}
    </div>
  );
}
