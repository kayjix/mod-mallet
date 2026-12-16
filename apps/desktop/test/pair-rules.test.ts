// Tests of the pair rules: an answer kept with its region and
// offered again after a scan.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { PatchBook } from "../src/generated/patch-book";
import type { PairArea } from "../src/pair-areas.ts";
import { hitsOf, preferredIn, ruleId, ruleOf, withoutRule, withRule } from "../src/pair-rules.ts";

const group = (mods: [string, string], key: string, near: string | null = "Whiterun"): PairArea =>
  ({
    key: `${mods.join("|")}|${key}`,
    mods,
    area: { key, near, world: "Tamriel" },
    places: [],
    passages: 0,
    spots: 0,
  }) as PairArea;

const book = (): PatchBook => ({ patches: [], active: "own" }) as unknown as PatchBook;

test("a rule's identity does not depend on the order of the mods or their spelling", () => {
  assert.equal(
    ruleId(["Lux Via", "JK's"], "world:Tamriel|Whiterun"),
    ruleId(["jk's", "LUX VIA"], "world:tamriel|whiterun"),
  );
});

test("an answer is kept with its region, and answering again replaces it", () => {
  const asked = group(["Lux Via", "JK's"], "world:Tamriel|Whiterun");
  const first = withRule(book(), ruleOf(asked, "Lux Via"));
  assert.equal(first.pairRules?.length, 1);
  assert.deepEqual(first.pairRules?.[0]?.mods, ["JK's", "Lux Via"]);
  assert.equal(first.pairRules?.[0]?.near, "Whiterun");
  const again = withRule(first, ruleOf(asked, "JK's"));
  assert.equal(again.pairRules?.length, 1);
  assert.equal(again.pairRules?.[0]?.prefer, "JK's");
  // Another region is another rule.
  const other = withRule(again, ruleOf(group(["Lux Via", "JK's"], "inside", null), null));
  assert.equal(other.pairRules?.length, 2);
});

test("a forgotten rule is gone, and the book is the same where there was none", () => {
  const asked = group(["Lux Via", "JK's"], "inside", null);
  const rule = ruleOf(asked, null);
  const kept = withRule(book(), rule);
  assert.equal(withoutRule(kept, rule.id).pairRules, undefined);
  assert.equal(withoutRule(kept, "nothing"), kept);
});

test("after a scan a rule applies to the open places of its pair and region", () => {
  const rule = ruleOf(group(["Lux Via", "JK's"], "world:Tamriel|Whiterun"), "lux via");
  const open = [
    group(["JK's", "Lux Via"], "world:Tamriel|Whiterun"),
    group(["JK's", "Lux Via"], "world:Tamriel|Riverwood", "Riverwood"),
    group(["JK's", "Other"], "world:Tamriel|Whiterun"),
  ];
  const hits = hitsOf([rule], open);
  assert.equal(hits.length, 1);
  // The mod is named as the scan spells it.
  assert.equal(preferredIn(hits[0] as never), "Lux Via");
});

test("a rule for a mod that is no longer one of the two does not apply", () => {
  const rule = { ...ruleOf(group(["Lux Via", "JK's"], "inside", null), "Gone Mod") };
  assert.equal(hitsOf([rule], [group(["JK's", "Lux Via"], "inside", null)]).length, 0);
});

test("keeping both is a rule too", () => {
  const rule = ruleOf(group(["Lux Via", "JK's"], "inside", null), null);
  const [hit] = hitsOf([rule], [group(["JK's", "Lux Via"], "inside", null)]);
  assert.ok(hit);
  assert.equal(preferredIn(hit), null);
});
