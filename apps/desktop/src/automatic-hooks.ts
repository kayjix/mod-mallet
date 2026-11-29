// Where other parts of the app plug into Step by step's automatic mode
// (ADR 0116), so that it calls the same function their buttons call and
// never a rule set of its own.
//
// - `repairPaths`: the Paths page's "repair all safe" for paths between
//   mods: `repairAllSafe` of `path-repairs.ts` (session paths-auto, branch
//   claude/paths-auto-47880c), which has exactly this signature. Once both
//   branches are merged, `automaticHooks.repairPaths = repairAllSafe;` (or
//   a direct call in `automatic-run.tsx`) wires it. Until then the run
//   repairs only what every patch repairs by itself (the paths over what it
//   hides) and lists the paths between mods for the Paths page.
// - `gameVersion`: whether a place may be decided for "the game's version"
//   of a passage. Automatic mode never chooses that on its own unless the
//   part that offers the choice defines a safe default here.

import type { Api } from "./api";
import type { RenderedReport } from "./generated/rendered-report";
import type { PatchChoices } from "./patch";
import type { Cluster } from "./review-clusters";

/** What a repair of paths between mods did: the choices with the safe repairs kept, and those repairs. */
export interface PathsRepaired {
  /** The choices with the repairs kept as `pathfix:` decisions. */
  choices: PatchChoices;
  /** The repairs kept, one per place. */
  kept: readonly unknown[];
}

/** The hooks; each is absent until the part that owns it sets it. */
export const automaticHooks: {
  repairPaths?: (api: Api, report: RenderedReport, choices: PatchChoices) => Promise<PathsRepaired>;
  gameVersion?: (cluster: Cluster) => boolean;
} = {};
