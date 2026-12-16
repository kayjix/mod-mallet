// Tests of which tab lists a set.

import assert from "node:assert/strict";
import { test } from "node:test";
import { setInGroup } from "../src/catalogue-groups.ts";

test("a set is listed only under the tabs it fits", () => {
  const guard = { worn: ["helmet"], weapons: ["sword"], characters: 3 };
  assert.ok(setInGroup(guard, "weapons"));
  assert.ok(setInGroup(guard, "apparel"));
  assert.ok(setInGroup(guard, "characters"));
  assert.ok(!setInGroup(guard, "items"));
  assert.ok(!setInGroup(guard, "other"));
  const unworn = { worn: [], weapons: [], characters: 0 };
  assert.ok(!setInGroup(unworn, "apparel"));
  assert.ok(!setInGroup(unworn, "characters"));
});
