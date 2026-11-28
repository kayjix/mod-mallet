// The names a patch is known by outside Mod Mallet: its archive's, its
// mod's in the mod manager, and the one its installed files carry (ADR
// 0070). A renamed patch keeps the name it is installed under until that
// mod is gone, so that it stays linked to it.

import { archiveWord, freeName, withPatch } from "./book.ts";
import type { BookPatch, PatchBook } from "./generated/patch-book";
import type { ObjectRef, RenderedReport } from "./generated/rendered-report";

/** Where a patch stands in the game. */
export type PatchState = "in-game" | "switched-off" | "not-installed";

/** The mod a patch was installed as, by its archive's name, and whether it is on. */
export function patchMod(
  report: RenderedReport,
  name: string,
): { id: string; source: string; name: string; enabled: boolean } | null {
  const wanted = archiveWord(name).toLowerCase();
  const found = report.mods.find((info) => {
    const names = [info.mod.id, info.mod.name].map((each) =>
      each.toLowerCase().replace(/\.(zip|7z|rar)$/, ""),
    );
    return names.includes(wanted);
  });
  return found === undefined
    ? null
    : {
        id: found.mod.id,
        source: found.mod.source,
        name: found.mod.name,
        enabled: found.enabled,
      };
}

/** Whether a patch named `name` is in the setup: as a mod, or by its swap files in the game. */
function isInstalled(report: RenderedReport, name: string): boolean {
  return (
    patchMod(report, name) !== null ||
    (report.installedPatch?.patches ?? []).some(
      (known) => known.patch.name.toLowerCase() === name.toLowerCase(),
    )
  );
}

/**
 * The name a patch's archive, mod and installed files carry: the name it was
 * installed under before it was renamed, while that is still installed, else
 * its own. Looking it up in the mod manager and writing it again use this
 * name, so a renamed patch stays linked to its mod and replaces it.
 */
export function installedName(report: RenderedReport, patch: BookPatch): string {
  const before = patch.installedAs;
  return before && isInstalled(report, before) ? before : patch.name;
}

/**
 * `book` with the patch `id` renamed to `wanted`, made unique. Where the
 * patch is installed, the name it is installed under is kept as
 * `installedAs`, so that it keeps its mod.
 */
export function withRenamed(
  book: PatchBook,
  report: RenderedReport,
  id: string,
  wanted: string,
): PatchBook {
  return withPatch(book, id, (patch) => {
    if (wanted.trim() === "") {
      return patch;
    }
    const name = freeName(book, wanted, id);
    const installed = installedName(report, patch);
    const keep = isInstalled(report, installed) && installed !== name;
    const { installedAs: _, ...rest } = patch;
    return keep ? { ...rest, name, installedAs: installed } : { ...rest, name };
  });
}

/** Where a patch stands in the game, from its mod and from what the game's swap files say. */
export function stateOf(report: RenderedReport, patch: BookPatch): PatchState {
  const name = installedName(report, patch);
  const mod = patchMod(report, name);
  if (mod !== null) {
    return mod.enabled ? "in-game" : "switched-off";
  }
  const installed = (report.installedPatch?.patches ?? []).some(
    (known) => known.patch.name.toLowerCase() === name.toLowerCase(),
  );
  return installed ? "in-game" : "not-installed";
}

/** The objects the game's swap files hide for `patch`, under the name it is installed as. */
export function installedObjectsOf(report: RenderedReport, patch: BookPatch): ObjectRef[] {
  const name = installedName(report, patch);
  return (report.installedPatch?.patches ?? [])
    .filter((known) => known.patch.name.toLowerCase() === name.toLowerCase())
    .flatMap((known) => known.patch.parts.flatMap((part) => part.objects));
}
