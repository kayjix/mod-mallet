// The spots of the collisions as the worklist's items (ADR 0040).

import { useMemo } from "react";
import { useSession } from "./Actions";
import { isCollision } from "./arrange";
import { type Group, type Item, passagesOf, regionOf, sidesOf, workKind } from "./collisions-model";
import type { RenderedReport } from "./generated/rendered-report";
import { spotPosition, worldOrCell } from "./map-places";
import { usePassageTitle } from "./passages";
import { type Pair, pairsOf, spotKey } from "./patch";
import { pluginName } from "./plugin-names";
import { passageKey, spotsInPassages } from "./review-clusters";

/** The spots of all collisions not set aside that name their objects. */
export function useItems(report: RenderedReport): Item[] {
  const { t, ignored } = useSession();
  const passageTitle = usePassageTitle();
  return useMemo(() => {
    const pairs = new Map(pairsOf(report, ignored).map((pair) => [pair.id, pair]));
    // The findings of each pair of mods, whatever kind of collision.
    const modsKey = (pair: Pair) =>
      pair.sides
        .map((side) => side.plugin.toLowerCase())
        .sort()
        .join("|");
    const byMods = new Map<string, Pair[]>();
    for (const pair of pairs.values()) {
      byMods.set(modsKey(pair), [...(byMods.get(modsKey(pair)) ?? []), pair]);
    }
    const collisions = new Set(
      report.findings
        .filter((rendered) => isCollision(rendered) && !ignored.has(rendered.finding.id))
        .map((rendered) => rendered.finding.id),
    );
    const headlines = new Map(
      report.findings.map((rendered) => [rendered.finding.id, rendered.headline]),
    );
    const worlds = new Map(report.map.worlds.map((world) => [world.name, world]));
    // A spot is named by its objects; the same objects twice are one spot.
    const seen = new Set<string>();
    const keyed = report.map.spots.flatMap((spot) => {
      const key = spotKey(spot);
      if (key === null || seen.has(key) || !collisions.has(spot.finding)) {
        return [];
      }
      seen.add(key);
      return [{ key, spot }];
    });
    // A spot in a passage the scan found (ADR 0072) belongs to it; others
    // to their neighbours close by.
    const inPassages = new Map<string, string>();
    for (const [passage, members] of spotsInPassages(keyed, report.map.passages ?? [])) {
      for (const member of members) {
        inPassages.set(member.key, passage);
      }
    }
    const passages = passagesOf(keyed.filter(({ key }) => !inPassages.has(key)));
    const scanned = new Map(
      (report.map.passages ?? []).map((passage) => [passageKey(passage), passage]),
    );
    return keyed.map(({ key, spot }) => {
      const pair = pairs.get(spot.finding) ?? null;
      const region = regionOf(
        t,
        worlds,
        spot.location.type === "interior"
          ? { interior: true, place: spot.location.cell, position: null }
          : { interior: false, place: spot.location.world, position: spotPosition(spot) },
      );
      const plugins = pair?.sides.map((side) => side.plugin) ?? [];
      const mods = pair === null ? spot.finding : modsKey(pair);
      return {
        key,
        spot,
        kind: workKind(spot),
        pairs: pair === null ? [] : (byMods.get(mods) ?? [pair]),
        sides: sidesOf(spot.parts ?? []),
        region,
        mods: {
          key: mods,
          label:
            plugins.length === 2
              ? `${plugins[0]} · ${plugins[1]}`
              : (headlines.get(spot.finding) ?? spot.finding),
          aside: null,
        },
        passage: inPassages.get(key) ?? passages.get(key) ?? key,
        passageGroup: ((): Group => {
          const at = inPassages.get(key);
          const passage = at === undefined ? undefined : scanned.get(at);
          return at === undefined || passage === undefined
            ? region
            : {
                key: at,
                label: passageTitle(passage, report.map.worlds),
                aside: `${pluginName(passage.plugins[0])} ⟷ ${pluginName(passage.plugins[1])}`,
                passage: at,
              };
        })(),
        text: [
          region.label,
          region.aside ?? "",
          worldOrCell(spot.location),
          ...(spot.parts ?? []).flatMap((part) => [part.name, part.plugin]),
        ]
          .join(" ")
          .toLowerCase(),
      };
    });
  }, [report, ignored, t, passageTitle]);
}
