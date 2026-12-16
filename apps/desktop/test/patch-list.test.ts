// Tests of how the patch page lists decisions: grouped by pair of mods,
// searched and picked several at a time.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { Entry } from "../src/patch-entries.ts";
import {
  allSelected,
  groupedEntries,
  indexOfKey,
  narrowed,
  stillListed,
  withSelected,
} from "../src/patch-list.ts";

const entry = (
  key: string,
  group: Entry["group"],
  section: string | null,
  text: string,
): Entry => ({
  key,
  group,
  section,
  text,
  where: null,
  target: null,
  ticked: true,
});

const ENTRIES: Entry[] = [
  entry("a", "collisions", "Bridges ⟷ Roads", "Roads kept, Bridges hidden"),
  entry("b", "collisions", "Bridges ⟷ Roads", "Both kept"),
  entry("c", "collisions", "Inns ⟷ Lanterns", "Inns kept"),
  entry("d", "objects", null, "Lantern post hidden"),
  entry("e", "files", null, "Textures: Roads over Bridges"),
];

test("entries are grouped in the page's order, collisions by pair", () => {
  const groups = groupedEntries(ENTRIES);
  assert.deepEqual(
    groups.map((group) => [group.group, group.count]),
    [
      ["collisions", 3],
      ["objects", 1],
      ["files", 1],
    ],
  );
  const collisions = groups[0]?.buckets ?? [];
  assert.deepEqual(
    collisions.map((bucket) => [bucket.section, bucket.entries.map((each) => each.key)]),
    [
      ["Bridges ⟷ Roads", ["a", "b"]],
      ["Inns ⟷ Lanterns", ["c"]],
    ],
  );
  // A group without pairs is one bucket without a section.
  assert.equal(groups[1]?.buckets[0]?.section, null);
});

test("no entries make no groups", () => {
  assert.deepEqual(groupedEntries([]), []);
});

test("a search narrows by words, place and pair, ignoring case", () => {
  assert.deepEqual(
    narrowed(ENTRIES, "  lantern ").map((each) => each.key),
    ["c", "d"],
  );
  assert.deepEqual(
    narrowed(ENTRIES, "ROADS").map((each) => each.key),
    ["a", "b", "e"],
  );
  assert.equal(narrowed(ENTRIES, "").length, ENTRIES.length);
  assert.equal(narrowed(ENTRIES, "nothing like this").length, 0);
  const placed = { ...entry("f", "objects", null, "x"), where: "Whiterun" };
  assert.equal(narrowed([placed], "whiterun").length, 1);
});

test("a selection adds and takes out keys without changing the one it came from", () => {
  const none = new Set<string>();
  const some = withSelected(none, ["a", "b"], true);
  assert.deepEqual([...some], ["a", "b"]);
  assert.equal(none.size, 0);
  assert.deepEqual([...withSelected(some, ["a"], false)], ["b"]);
  assert.equal(allSelected(some, ["a", "b"]), true);
  assert.equal(allSelected(some, ["a", "c"]), false);
  assert.equal(allSelected(some, []), false);
});

test("a selection forgets what the page no longer lists", () => {
  const picked = new Set(["a", "gone"]);
  assert.deepEqual([...stillListed(picked, ENTRIES)], ["a"]);
});

test("the marked entry is found by its key", () => {
  assert.equal(indexOfKey(ENTRIES, "c"), 2);
  assert.equal(indexOfKey(ENTRIES, "zzz"), -1);
  assert.equal(indexOfKey(ENTRIES, null), -1);
});
