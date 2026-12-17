// The tiles on the left of the patch page (package 14): what is in the
// patch, one line each with its count; the chosen one shows its list on
// the right. They work as tabs, with the arrow keys.

import { type KeyboardEvent, useRef } from "react";
import type { TileId, TileSpec } from "./patch-tiles";

export function PatchTiles({
  tiles,
  value,
  labels,
  label,
  panelId,
  warning,
  onChange,
}: {
  tiles: TileSpec[];
  value: TileId;
  labels: Record<TileId, string>;
  /** What the tiles choose between, for a screen reader. */
  label: string;
  /** The element the tiles switch. */
  panelId: string;
  /** A tile whose count is something to be careful about. */
  warning: TileId | null;
  onChange: (next: TileId) => void;
}) {
  const board = useRef<HTMLDivElement>(null);
  const move = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    const last = tiles.length - 1;
    const next =
      event.key === "ArrowDown"
        ? Math.min(last, index + 1)
        : event.key === "ArrowUp"
          ? Math.max(0, index - 1)
          : event.key === "Home"
            ? 0
            : event.key === "End"
              ? last
              : null;
    const tile = next === null ? undefined : tiles[next];
    if (next === null || tile === undefined) {
      return;
    }
    event.preventDefault();
    onChange(tile.id);
    board.current?.querySelectorAll<HTMLButtonElement>("[role=tab]")[next]?.focus();
  };
  return (
    <div
      ref={board}
      className="patch-tiles"
      role="tablist"
      aria-orientation="vertical"
      aria-label={label}
    >
      {tiles.map((tile, index) => (
        <button
          type="button"
          key={tile.id}
          role="tab"
          aria-selected={tile.id === value}
          aria-controls={panelId}
          tabIndex={tile.id === value ? 0 : -1}
          className="patch-tile"
          data-tone={tile.id === warning ? "warning" : undefined}
          onClick={() => onChange(tile.id)}
          onKeyDown={(event) => move(event, index)}
        >
          <span className="patch-tile-label">{labels[tile.id]}</span>
          <span className="patch-tile-count">{tile.count}</span>
        </button>
      ))}
    </div>
  );
}
