// The pieces the card of an object picked in a 3D view is made of (ADR 0105):
// a head with the name and the object's number in a corner, and short lines
// with a sign whose longer explanation is behind a small ⓘ, so the card
// stays small and nothing is cut away for good.

import { ClipboardList, X } from "lucide-react";
import { objectHex } from "./plugin-names";
import { IconButton } from "./ui/controls";
import "./object-card.css";
import { type ReactNode, useId, useState } from "react";
import { useDecisions, useSession } from "./Actions";
import type { AreaObject } from "./generated/area-objects";
import type { Lang } from "./i18n";
import { matchKey } from "./patch";
import type { PlaceRef } from "./place-file";
import { placeFileTexts } from "./place-file-texts";
import { useRestoreTexts } from "./restore-texts";
import { restoresOf } from "./restores";
import { ToneIcon } from "./ui/icons";

const LABELS: Record<Lang, { more: string; less: string; close: string }> = {
  en: { more: "Show more", less: "Show less", close: "Close" },
  de: { more: "Mehr zeigen", less: "Weniger zeigen", close: "Schließen" },
};

/** The ⓘ that opens the longer text of a line. */
export function MoreButton({
  open,
  onToggle,
  controls,
}: {
  open: boolean;
  onToggle: () => void;
  /** The id of what it opens. */
  controls: string;
}) {
  const { lang } = useSession();
  const label = open ? LABELS[lang].less : LABELS[lang].more;
  return (
    <button
      type="button"
      className="card-more"
      aria-expanded={open}
      aria-controls={controls}
      title={label}
      aria-label={label}
      onClick={onToggle}
    >
      i
    </button>
  );
}

/** How a line reads at a glance: the sign it gets. */
export type LineTone = "info" | "warning" | "ok" | "danger" | "neutral";

/**
 * One short line with a sign. With `more`, a ⓘ at its end opens the longer
 * text below it; a warning keeps its triangle and its short line either way.
 */
export function CardLine({
  tone = "info",
  icon,
  children,
  more,
  title,
  state,
}: {
  tone?: LineTone;
  /** A sign of its own, instead of the tone's. */
  icon?: ReactNode;
  children: ReactNode;
  /** The longer text, behind the ⓘ. */
  more?: ReactNode;
  /** The line's tooltip. */
  title?: string;
  /** What it says, for the colour of its words (reach: reached, cut-off …). */
  state?: string;
}) {
  const [open, setOpen] = useState(false);
  const id = useId();
  return (
    <div className="card-line" data-tone={tone} data-state={state}>
      <p className="card-line-main" title={title}>
        <span className="card-line-sign">{icon ?? <ToneIcon tone={tone} />}</span>
        <span className="card-line-text">{children}</span>
        {more !== undefined && (
          <MoreButton open={open} onToggle={() => setOpen(!open)} controls={id} />
        )}
      </p>
      {more !== undefined && open && (
        <div className="card-line-more" id={id}>
          {more}
        </div>
      )}
    </div>
  );
}

/** The model path of an object cut to its file name, for a title. */
export const modelFile = (model: string) => model.split("/").pop() ?? model;

/**
 * The head of an object's card: its name, its number in the plugin as a
 * small ID in the corner, the plugin it comes from, and a ⓘ with the rest
 * (who placed it, its model).
 */
export function ObjectCardHead({
  object,
  onClose,
  at,
}: {
  object: AreaObject;
  onClose: () => void;
  /** The place the object stands at: a button opens its place file. */
  at?: PlaceRef;
}) {
  const { t, lang, openPlace } = useSession();
  const back = useRestoreTexts();
  const { decisions } = useDecisions();
  // The version of the object a decision takes back is the one drawn, so the origin names it.
  const takenBack = restoresOf(decisions.choices).get(matchKey(object.id))?.restore ?? null;
  const [open, setOpen] = useState(false);
  const id = useId();
  const number = objectHex(object.id);
  const placedBy = object.id.plugin.toLowerCase() !== object.plugin.toLowerCase();
  return (
    <>
      <div className="relief-object-head">
        <strong className="object-name" title={object.name ?? object.model}>
          {object.name ?? modelFile(object.model)}
        </strong>
        <code className="object-number" title={t.mapObjectId}>
          {number}
        </code>
        {at !== undefined && openPlace !== undefined && (
          <IconButton
            icon={ClipboardList}
            label={placeFileTexts[lang].openFile}
            onClick={() => openPlace(at)}
          />
        )}
        <IconButton icon={X} label={t.viewerClose} onClick={onClose} />
      </div>
      <p className="object-plugin">
        <span className="object-plugin-name" title={`${t.mapObjectFrom}: ${object.plugin}`}>
          {object.plugin}
        </span>
        <MoreButton open={open} onToggle={() => setOpen(!open)} controls={id} />
      </p>
      {takenBack !== null && (
        <CardLine>{back.versionTakenBack(takenBack.from, takenBack.by)}</CardLine>
      )}
      {object.game != null && (
        <CardLine
          more={
            <p>
              {t.mapObjectGameHow(
                object.game.swapped,
                object.game.moved,
                object.game.model == null ? null : modelFile(object.game.model),
              )}
            </p>
          }
        >
          {t.mapObjectGameChanged(object.plugin)}
        </CardLine>
      )}
      {open && (
        <div className="card-line-more" id={id}>
          <dl className="object-facts">
            <dt>{t.mapObjectFrom}</dt>
            <dd>{object.plugin}</dd>
            {placedBy && (
              <>
                <dt>{t.mapObjectPlacedBy}</dt>
                <dd>{object.id.plugin}</dd>
              </>
            )}
            {object.model !== "" && (
              <>
                <dt>{t.mapObjectModel}</dt>
                <dd>
                  <code>{object.model}</code>
                </dd>
              </>
            )}
          </dl>
        </div>
      )}
    </>
  );
}
