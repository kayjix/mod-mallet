import {
  Blocks,
  Brush,
  Copy,
  Download,
  Files,
  Footprints,
  Layers,
  PackageX,
  Skull,
  Unplug,
  Waypoints,
  Wrench,
} from "lucide-react";
import type { Tile, TileKind } from "./overview-tiles";
import { useTileTexts } from "./overview-tiles-texts";
import { Icon, type LucideIcon } from "./ui/icon";

const ICONS: Record<TileKind, LucideIcon> = {
  walking: Footprints,
  unpathed: Waypoints,
  stacked: Layers,
  places: Copy,
  unwritten: Download,
  files: Files,
  leftovers: Brush,
  versions: Unplug,
  crashes: Skull,
  missing: PackageX,
  models: Blocks,
  mods: Wrench,
  other: Wrench,
};

/** Points as the tiles show them: whole, with the minus of what is taken off. */
const taken = (points: number): string =>
  Math.round(points) <= 0 ? "0" : `−${Math.round(points)}`;

/**
 * The tiles of what lowers the score, two to a row: a name, what it costs
 * now and what Mod Mallet can bring it down to, and the two ways on.
 */
export function TileGrid({
  tiles,
  onFixNow,
  onFixYourself,
}: {
  tiles: Tile[];
  onFixNow: (tile: Tile) => void;
  onFixYourself: (tile: Tile) => void;
}) {
  const t = useTileTexts();
  return (
    <ul className="home-tiles">
      {tiles.map((tile) => {
        const fixable = tile.scope !== null;
        const name = t.name[tile.kind];
        return (
          <li key={tile.kind} className="home-tile" data-fixable={fixable} data-kind={tile.kind}>
            <div
              className="home-tile-head"
              title={tile.title !== "" ? tile.title : (t.sentence[tile.kind] ?? name)}
            >
              <Icon of={ICONS[tile.kind]} size={20} />
              <strong className="home-tile-name">{name}</strong>
            </div>
            <div className="home-tile-cost">
              <span
                className="home-tile-points"
                title={t.costHint(
                  Math.round(tile.points.now),
                  Math.round(tile.points.after),
                  fixable,
                )}
              >
                <span className="home-tile-now">{taken(tile.points.now)}</span>
                {fixable && (
                  <>
                    <span className="home-tile-arrow" aria-hidden="true">
                      →
                    </span>
                    <span className="home-tile-after">{taken(tile.points.after)}</span>
                  </>
                )}
              </span>
              <span
                className="home-tile-count"
                title={t.countHint(tile.count.now, tile.count.after)}
              >
                {fixable ? `${tile.count.now} → ${tile.count.after}` : tile.count.now}
              </span>
            </div>
            <div className="home-tile-actions">
              {fixable && (
                <button
                  type="button"
                  className="small home-tile-now-button"
                  title={t.fixNowHint}
                  onClick={() => onFixNow(tile)}
                >
                  {t.fixNow}
                </button>
              )}
              <button
                type="button"
                className="small quiet"
                title={t.fixYourselfHint}
                onClick={() => onFixYourself(tile)}
              >
                {t.fixYourself}
              </button>
            </div>
          </li>
        );
      })}
    </ul>
  );
}
