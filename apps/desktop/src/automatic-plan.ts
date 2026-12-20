// What Step by step's automatic mode may take on its own (ADR 0116, the
// analysis' §2.2): only what is certain or follows from something the user
// already did, can be switched back in Vortex, and needs no taste. Every
// other finding is left for the user, with why. Pure, so that a script can
// test it; `automatic-run.ts` carries it out through the same functions the
// buttons use.

import { stepOf } from "./arrange.ts";
import type { Action, ModDuel, RenderedDuel, RenderedFinding } from "./generated/rendered-report";
import type { ViewName } from "./views.ts";

/** The steps of an automatic run, in the order they must run (§2.4). */
export const AUTO_STEPS = [
  "ready",
  "blockers",
  "cleanup",
  "installers",
  "mods",
  "order",
  "files",
  "places",
  "paths",
  "patch",
  "check",
] as const;

export type AutoStep = (typeof AUTO_STEPS)[number];

/**
 * What a run is limited to: everything ("Fix my Skyrim"), or one sort of
 * problem, as a tile on the overview asks for it. A limited run takes only
 * what the same rules take for that sort, and writes the patch where its
 * decisions need it.
 */
export type AutoScope = "all" | "cleanup" | "files" | "places" | "paths" | "patch";

/** The steps a run of `scope` goes through; the others are skipped. */
export function stepsOfScope(scope: AutoScope): ReadonlySet<AutoStep> {
  switch (scope) {
    case "all":
      return new Set(AUTO_STEPS);
    case "cleanup":
      return new Set<AutoStep>(["ready", "cleanup", "check"]);
    case "files":
      return new Set<AutoStep>(["ready", "order", "files", "patch", "check"]);
    case "places":
      return new Set<AutoStep>(["ready", "places", "patch", "check"]);
    case "paths":
      return new Set<AutoStep>(["ready", "paths", "patch", "check"]);
    case "patch":
      return new Set<AutoStep>(["ready", "patch", "check"]);
  }
}

/** The page where what a step left can be dealt with. */
export function viewOfStep(step: AutoStep): ViewName {
  switch (step) {
    case "mods":
      return "mods";
    case "order":
    case "files":
      return "assets";
    case "places":
      return "collisions";
    case "paths":
      return "paths";
    case "patch":
      return "patch";
    default:
      return "overview";
  }
}

/** Why a request is taken without asking. */
export type SafeWhy =
  /** The user switched the mod off; its plugins or files are still in the game. */
  | "switched-off"
  /** The game itself already switched the plugins off. */
  | "game-agrees"
  /** A face's record and its files come from different mods: the record's mod is certain. */
  | "face"
  /** The duel's suggested mod was made for the other: it builds on it. */
  | "built-on"
  /** Every file is a menu text, setting or script that a clear rule gives to one side (package 7.7). */
  | "technical-files"
  /** Every file is the same in both mods: it does not matter who wins (package 7.7). */
  | "identical-files";

/** A request automatic mode hands to the mod manager, with what takes it back. */
export interface PlannedRequest {
  action: Action;
  /** The request that takes it back; null where there is none (a sort). */
  undo: Action | null;
  /** The finding it settles, where it settles one. */
  finding: string | null;
  why: SafeWhy;
}

/** Why something is left for the user. */
export type LeftWhy =
  /** The game or its tools must be updated first (`versions.*`, crashes). */
  | "blocker"
  /** Vortex's installer opens and asks: it needs the user there. */
  | "installer"
  /** About a whole mod: keeping or removing it is the user's call. */
  | "whole-mod"
  /** Switching it off would take several plugins with it. */
  | "several-plugins"
  /** Two doors were to be merged and the merge was refused: the user looks at it. */
  | "merge-refused"
  /** Two mods both make it look good: a matter of taste. */
  | "taste"
  /** Vortex is to be asked, and it cannot be: the link is not running. */
  | "no-link"
  /** Nothing automatic can do about it; the page that shows it says what to do. */
  | "by-page";

