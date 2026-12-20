// What reading a written patch back proved, for every kind of repair the
// patch carries (package 7.9): the repairs between mods (`pathProofs`) and
// those of the other kinds (`repairProofs`: paths over hidden objects,
// built, edited by hand, carried along with moved objects), counted the
// same way, as the engine's `RepairProof::proven` counts.

import type { PathProof, RepairProof, WrittenPatch } from "./generated/written-patch";
import { isProven, reachChecked } from "./path-repairs.ts";

/** The kinds of repair a read-back covers; the repairs between mods first. */
export const PROOF_KINDS = [
  "between",
  "over-hidden",
  "carried",
  "build",
  "relay",
  "edit",
  "world",
] as const;
export type ProofKind = (typeof PROOF_KINDS)[number];

/** Whether the read-back proves a repair is in the plugin as planned: it writes something, all of it is there, as planned. */
export function repairProven(proof: RepairProof): boolean {
  return proof.meshes > 0 && proof.written === proof.meshes && proof.asPlanned;
}

/** One repair and what its read-back showed. */
export interface ProofRow {
  kind: ProofKind;
  /** What names it: the mesh of a repair between mods, or the repair's key. */
  key: string;
  /** Whether it is in the plugin as planned. */
  proven: boolean;
  /** Places characters reached before and no longer reach, named where the engine named them. */
  lost: string[];
  /** How many places that is, where only a number is known. */
  lostCount: number;
  /** Whether the places characters walk to could be looked at at all. */
  reachChecked: boolean;
}

/** The numbers of the read-back by kind, and every repair as a row. */
export interface ProofSummary {
  total: number;
  proven: number;
  byKind: { kind: ProofKind; total: number; proven: number }[];
  rows: ProofRow[];
}

/** A repair between mods as a row. */
function betweenRow(proof: PathProof): ProofRow {
  return {
    kind: "between",
    key: proof.navmesh,
    proven: isProven(proof),
    lost: [],
    lostCount: proof.newlyLost,
    reachChecked: reachChecked(proof),
  };
}

/** A repair of another kind as a row. */
function otherRow(proof: RepairProof): ProofRow {
  return {
    kind: proof.kind,
    key: proof.key,
    proven: repairProven(proof),
    lost: proof.lost,
    lostCount: proof.lost.length,
    reachChecked: proof.reachChecked,
  };
}

/** What the read-back of `written` proved, over all kinds; the unproven first within each kind. */
export function proofSummary(
  written: Pick<WrittenPatch, "pathProofs" | "repairProofs">,
): ProofSummary {
  const rows = [
    ...written.pathProofs.map(betweenRow),
    ...(written.repairProofs ?? []).map(otherRow),
  ].sort(
    (a, b) =>
      PROOF_KINDS.indexOf(a.kind) - PROOF_KINDS.indexOf(b.kind) ||
      Number(a.proven) - Number(b.proven) ||
      a.key.localeCompare(b.key),
  );
  const byKind = PROOF_KINDS.flatMap((kind) => {
    const own = rows.filter((row) => row.kind === kind);
    return own.length === 0
      ? []
      : [{ kind, total: own.length, proven: own.filter((row) => row.proven).length }];
  });
  return {
    total: rows.length,
    proven: rows.filter((row) => row.proven).length,
    byKind,
    rows,
  };
}
