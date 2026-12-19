// Tests what the strip under a run says is done and what is not: counts and
// tooltips only, in both languages.

import assert from "node:assert/strict";
import { test } from "node:test";
import { pathsWorldCoverageTexts } from "../src/paths-world-coverage-texts.ts";
import { coverageSections } from "../src/world-coverage.ts";

const none = {
  cells: 0,
  cellsWithPaths: 0,
  triangles: 0,
  buried: 0,
  floating: 0,
  inside: 0,
  slits: 0,
  protected: 0,
  gameOwn: 0,
  islands: 0,
  unread: 0,
  whole: false,
};

const en = pathsWorldCoverageTexts.en;
const de = pathsWorldCoverageTexts.de;

function chipIds(sections: ReturnType<typeof coverageSections>, id: string): string[] {
  return sections.find((section) => section.id === id)?.chips.map((chip) => chip.id) ?? [];
}

test("a run of a share of the world says how many cells it left out", () => {
  const sections = coverageSections(
    {
      coverage: { ...none, cells: 1551, cellsWithPaths: 5654, triangles: 600000 },
      failed: 0,
      kept: 0,
      offered: 0,
    },
    en,
  );
  const judged = sections.find((section) => section.id === "judged");
  assert.equal(judged?.chips[0]?.label, "1,551 of 5,654 cells");
  assert.equal(judged?.chips[0]?.tone, "warning");
  assert.ok(chipIds(sections, "not-judged").includes("not-looked"));
  const not = sections.find((section) => section.id === "not-judged");
  assert.equal(
    not?.chips.find((chip) => chip.id === "not-looked")?.label,
    "4,103 cells not looked at",
  );
});

test("a run of every cell does not say it left cells out", () => {
  const sections = coverageSections(
    {
      coverage: { ...none, cells: 5654, cellsWithPaths: 5654, whole: true },
      failed: 0,
      kept: 0,
      offered: 0,
    },
    en,
  );
  assert.ok(!chipIds(sections, "not-judged").includes("not-looked"));
  assert.equal(sections[0]?.chips[0]?.tone, "neutral");
});

test("what is never done yet is always said", () => {
  for (const texts of [en, de]) {
    const sections = coverageSections(
      { coverage: { ...none, cells: 10, cellsWithPaths: 10 }, failed: 0, kept: 0, offered: 0 },
      texts,
    );
    const ids = chipIds(sections, "not-judged");
    for (const id of ["other-worlds", "interiors", "unbuilt"]) {
      assert.ok(ids.includes(id), `${id} is told`);
    }
  }
});

test("what was found, left alone and not repairable are counted and carry a tooltip", () => {
  const sections = coverageSections(
    {
      coverage: {
        ...none,
        cells: 10,
        cellsWithPaths: 10,
        buried: 40,
        floating: 7,
        slits: 3,
        inside: 4,
        islands: 12,
        protected: 9,
        gameOwn: 100,
        unread: 22,
      },
      failed: 2,
      kept: 3,
      offered: 5,
    },
    en,
  );
  assert.deepEqual(chipIds(sections, "judged"), ["cells", "buried", "floating", "slits"]);
  assert.deepEqual(chipIds(sections, "repaired"), ["kept", "offered"]);
  assert.deepEqual(chipIds(sections, "not-judged"), [
    "unread",
    "failed",
    "other-worlds",
    "interiors",
    "unbuilt",
  ]);
  assert.deepEqual(chipIds(sections, "cannot"), ["inside", "islands", "protected", "game-own"]);
  for (const section of sections) {
    assert.ok(section.hint.length > 0);
    for (const chip of section.chips) {
      assert.ok(chip.hint.length > 0, `${chip.id} has a tooltip`);
    }
  }
  assert.equal(sections[0]?.chips[2]?.label, "7 in the air");
});

test("the german words fill every chip too", () => {
  const sections = coverageSections(
    {
      coverage: { ...none, cells: 1, cellsWithPaths: 3, floating: 1, inside: 1 },
      failed: 1,
      kept: 1,
      offered: 1,
    },
    de,
  );
  for (const section of sections) {
    for (const chip of section.chips) {
      assert.ok(chip.label.length > 0 && chip.hint.length > 0);
    }
  }
  assert.equal(sections[0]?.chips[0]?.label, "1 von 3 Zellen");
});

test("a run that kept and offered nothing has an empty repaired row", () => {
  const sections = coverageSections(
    { coverage: { ...none, cells: 1, cellsWithPaths: 1 }, failed: 0, kept: 0, offered: 0 },
    en,
  );
  assert.deepEqual(chipIds(sections, "repaired"), []);
  assert.deepEqual(chipIds(sections, "cannot"), []);
});
