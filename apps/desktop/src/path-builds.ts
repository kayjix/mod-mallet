// Paths Mod Mallet builds, as an experiment, where a mod placed objects
// without paths (ADR 0118): the choice `pathbuild:<mod>|<place>`, whose value
// is the JSON of the build, carried into the patch's plugin of paths.

import type { PathBuild } from "./generated/path-build-check";
import type { UnlaidPaths } from "./generated/rendered-report";
import type { PathRepairOffer } from "./generated/safe-path-repairs";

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
  // A place laid anew belongs to no mod: one choice per place (package 2C).
  const owner = build.relay != null ? "relay" : build.plugin;
  return `${PATHBUILD}${owner}|${place}`.toLowerCase();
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

/** How many places without paths *Repair all safe* lists, the largest first. */
export const LISTED_BUILDS = 20;

/**
 * The places of `report` where a mod placed things without paths, as
 * offers for *Repair all safe* (ADR 0118): the largest {@link LISTED_BUILDS},
 * each to be looked at first and never ticked in advance. They are not
 * checked ahead (the check reads each place's models); the plugin of paths
 * builds and checks them when the patch is written.
 */
export function buildOffers(
  places: readonly UnlaidPaths[],
  ignored: ReadonlySet<string> = new Set(),
): PathRepairOffer[] {
  return places
    .filter((place) => !ignored.has(place.finding))
    .map((place) => ({ place, area: place.blockedSquareMetres + place.groundSquareMetres }))
    .sort((a, b) => b.area - a.area || a.place.place.localeCompare(b.place.place))
    .slice(0, LISTED_BUILDS)
    .map(({ place }) => {
      const build: PathBuild = {
        location: place.location,
        plugin: place.plugin,
        objects: place.objects,
      };
      return {
        kind: "build",
        places: [{ navmesh: "", place: place.place, location: place.location }],
        safety: { type: "look-first" },
        restores: [],
        stillLost: [],
        writes: [],
        decision: { key: pathBuildKey(build), value: JSON.stringify(build) },
      };
    });
}
