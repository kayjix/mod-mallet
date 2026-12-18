// The repair's part of the one legend of the page of paths: what the view
// shows (as in the game now, or with the repair), and the entries of what the
// card is about, each of which can be lit like the mods.

import type { PathsBetweenTexts } from "./paths-between-texts";
import { Segmented } from "./ui/kit";
import "./paths-repair.css";

/** The kinds of entry: ringed things lost, paths the repair brings back, takes away, doors. */
export type RepairEntryKind = "lost" | "added" | "removed" | "open";

/** One entry of the legend. */
export interface RepairEntry {
  kind: RepairEntryKind;
  label: string;
}

/** What the view shows: the game as it is now, or with the repair. */
export type RepairView = "game" | "repair";

/** The switch of what the view shows; it stays in sight when the legend is closed. */
export function RepairSwitch({
  view,
  onView,
  t,
}: {
  view: RepairView;
  onView: (view: RepairView) => void;
  t: PathsBetweenTexts;
}) {
  return (
    <Segmented<RepairView>
      small
      className="paths-repair-switch"
      label={t.viewLabel}
      value={view}
      onChange={onView}
      items={[
        { id: "game", label: t.viewGame, hint: t.viewGameHint },
        { id: "repair", label: t.viewRepair, hint: t.viewRepairHint },
      ]}
    />
  );
}

/** The entries of what the card draws, to put into the legend box. */
export function RepairEntries({
  entries,
  pinned,
  onPoint,
  onPin,
  t,
}: {
  entries: RepairEntry[];
  /** The entry a click keeps lit, as the mods' list does. */
  pinned: RepairEntryKind | null;
  /** The entry the pointer or the keyboard is on, lit while it stays there. */
  onPoint: (kind: RepairEntryKind | null) => void;
  onPin: (kind: RepairEntryKind | null) => void;
  t: PathsBetweenTexts;
}) {
  return (
    <div className="paths-repair-legend">
      {entries.length > 0 && (
        <ul className="paths-legend-list" onMouseLeave={() => onPoint(null)}>
          {entries.map((entry) => (
            <li key={`${entry.kind}:${entry.label}`}>
              <button
                type="button"
                className="paths-legend-mod"
                title={t.legendRepairHint}
                aria-pressed={pinned === entry.kind}
                onMouseEnter={() => onPoint(entry.kind)}
                onFocus={() => onPoint(entry.kind)}
                onBlur={() => onPoint(null)}
                onClick={() => onPin(pinned === entry.kind ? null : entry.kind)}
              >
                <span className="paths-swatch" data-style={SWATCH[entry.kind]} aria-hidden="true" />
                <span className="paths-legend-mod-name" title={entry.label}>
                  {entry.label}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

const SWATCH: Record<RepairEntryKind, string> = {
  lost: "lost",
  added: "repaired",
  removed: "takenOut",
  open: "open",
};
