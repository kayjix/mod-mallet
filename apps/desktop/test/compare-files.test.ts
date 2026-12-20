// Tests of which version each side of a duel brings, as the stage and the
// comparison of other files both pick it, and of when there is nothing to
// decide. Mods and files are made up.

import assert from "node:assert/strict";
import { test } from "node:test";
import { diffLines, sameness, sideVersionIndex, type VersionOrigin } from "../src/compare-files.ts";
import type { FileComparison } from "../src/generated/file-comparison.ts";
import type { ModDuel } from "../src/generated/rendered-report.ts";

const mod = (id: string) => ({ source: "vortex", id, name: id });

const duel: ModDuel = {
  id: "duel:mod:vortex:a|mod:vortex:b",
  findings: [],
  resolutions: [],
  sides: [
    { name: "A", mod: mod("a") },
    { name: "B", mod: mod("b") },
  ],
  topics: [{ topic: "files", count: 2 }],
};

test("a side with several copies shows the last one, the one the game would take", () => {
  const versions: VersionOrigin[] = [
    { archive: "A.bsa", provider: mod("a") },
    { archive: "B.bsa", provider: mod("b") },
    { archive: null, provider: mod("a") },
  ];
  assert.deepEqual(sideVersionIndex(duel, versions, 0), { index: 2, own: true });
  assert.deepEqual(sideVersionIndex(duel, versions, 1), { index: 1, own: true });
});

test("a side without a copy shows the game's own, never a third mod's", () => {
  const versions: VersionOrigin[] = [
    { archive: "Skyrim - Textures0.bsa", provider: null, original: true },
    { archive: "Third.bsa", provider: mod("third") },
    { archive: "Unknown.bsa", provider: null },
    { archive: null, provider: mod("a") },
  ];
  assert.deepEqual(sideVersionIndex(duel, versions, 1), { index: 0, own: false });
  // Without the game's own copy there is nothing to show for that side.
  assert.equal(sideVersionIndex(duel, versions.slice(1), 1), null);
});

function comparison(path: string, sameBytes: boolean): FileComparison {
  return {
    path,
    versions: [
      { archive: null, provider: mod("a"), size: 1, staged: false },
      { archive: null, provider: mod("b"), size: 1, staged: false, sameAs: sameBytes ? 0 : null },
    ],
  };
}

test("nothing to decide only when every file the two disagree about was compared", () => {
  const compared = [comparison("a.txt", true), comparison("b.txt", true)];
  assert.deepEqual(sameness(duel, compared, 2), { kind: "same", count: 2 });
  // Two compared of 450: a finding lists 400 files at most.
  assert.deepEqual(sameness(duel, compared, 450), { kind: "partly", same: 2, total: 450 });
  assert.deepEqual(sameness(duel, [...compared, comparison("c.txt", false)], 450), {
    kind: "differ",
    differ: 1,
    compared: 3,
  });
  assert.deepEqual(sameness(duel, [], 2), { kind: "unknown" });
});

test("lines too many to align are paired by place and equal ones stay the same", () => {
  const lines = (count: number, odd: number) =>
    Array.from({ length: count }, (_, index) => (index === odd ? "changed" : `line ${index}`));
  // 2100 x 2100 lines is beyond the cell limit; one line differs and the first lines differ in length.
  const a = ["head", ...lines(2100, 1000)].join("\n");
  const b = [
    "tail",
    ...lines(2100, 1000).map((line) => (line === "changed" ? "other" : line)),
  ].join("\n");
  const rows = diffLines(a, b).filter((row) => row.kind === "changed");
  assert.ok(rows.length <= 2, `only the lines that differ are changed, got ${rows.length}`);
});
