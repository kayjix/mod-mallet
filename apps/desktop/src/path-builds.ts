// Paths Mod Mallet builds, as an experiment, where a mod placed objects
// without paths (ADR 0118): the choice `pathbuild:<mod>|<place>`, whose value
// is the JSON of the build, carried into the patch's plugin of paths.

import type { PathBuild } from "./generated/path-build-check";

/** Choices by key; `null` is a choice made and taken back. */
type PatchChoices = Record<string, string | null>;

/** The start of the key of a choice to build paths. */
export const PATHBUILD = "pathbuild:";

/** The key of a build's choice: the mod and the place, in lower case, as the engine's `PathBuild::key`. */
export function pathBuildKey(build: PathBuild): string {
  const place =
    build.location.type === "exterior"
      ? `${build.location.world} ${build.location.x},${build.location.y}`
      : build.location.cell;
  return `${PATHBUILD}${build.plugin}|${place}`.toLowerCase();
}

/** The build a choice's value holds; null where it holds none. */
export function readPathBuild(value: string | null | undefined): PathBuild | null {
  if (typeof value !== "string") {
    return null;
  }
  try {
    const parsed = JSON.parse(value) as PathBuild;
    return typeof parsed.plugin === "string" && Array.isArray(parsed.objects) ? parsed : null;
  } catch {
    return null;
  }
}

/** The builds the choices keep, for the patch's plugin of paths, in a fixed order. */
export function pathBuildsOf(choices: PatchChoices): PathBuild[] {
  const found: [string, PathBuild][] = [];
  for (const [key, value] of Object.entries(choices)) {
    if (!key.startsWith(PATHBUILD)) {
      continue;
    }
    const build = readPathBuild(value);
    if (build !== null) {
      found.push([key, build]);
    }
  }
  return found.sort(([a], [b]) => a.localeCompare(b)).map(([, build]) => build);
}

/** Whether the choices keep `build`. */
export function isBuilt(choices: PatchChoices, build: PathBuild): boolean {
  return readPathBuild(choices[pathBuildKey(build)]) !== null;
}

/** The choices with `build` kept, or taken back with `keep` false. */
export function withPathBuild(
  choices: PatchChoices,
  build: PathBuild,
  keep: boolean,
): PatchChoices {
  const next = { ...choices };
  const key = pathBuildKey(build);
  if (keep) {
    next[key] = JSON.stringify(build);
  } else {
    delete next[key];
  }
  return next;
}