/** A finding or duel left for the user. */
export interface LeftItem {
  /** The finding's or duel's identity. */
  id: string;
  /** Its headline, or the duel's two mods. */
  label: string;
  why: LeftWhy;
  /** The step of the run it belongs to. */
  step: AutoStep;
}

/** Finding kinds that block: nothing else is worth much while they stand. */
function isBlocker(kind: string): boolean {
  return (
    kind.startsWith("versions.") ||
    kind.startsWith("crashes.") ||
    kind === "extender.plugin-incompatible"
  );
}

/** Finding kinds settled by an installer of Vortex, which asks the user. */
const INSTALLER_KINDS = new Set([
  "installer.options-now-recommended",
  "installer.options-no-longer-fit",
  "plugins.master-missing",
]);

/** Finding kinds about keeping a whole mod. */
const WHOLE_MOD_KINDS = new Set([
  "mods.collides-widely",
  "mods.mostly-overridden",
  "mods.duplicates-another",
]);

/** Finding kinds that are collisions of placed objects or paths: the places' and paths' steps. */
function isPlaceOrPath(kind: string): boolean {
  return (
    kind.startsWith("objects.") ||
    kind.startsWith("doors.") ||
    kind.startsWith("navmeshes.") ||
    kind === "patch.hides-walkway"
  );
}

/** Finding kinds whose files are decided as duels: the files' step. */
const DUEL_KINDS = new Set([
  "npcs.face-mismatch",
  "meshes.retexture-bypassed",
  "assets.archive-over-archive",
  "assets.loose-over-archive",
]);

/** The request that takes `action` back, where one exists. */
export function undoOf(action: Action): Action | null {
  switch (action.type) {
    case "disable-plugins":
      return { type: "enable-plugins", plugins: action.plugins };
    case "enable-plugins":
      return { type: "disable-plugins", plugins: action.plugins };
    case "disable-mod":
      return { type: "enable-mod", mod: action.mod };
    case "enable-mod":
      return { type: "disable-mod", mod: action.mod };
    case "load-after":
      return { type: "remove-load-after", plugin: action.plugin, after: action.after };
    case "remove-load-after":
      return { type: "load-after", plugin: action.plugin, after: action.after };
    case "load-last":
      return { type: "stop-load-last", plugins: action.plugins };
    case "file-overrides":
      return {
        type: "file-overrides",
        files: action.files,
        leave_out: action.provide ?? [],
        provide: action.leave_out ?? [],
      };
    default:
      // A deployment, a sort, a reinstall: nothing to send back. A patch is
      // switched off by its own mod (`disable-mod`), which the run adds.
      return null;
  }
}

/**
 * The requests of the clean-up (§2.4 step 2) automatic mode takes, and
 * every other open finding outside the places, paths and files, left for
 * the user with why.
 */
