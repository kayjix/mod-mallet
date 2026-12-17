// Tests of the proposals for a scan: a broken place without a safe repair
// gets a region laid anew (the relay check), and a place set aside gets none.
// Made up: one broken mesh of an inn that lost a door.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { Api } from "../src/api.ts";
import type { PathBuild, PathBuildCheck } from "../src/generated/path-build-check.ts";
import type { PathConflict, RenderedReport } from "../src/generated/rendered-report.ts";
import { proposalsFor, takesFor, withoutIgnored } from "../src/navmesh-automation.ts";

const location = { type: "interior" as const, cell: "InnCell" };
const conflict = {
  navmesh: "skyrim.esm:00A1B3",
  place: "Inn",
  finding: "paths-inn",
  findings: ["paths-inn"],
  location,
  state: {
    type: "broken",
    lost: [{ destination: { kind: "door", position: [10, 20, 0] } }],
  },
} as unknown as PathConflict;
const report = { pathConflicts: [conflict], unlaidPaths: [] } as unknown as RenderedReport;

function apiWith(tier: "good" | "okay") {
  const built: PathBuild[] = [];
  const api = {
    pathBuild: async (build: PathBuild) => {
      built.push(build);
      return {
        build,
        navmeshes: ["skyrim.esm:00A1B3"],
        newMeshes: 0,
        lost: [],
        reached: [],
        quality: { tier },
      } as unknown as PathBuildCheck;
    },
  } as unknown as Api;
  return { api, built };
}

test("a broken place without a safe repair is proposed to be laid anew", async () => {
  const { api, built } = apiWith("good");
  const proposals = await proposalsFor(api, report, null);
  assert.equal(proposals.length, 1);
  const [one] = proposals;
  assert.equal(one?.kind, "regenerate");
  assert.equal(one?.takes, "take");
  assert.equal(one?.offer.decision.key, "pathbuild:relay|inncell");
  assert.equal(built[0]?.relay?.within?.length, 4);
});

test("an okay region is asked about, not taken", async () => {
  const { api } = apiWith("okay");
  const [one] = await proposalsFor(api, report, null);
  assert.equal(one?.takes, "ask");
  assert.equal(takesFor("okay", 0), "ask");
});

test("a place set aside gets no region and proposals of it are dropped", async () => {
  const { api, built } = apiWith("good");
  const none = await proposalsFor(api, report, null, new Set(["paths-inn"]));
  assert.deepEqual(none, []);
  assert.equal(built.length, 0);
  const all = await proposalsFor(api, report, null);
  assert.deepEqual(withoutIgnored(all, new Set(["paths-inn"])), []);
  assert.equal(withoutIgnored(all, new Set()).length, 1);
});
