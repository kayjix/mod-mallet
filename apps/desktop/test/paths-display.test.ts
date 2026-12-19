// Tests of what the page of paths draws of the nets that lie over each other.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  ALL_PATHS,
  filterGroups,
  kindShown,
  NETS_MODES,
  narrowed,
  nextNets,
  type PathsDisplay,
} from "../src/paths-display.ts";
import type { PathGroup, PathKind } from "../src/paths-layer.ts";

const KINDS: PathKind[] = [
  "game",
  "mod",
  "repaired",
  "takenOut",
  "overNothing",
  "highlight",
  "repairAdded",
  "repairRemoved",
];

const group = (kind: PathKind | undefined): PathGroup => ({
  kind,
  corners: new Float32Array(9),
  colour: [1, 1, 1, 1],
  pattern: "solid",
});

const shown = (display: PathsDisplay) => KINDS.filter((kind) => kindShown(kind, display)).sort();

test("the start draws everything", () => {
  assert.deepEqual(shown(ALL_PATHS), [...KINDS].sort());
  assert.equal(narrowed(ALL_PATHS), false);
  const groups = KINDS.map(group);
  assert.equal(filterGroups(groups, ALL_PATHS).length, groups.length);
});

test("only the repair leaves out the game's and the mods' nets, not what the legend points at", () => {
  const kinds = shown({ nets: "repair", hideTakenOut: false });
  assert.deepEqual(kinds, [
    "highlight",
    "overNothing",
    "repairAdded",
    "repairRemoved",
    "repaired",
    "takenOut",
  ]);
});

test("only the game's leaves out the repair's and the mods' nets", () => {
  const kinds = shown({ nets: "game", hideTakenOut: false });
  assert.deepEqual(kinds, ["game", "highlight", "overNothing", "repairRemoved", "takenOut"]);
});

test("hiding what a repair takes out leaves only the new net, in every mode", () => {
  for (const nets of NETS_MODES) {
    const kinds = shown({ nets, hideTakenOut: true });
    assert.ok(!kinds.includes("takenOut"), nets);
    assert.ok(!kinds.includes("repairRemoved"), nets);
  }
  assert.deepEqual(shown({ nets: "repair", hideTakenOut: true }), [
    "highlight",
    "overNothing",
    "repairAdded",
    "repaired",
  ]);
  assert.equal(narrowed({ nets: "all", hideTakenOut: true }), true);
});

test("a group of no known kind is always drawn", () => {
  for (const nets of NETS_MODES) {
    assert.equal(kindShown(undefined, { nets, hideTakenOut: true }), true);
  }
  const kept = filterGroups([group(undefined), group("game")], {
    nets: "repair",
    hideTakenOut: false,
  });
  assert.equal(kept.length, 1);
  assert.equal(kept[0]?.kind, undefined);
});

test("the button goes through the modes and round", () => {
  assert.equal(nextNets("all"), "repair");
  assert.equal(nextNets("repair"), "game");
  assert.equal(nextNets("game"), "all");
});
