import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { clamp } from "../src/paths-clamp.ts";
import { fadedGroups, newlyChosen, repairGroups } from "../src/paths-repair-draw.ts";

const triangle = [
  [0, 0, 0],
  [10, 0, 0],
  [0, 10, 0],
];
const repair = { removed: [triangle], added: [triangle, triangle] };

describe("how a repair is drawn", () => {
  test("shows its new paths triangulated, with edges", () => {
    const groups = repairGroups(repair, { glow: 0, proposed: false });
    const added = groups.find((group) => group.edges === true);
    assert.ok(added);
    assert.equal(added.corners.length, 18);
  });

  test("stripes while new and settles into dots", () => {
    const fresh = repairGroups(repair, { glow: 1, proposed: false });
    const settled = repairGroups(repair, { glow: 0, proposed: false });
    assert.equal(fresh.find((group) => group.edges)?.pattern, "stripes");
    assert.equal(settled.find((group) => group.edges)?.pattern, "dots");
    const bright = fresh.find((group) => group.edges)?.colour[3] ?? 0;
    const calm = settled.find((group) => group.edges)?.colour[3] ?? 0;
    assert.ok(bright > calm);
  });

  test("a proposed repair stays striped", () => {
    const groups = repairGroups(repair, { glow: 0, proposed: true });
    assert.equal(groups.find((group) => group.edges)?.pattern, "stripes");
  });

  test("takes out in outline", () => {
    assert.equal(repairGroups(repair, { glow: 0, proposed: false })[0]?.pattern, "outline");
  });

  test("the paths it brings back stand out when lit, also while only proposed", () => {
    // Before, a lit proposed repair drew just as it did unlit (0.13.1).
    const plain = repairGroups(repair, { glow: 0, proposed: true });
    const lit = repairGroups(repair, { glow: 0, proposed: true, lit: "added" });
    const [takenOut, broughtBack] = lit;
    assert.equal(broughtBack?.pattern, "solid");
    assert.notDeepEqual(broughtBack?.colour, plain[1]?.colour);
    assert.ok((takenOut?.colour[3] ?? 1) < (plain[0]?.colour[3] ?? 0));
  });

  test("the paths it takes away stand out when lit", () => {
    const [takenOut, broughtBack] = repairGroups(repair, {
      glow: 0,
      proposed: false,
      lit: "removed",
    });
    assert.equal(takenOut?.pattern, "solid");
    assert.equal(broughtBack?.edges, false);
  });

  test("the paths around step back while a part is lit", () => {
    const around = repairGroups(repair, { glow: 0, proposed: false });
    const faded = fadedGroups(around);
    assert.equal(faded.length, around.length);
    for (const [index, group] of faded.entries()) {
      assert.ok(group.colour[3] < (around[index]?.colour[3] ?? 0));
      assert.equal(group.edges, false);
    }
  });

  test("draws nothing for no repair", () => {
    assert.deepEqual(repairGroups({ removed: [], added: [] }, { glow: 0, proposed: false }), []);
  });
});

describe("a clamped sentence", () => {
  test("stays whole where short", () => {
    assert.equal(clamp("Short."), "Short.");
  });

  test("is cut at a word and ends with an ellipsis", () => {
    const text = "word ".repeat(60).trim();
    const cut = clamp(text);
    assert.ok(cut.length <= 141);
    assert.ok(cut.endsWith("…"));
    assert.ok(!cut.slice(0, -1).endsWith(" "));
  });
});

describe("when a repair glows", () => {
  test("only when it is newly chosen at the same place", () => {
    assert.equal(newlyChosen({ place: "a", chosen: false }, { place: "a", chosen: true }), true);
  });
  test("not when an old choice is opened or another place is shown", () => {
    assert.equal(newlyChosen(null, { place: "a", chosen: true }), false);
    assert.equal(newlyChosen({ place: "b", chosen: false }, { place: "a", chosen: true }), false);
    assert.equal(newlyChosen({ place: "a", chosen: true }, { place: "a", chosen: true }), false);
  });
});
