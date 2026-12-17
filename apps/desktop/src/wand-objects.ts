// What the magic wand of a mod's column takes at a spot (ADR 0103), apart from
// the page so that it can be tested.

import type { AreaObject, AreaObjects } from "./generated/area-objects";
import type { ObjectRef, SpotPart } from "./generated/rendered-report";
import { matchKey } from "./patch.ts";
import { takenWith } from "./wand-parts.ts";

/** One plugin's objects at a spot. */
export interface WandSide {
  plugin: string;
  parts: readonly Pick<SpotPart, "object">[];
}

/** What a view's layer can say about the wand: the chain from an object at a level. */
export interface WandLayer {
  wand(object: AreaObject, level: number): AreaObject[];
}

/** What the wand takes of a side: what nothing ties, and what the flags tie. */
export interface WandTaken {
  free: ObjectRef[];
  tied: ObjectRef[];
}

/**
 * For each side of a spot (by its plugin in lower case), what the magic
 * wand at `level` takes from the side's parts in the view (ADR 0103),
 * split into those nothing ties (`free`) and those whose flags tie them
 * (`tied`), which ADR 0046 may still let go; null while the view does not
 * hold the side's parts.
 */
export function objectsWithWand(
  sides: readonly WandSide[],
  area: Pick<AreaObjects, "objects"> | null,
  layer: WandLayer | null,
  level: number,
): Map<string, WandTaken | null> {
  const found = new Map<string, WandTaken | null>();
  for (const side of sides) {
    // A mod's wand takes that mod's objects only: what the chain reaches of
    // the other mod's, or of the game's, stays where it is.
    const own = side.plugin.toLowerCase();
    const taken = takenWith(
      side.parts.map((part) => matchKey(part.object)),
      area?.objects ?? [],
      (object) =>
        (layer?.wand(object, level) ?? [object]).filter(
          (reached) => reached.id.plugin.toLowerCase() === own,
        ),
      (object) => matchKey(object.id),
    );
    found.set(
      side.plugin.toLowerCase(),
      taken === null
        ? null
        : {
            free: taken.filter((object) => object.anchored !== true).map((object) => object.id),
            tied: taken.filter((object) => object.anchored === true).map((object) => object.id),
          },
    );
  }
  return found;
}