export function findingsPlan(
  findings: readonly RenderedFinding[],
  ignored: Set<string>,
): { requests: PlannedRequest[]; left: LeftItem[] } {
  const requests: PlannedRequest[] = [];
  const left: LeftItem[] = [];
  for (const rendered of findings) {
    const { id, kind } = rendered.finding;
    const step = stepOf(rendered, ignored);
    if (step === null || step === "ignored" || step === "notes") {
      continue;
    }
    const actions = rendered.finding.actions ?? [];
    const item = (why: LeftWhy, at: AutoStep): LeftItem => ({
      id,
      label: rendered.headline,
      why,
      step: at,
    });
    if (isBlocker(kind)) {
      left.push(item("blocker", "blockers"));
    } else if (kind === "plugins.switched-off-but-loaded") {
      const action = actions[0];
      if (action?.type === "deploy") {
        requests.push({ action, undo: null, finding: id, why: "switched-off" });
      } else if (action?.type === "disable-plugins" && action.plugins.length === 1) {
        requests.push({ action, undo: undoOf(action), finding: id, why: "switched-off" });
      } else {
        // Switching off several plugins at once takes others with it: the user decides.
        const several = action?.type === "disable-plugins" && action.plugins.length > 1;
        left.push(item(several ? "several-plugins" : "by-page", "cleanup"));
      }
    } else if (kind === "plugins.game-rewrote-load-order") {
      // Make Vortex agree with what the game already does.
      const off = actions.find((action) => action.type === "disable-plugins");
      if (off === undefined) {
        left.push(item("by-page", "cleanup"));
      } else {
        requests.push({ action: off, undo: undoOf(off), finding: id, why: "game-agrees" });
      }
    } else if (INSTALLER_KINDS.has(kind)) {
      left.push(item("installer", "installers"));
    } else if (WHOLE_MOD_KINDS.has(kind)) {
      left.push(item("whole-mod", "mods"));
    } else if (kind === "doors.merge-refused") {
      // A refused merge is no spot: no step counts it, so it is listed here.
      left.push(item("merge-refused", "places"));
    } else if (isPlaceOrPath(kind) || DUEL_KINDS.has(kind)) {
      // The places', paths' and files' steps count these themselves.
    } else {
      left.push(item("by-page", "cleanup"));
    }
  }
  return { requests, left };
}

/** A duel automatic mode decides, the side, and why. */
export interface DuelPick {
  duel: ModDuel;
  side: 0 | 1;
  why: SafeWhy;
}

/**
 * The duels about files automatic mode decides (§2.2): one whose mod was
 * made for the other ("built on"), one about technical files only (menu
 * texts, settings, scripts) that a clear rule gives to one side, and one about faces alone where the
 * scan names the plugin whose record the game uses (its finding's rule
 * loads the face's plugin after it). Duels already decided are passed
 * over; the rest are left, as a matter of taste.
 */
export function duelsPlan(
  duels: readonly RenderedDuel[],
  decided: Record<string, number>,
  findings: ReadonlyMap<string, RenderedFinding>,
): { picks: DuelPick[]; left: LeftItem[] } {
  const picks: DuelPick[] = [];
  const left: LeftItem[] = [];
  for (const { duel } of duels) {
    if (decided[duel.id] !== undefined) {
      continue;
    }
    const suggestion = duel.suggestion;
    if (suggestion?.reason === "built-on" && (suggestion.side === 0 || suggestion.side === 1)) {
      picks.push({ duel, side: suggestion.side, why: "built-on" });
      continue;
    }
    if (
      suggestion?.reason === "technical-files" &&
      (suggestion.side === 0 || suggestion.side === 1)
    ) {
      picks.push({ duel, side: suggestion.side, why: "technical-files" });
      continue;
    }
    const face = faceSide(duel, findings);
    if (face !== null) {
      picks.push({ duel, side: face, why: "face" });
      continue;
    }
    left.push({
      id: duel.id,
      label: `${duel.sides[0].name} ⟷ ${duel.sides[1].name}`,
      why: "taste",
      step: "files",
    });
  }
  return { picks, left };
}

/**
 * The side of a duel about faces only whose plugin the scan's rule lets
 * win: every finding of it says to load the same plugin after the record's
 * winner. Null for any other duel.
 */
function faceSide(duel: ModDuel, findings: ReadonlyMap<string, RenderedFinding>): 0 | 1 | null {
  if (duel.topics.length === 0 || duel.topics.some((topic) => topic.topic !== "faces")) {
    return null;
  }
  const winners = new Set<string>();
  for (const id of duel.findings) {
    const rule = findings.get(id)?.finding.actions?.find((action) => action.type === "load-after");
    if (rule?.type !== "load-after") {
      return null;
    }
    winners.add(rule.plugin.toLowerCase());
  }
  const [winner, ...others] = [...winners];
  if (winner === undefined || others.length > 0) {
    return null;
  }
  const side = duel.sides.findIndex((side) =>
    (side.plugins ?? []).some((plugin) => plugin.toLowerCase() === winner),
  );
  return side === 0 || side === 1 ? side : null;
}
