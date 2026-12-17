// Where other parts of the app plug into Step by step's automatic mode
// (ADR 0116), so that it calls the same function their buttons call and
// never a rule set of its own.
//
// - `repairPaths`: the Paths page's "repair all safe" for paths between
//   mods and the generated paths rated good (`repairAllSafeAndGood` of
//   `navmesh-automation.ts`, which calls `repairAllSafe` of
//   `path-repairs.ts`). Without it the run would repair only what every
//   patch repairs by itself (the paths over what it hides) and list the
//   paths between mods for the Paths page.
// - `gameVersion`: which objects of the game a passage brings back when
//   one side is kept, without asking. The default is `safeGameVersion`:
//   where the kept mod stands on a game object the other mod swapped for
//   another base object, the game object comes back. Everything beyond it
//   is a question of Automatic's start (`automatic-questions.ts`).

import type { Api } from "./api";
import { type GameVersionRestore, safeGameVersion } from "./game-version.ts";
import type { MapPassage, RenderedReport } from "./generated/rendered-report";
import { repairAllSafeAndGood } from "./navmesh-automation.ts";
import type { PatchChoices } from "./patch";

/** What a repair of paths between mods did: the choices with the safe repairs kept, and those repairs. */
export interface PathsRepaired {
  /** The choices with the repairs kept as `pathfix:` decisions. */
  choices: PatchChoices;
  /** The repairs kept, one per place. */
  kept: readonly unknown[];
}

/** The hooks; each is absent until the part that owns it sets it. */
export const automaticHooks: {
  repairPaths?: (
    api: Api,
    report: RenderedReport,
    choices: PatchChoices,
    ignored?: ReadonlySet<string>,
  ) => Promise<PathsRepaired>;
  gameVersion?: (passage: MapPassage, kept: 0 | 1) => GameVersionRestore[];
} = { repairPaths: repairAllSafeAndGood, gameVersion: safeGameVersion };
