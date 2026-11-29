// Keeping an installed patch working (ADR 0116): its plugins load after
// every other plugin, and it is written again when the setup it was
// written against changed. Pure, so that a script can test it; the patch
// page and Step by step show what it finds and offer the buttons.

import { archiveWord } from "./book.ts";
import type { BookPatch, PatchWritten } from "./generated/patch-book";
import type { Action, LoadedPlugin, RenderedReport } from "./generated/rendered-report";
import { installedName } from "./patch-names.ts";

/** The ends of the names of the plugins Mod Mallet writes for a patch (`is_own_plugin`). */
const OWN_ENDS = [" - mod mallet moves.esp", " - mod mallet paths.esp"];

/** Whether a plugin is one Mod Mallet wrote for a patch. */
export function isOwnPlugin(plugin: string): boolean {
  const lower = plugin.toLowerCase();
  return OWN_ENDS.some((end) => lower.endsWith(end));
}

/** The plugins an installed patch brings, as the load order has them. */
export function patchPlugins(report: RenderedReport, patch: BookPatch): LoadedPlugin[] {
  const word = archiveWord(installedName(report, patch)).toLowerCase();
  return (report.loadOrder ?? []).filter(
    (plugin) => isOwnPlugin(plugin.name) && plugin.name.toLowerCase().startsWith(`${word} - `),
  );
}

/**
 * The plugins switched on that load after the patch's own and could undo
 * what they carry: every one after the first of them, but Mod Mallet's
 * own and those a tool made from the whole load order (they stay later).
 */
export function loadedAfter(report: RenderedReport, patch: BookPatch): string[] {
  const order = report.loadOrder ?? [];
  const own = new Set(patchPlugins(report, patch).map((plugin) => plugin.name.toLowerCase()));
  const first = order.findIndex((plugin) => own.has(plugin.name.toLowerCase()));
  if (first < 0) {
    return [];
  }
  return order
    .slice(first + 1)
    .filter((plugin) => !isOwnPlugin(plugin.name) && plugin.generatedBy == null)
    .map((plugin) => plugin.name);
}

/** The request that keeps the patch's plugins last, or null where none is needed. */
export function loadLastAction(report: RenderedReport, patch: BookPatch): Action | null {
  const plugins = patchPlugins(report, patch).map((plugin) => plugin.name);
  if (plugins.length === 0 || loadedAfter(report, patch).length === 0) {
    return null;
  }
  const except = (report.loadOrder ?? [])
    .filter((plugin) => plugin.generatedBy != null)
    .map((plugin) => plugin.name);
  return { type: "load-last", plugins, except };
}

/** The request that takes keeping the patch's plugins last back. */
export function stopLoadLastAction(plugins: string[]): Action | null {
  return plugins.length === 0 ? null : { type: "stop-load-last", plugins };
}

/**
 * What a patch is written against now: the plugins switched on, without
 * Mod Mallet's own, the mods it is about with their versions, and whether
 * it brings plugins of its own.
 */
export function writtenAgainst(
  report: RenderedReport,
  mods: readonly string[],
  plugins: boolean,
  now: number,
): PatchWritten {
  const versions = new Map(
    report.mods.map((info) => [info.mod.name.toLowerCase(), info.version ?? null]),
  );
  return {
    at: Math.floor(now / 1000),
    loadOrder: (report.loadOrder ?? [])
      .map((plugin) => plugin.name)
      .filter((name) => !isOwnPlugin(name)),
    // A mod that is not installed has nothing to change since.
    mods: [...new Set(mods)]
      .filter((name) => versions.has(name.toLowerCase()))
      .map((name) => ({ name, version: versions.get(name.toLowerCase()) ?? null })),
    plugins,
  };
}

/** Why a patch should be written again, where it should. */
export interface Stale {
  /** Plugins switched on since it was written (only where it brings plugins). */
  added: string[];
  /** Plugins no longer switched on. */
  removed: string[];
  /** Plugins that load in another order relative to each other. */
  moved: string[];
  /** Mods it is about whose version changed, or that are gone. */
  mods: { name: string; was: string | null; now: string | null }[];
}

/** The plugins that load in another order: those whose place among the ones both lists hold changed. */
function reordered(was: string[], now: string[]): string[] {
  const kept = new Set(now.map((name) => name.toLowerCase()));
  const before = was.filter((name) => kept.has(name.toLowerCase()));
  const had = new Set(before.map((name) => name.toLowerCase()));
  const after = now.filter((name) => had.has(name.toLowerCase()));
  // The longest run kept in order stays; the rest moved.
  const at = new Map(before.map((name, index) => [name.toLowerCase(), index]));
  const positions = after.map((name) => at.get(name.toLowerCase()) ?? 0);
  const keep = longestRising(positions);
  return after.filter((_, index) => !keep.has(index));
}

/** The indices of a longest strictly rising run of `values` (patience sorting). */
function longestRising(values: number[]): Set<number> {
  const tails: number[] = [];
  const previous: number[] = [];
  for (const [index, value] of values.entries()) {
    let low = 0;
    let high = tails.length;
    while (low < high) {
      const middle = (low + high) >> 1;
      if ((values[tails[middle] ?? 0] ?? 0) < value) {
        low = middle + 1;
      } else {
        high = middle;
      }
    }
    previous[index] = low > 0 ? (tails[low - 1] ?? -1) : -1;
    tails[low] = index;
  }
  const kept = new Set<number>();
  let at = tails[tails.length - 1] ?? -1;
  while (at >= 0) {
    kept.add(at);
    at = previous[at] ?? -1;
  }
  return kept;
}

/**
 * Whether the setup changed since the patch was written in a way that
 * matters: for a patch with plugins of its own, any change of the plugins
 * switched on or their order (its plugins copy the winning versions as they
 * were); for every patch, a mod it is about updated or gone. Null where
 * nothing changed, or where it is not known what it was written against.
 */
export function staleness(report: RenderedReport, patch: BookPatch): Stale | null {
  const written = patch.written;
  if (written == null) {
    return null;
  }
  const now = (report.loadOrder ?? [])
    .map((plugin) => plugin.name)
    .filter((name) => !isOwnPlugin(name));
  const nowSet = new Set(now.map((name) => name.toLowerCase()));
  const wasList = written.loadOrder ?? [];
  const wasSet = new Set(wasList.map((name) => name.toLowerCase()));
  const plugins = written.plugins === true;
  const added = plugins ? now.filter((name) => !wasSet.has(name.toLowerCase())) : [];
  const removed = plugins ? wasList.filter((name) => !nowSet.has(name.toLowerCase())) : [];
  const moved = plugins ? reordered(wasList, now) : [];
  const installed = new Map(report.mods.map((info) => [info.mod.name.toLowerCase(), info]));
  const mods = (written.mods ?? []).flatMap((mod) => {
    const info = installed.get(mod.name.toLowerCase());
    const was = mod.version ?? null;
    const current = info === undefined ? null : (info.version ?? null);
    return info === undefined || current !== was ? [{ name: mod.name, was, now: current }] : [];
  });
  return added.length + removed.length + moved.length + mods.length === 0
    ? null
    : { added, removed, moved, mods };
}
