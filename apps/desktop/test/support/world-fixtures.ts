// Made-up places of "Mallet your world" for the tests: a place with buried
// paths (the Riften stables of the concept), one where a later mod pushed
// an earlier mod's paths out, one left on purpose, one not judged.

import type { WorldCheck, WorldChoice } from "../../src/generated/world-check.ts";
import type { PathLocation, WorldPlace } from "../../src/generated/world-module.ts";

export const stables: PathLocation = { type: "exterior", world: "Tamriel", x: 42, y: -23 };
export const field: PathLocation = { type: "exterior", world: "Tamriel", x: 8, y: -3 };
export const inn: PathLocation = { type: "interior", cell: "OldTownInn" };

/** A place as the list shows it. */
export function place(
  location: PathLocation,
  key: string,
  group: WorldPlace["group"],
  fingerprint = "f1",
): WorldPlace {
  return {
    location,
    key,
    name: key,
    group,
    buried: 0,
    dissolved: 0,
    inside: 0,
    notJudged: 0,
    grafted: 0,
    displaced: false,
    fingerprint,
  };
}

/** A check that offers dissolving and two grafts, one per mod's version. */
export function check(location: PathLocation, steps: WorldChoice["steps"]): WorldCheck {
  const choice: WorldChoice | null =
    steps.length === 0 ? null : { location, fingerprint: "f1", steps };
  return {
    location,
    fingerprint: "f1",
    provenance: { location, placed: [], meshes: [], stacks: [], case: "neither" },
    buried: [],
    grafts: [],
    choice,
  };
}
