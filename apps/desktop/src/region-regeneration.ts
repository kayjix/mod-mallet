// Regenerating the paths of a conflict region (ADR 0119): the one small
// interface the navmesh automation calls. The regenerator set here lays
// the region anew through the engine's relay check (package 2C); where
// `regionRegeneration.current` is empty, a region without a safe repair
// simply gets no proposal of this kind.

import type { Api } from "./api";
import type { PathBuildCheck, PathBuildQuality } from "./generated/path-build-check";
import type { PathConflict } from "./generated/rendered-report";
import { pathBuildKey } from "./path-builds.ts";
import { lostArea, relayBuild } from "./paths-relay.ts";

/** What regenerating one conflict region would do, as far as the generator checked it. */
export interface RegionProposal {
  /** The patch choice that keeps it, such as `pathbuild:<mod>|<place>`. */
  decision: { key: string; value: string };
  /** The meshes it writes, as in `PathConflict::navmesh`, new ones included. */
  writes: string[];
  /** How many navigation meshes are made new. */
  newMeshes: number;
  /** How far the result can be trusted; null where the generator rated nothing. */
  quality: PathBuildQuality | null;
  /** What was done about corners where the new paths met others at a point only. */
  joints?: PathBuildCheck["joints"];
  /** The places characters reach today and no longer with it, by name. */
  lost: string[];
  /** Why there is no proposal, where the generator refused. */
  refused?: boolean;
}

/** Something that can regenerate the paths of a conflict region. */
export interface RegionRegenerator {
  /**
   * Checks regenerating the region of `conflicts`, broken meshes of one
   * place; null where it cannot be tried at all.
   */
  regenerate(api: Api, conflicts: readonly PathConflict[]): Promise<RegionProposal | null>;
}

/**
 * Lays the region around the places lost on the broken meshes anew, as
 * the relay check does: one region per place, kept as `pathbuild:relay|<place>`.
 */
export const relayRegenerator: RegionRegenerator = {
  async regenerate(api, conflicts) {
    const first = conflicts[0];
    if (first === undefined) {
      return null;
    }
    const lost = conflicts.flatMap((conflict) =>
      conflict.state?.type === "broken" ? (conflict.state.lost ?? []) : [],
    );
    if (lost.length === 0) {
      return null;
    }
    const build = relayBuild(lostArea(first.location, lost));
    const check = await api.pathBuild(build);
    if (check === null) {
      return null;
    }
    return {
      decision: { key: pathBuildKey(build), value: JSON.stringify(build) },
      writes: check.navmeshes,
      newMeshes: check.newMeshes ?? 0,
      quality: check.quality ?? null,
      joints: check.joints,
      lost: check.lost,
      refused: check.refusal != null,
    };
  },
};

/** Where the part that regenerates regions plugs in; the relay check from the start. */
export const regionRegeneration: { current?: RegionRegenerator } = { current: relayRegenerator };
