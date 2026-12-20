// Paths Mod Mallet builds, as an experiment, where a mod placed objects
// without paths (ADR 0118): the choice `pathbuild:<mod>|<place>`, whose value
// is the JSON of the build, carried into the patch's plugin of paths.

import type { PathBuild } from "./generated/path-build-check";
import type { UnlaidPaths } from "./generated/rendered-report";
import type { PathRepairOffer } from "./generated/safe-path-repairs";
import { isPathLocation } from "./path-location.ts";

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
    const parsed = JSON.parse(value) as PathBuild | null;
    return typeof parsed === "object" &&
      parsed !== null &&
      typeof parsed.plugin === "string" &&
      Array.isArray(parsed.objects) &&
      isPathLocation(parsed.location)
      ? parsed
      : null;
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

/**
 * Whether the choices keep a region that covers the region of `build`, a
 * place laid anew. There is one choice per place, so several rows of one
 * place share it: a row counts as kept only where the stored region is
 * its own or reaches around it.
 */
export function isRelayKept(choices: PatchChoices, build: PathBuild): boolean {
  const stored = readPathBuild(choices[pathBuildKey(build)]);
  if (stored === null) {
    return false;
  }
  const within = build.relay?.within;
  const storedWithin = stored.relay?.within;
  if (within == null) {
    const own = (objects: PathBuild["objects"]) =>
      objects.map((each) => `${each.plugin}:${each.localId}`).sort();
    return (
      storedWithin == null &&
      JSON.stringify(own(stored.objects)) === JSON.stringify(own(build.objects))
    );
  }
  return (
    storedWithin != null &&
    storedWithin[0] <= within[0] &&
    storedWithin[1] <= within[1] &&
    storedWithin[2] >= within[2] &&
    storedWithin[3] >= within[3]
  );
}

/**
 * `build`, a place laid anew, together with the region already kept for
 * the place: the box and the objects of both, so that keeping one row never
 * drops the region another row kept.
 */
export function mergedRelay(choices: PatchChoices, build: PathBuild): PathBuild {
  const stored = readPathBuild(choices[pathBuildKey(build)]);
  if (stored === null || stored.relay == null || build.relay == null) {
    return build;
  }
  const a = stored.relay.within;
  const b = build.relay.within;
  const within: [number, number, number, number] | null =
    a != null && b != null
      ? [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[2], b[2]), Math.max(a[3], b[3])]
      : (a ?? b ?? null);
  const objects = new Map(
    [...stored.objects, ...build.objects].map((each) => [`${each.plugin}:${each.localId}`, each]),
  );
  return {
    ...build,
    objects: [...objects.values()].sort(
      (x, y) => x.plugin.localeCompare(y.plugin) || x.localId - y.localId,
    ),
    relay: { ...build.relay, ...(within === null ? {} : { within }) },
  };
}
