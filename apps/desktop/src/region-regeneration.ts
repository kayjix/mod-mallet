// Regenerating the paths of a conflict region (ADR 0119): the one small
// interface the navmesh automation calls, so that the part that does the
// work can land on its own. Where nothing is set, a region without a safe
// repair simply gets no proposal of this kind. The part that regenerates
// sets `regionRegeneration.current` once; nothing else here changes.

import type { Api } from "./api";
import type { PathBuildQuality } from "./generated/path-build-check";
import type { PathConflict } from "./generated/rendered-report";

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
  /** The places characters reach today and no longer with it, by name. */
  lost: string[];
  /** Why there is no proposal, where the generator refused. */
  refused?: boolean;
}

/** Something that can regenerate the paths of a conflict region. */
export interface RegionRegenerator {
  /** Checks regenerating `conflict`'s region; null where it cannot be tried at all. */
  regenerate(api: Api, conflict: PathConflict): Promise<RegionProposal | null>;
}

/** Where the part that regenerates regions plugs in; empty until it does. */
export const regionRegeneration: { current?: RegionRegenerator } = {};
