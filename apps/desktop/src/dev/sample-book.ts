// The sample's first patch, so that the marks of the check list for the game
// can be seen in the sample data: places are synthetic.

import type { PatchBook } from "../generated/patch-book";

/** A day (Unix milliseconds) shortly before the sample's scan. */
const DAY = 1794609181000;

/** The choice that repairs the paths of one of the sample's meshes. */
function repairOf(navmesh: string, location: object): string {
  return JSON.stringify({ navmesh, loser: "Patch Hub.esp", location });
}

/**
 * The sample's first patch: the overlapping collision of Old Town and Texture
 * Pack decided as a whole, two paths repaired, and results of the check list
 * for the game: places found fine, places not fine, the others not yet
 * checked, so that every mark shows somewhere in the sample.
 */
export function sampleBookOf(): PatchBook {
  return {
    patches: [
      {
        id: "sample-patch",
        name: "Mod Mallet Patch",
        decisions: {
          "objects.overlapping:Old Town+Texture Pack": "Texture Pack.esp",
          "objects.duplicated:Old Town+Water Mod": "Water Mod.esp",
          "pathfix:skyrim.esm:00a1b3": repairOf("skyrim.esm:00a1b3", {
            type: "exterior",
            world: "Tamriel",
            x: 6,
            y: 1,
          }),
          "pathfix:skyrim.esm:00a1b4": repairOf("skyrim.esm:00a1b4", {
            type: "interior",
            cell: "OldTownInn",
          }),
        },
        unticked: [],
        checks: {
          "Tamriel|4,2": { at: DAY, fine: true, changes: "hidden:1,pathsRepaired:1" },
          "Tamriel|6,1": { at: DAY, fine: true, changes: "hidden:2,pathsRepaired:2" },
          "cell:SolitudeBluePalace": {
            at: DAY + 3_600_000,
            fine: true,
            changes: "hidden:1,pathsRepaired:1",
          },
          "cell:RiftenRatway01": {
            at: DAY + 7_200_000,
            fine: false,
            changes: "hidden:1,pathsRepaired:1",
            note: "The shelf is gone.",
          },
          "cell:OldTownInn": {
            at: DAY + 7_200_000,
            fine: false,
            changes: "hidden:1,pathsRepaired:2",
            note: "The bed cannot be reached.",
          },
        },
      },
    ],
    active: "sample-patch",
    pins: [],
  };
}
