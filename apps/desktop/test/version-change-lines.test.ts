// What the banner about a version change keeps for the drawer: the names of
// what no longer fits and of what was updated, with made-up data.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { RenderedFinding, RenderedReport } from "../src/generated/rendered-report";
import { versionChangeLines } from "../src/version-change-lines.ts";

const finding = (kind: string, mod?: string): RenderedFinding =>
  ({
    finding: { id: kind, kind, provider: mod === undefined ? null : { name: mod } },
    headline: `Headline of ${kind}`,
  }) as unknown as RenderedFinding;

const reportOf = (findings: RenderedFinding[], versionChanges: unknown = null): RenderedReport =>
  ({ findings, versionChanges }) as unknown as RenderedReport;

test("without a change nothing is listed", () => {
  const lines = versionChangeLines(reportOf([]));
  assert.deepEqual(lines, { unfit: [], foundation: [], updated: [], broken: false });
});

test("plugins that no longer fit are named by their mod, the foundation by its headline", () => {
  const lines = versionChangeLines(
    reportOf([
      finding("versions.plugin-wrong-game", "Mod A"),
      finding("extender.plugin-incompatible"),
      finding("versions.address-library-missing"),
      finding("plugins.requirement-missing", "Mod C"),
    ]),
  );
  assert.deepEqual(lines.unfit, ["Mod A", "Headline of extender.plugin-incompatible"]);
  assert.deepEqual(lines.foundation, ["Headline of versions.address-library-missing"]);
  assert.equal(lines.broken, true);
});

test("updated plugins and mods are listed with where they went", () => {
  const lines = versionChangeLines(
    reportOf([], {
      plugins: [{ file: "a.dll", from: "1.0", to: "1.1" }],
      mods: [{ mod: { name: "Mod B" }, from: "2", to: "3" }],
    }),
  );
  assert.deepEqual(lines.updated, ["a.dll: 1.0 → 1.1", "Mod B: 2 → 3"]);
  assert.equal(lines.broken, false);
});
