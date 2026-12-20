// Tests of how loud the suggestion about a mod that collides widely is
// (ADR 0043): where "bulk" turns into "remove", and what "keep" beats.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { RenderedFinding } from "../src/generated/rendered-report";
import { toneOf, wideFindings } from "../src/wide-tone.ts";

const wide = (id: string, args: Record<string, number>) =>
  ({ finding: { id, kind: "mods.collides-widely", args } }) as unknown as RenderedFinding;

test("half of the places clear is bulk, one less is remove", () => {
  assert.equal(toneOf(wide("a", { count: 10, clearCount: 5 })), "bulk");
  assert.equal(toneOf(wide("a", { count: 10, clearCount: 4 })), "remove");
  assert.equal(toneOf(wide("a", { count: 9, clearCount: 5 })), "bulk");
  assert.equal(toneOf(wide("a", { count: 9, clearCount: 4 })), "remove");
});

test("rooms of its own keep a mod, and no places means remove", () => {
  assert.equal(toneOf(wide("a", { count: 10, clearCount: 10, interiors: 1 })), "keep");
  assert.equal(toneOf(wide("a", { count: 0, clearCount: 0 })), "remove");
});

test("the loud ones come first, then the larger ones, and ignored ones are left out", () => {
  const found = wideFindings(
    [
      wide("keep", { count: 50, interiors: 1 }),
      wide("bulk", { count: 10, clearCount: 9 }),
      wide("small", { count: 3, clearCount: 0 }),
      wide("big", { count: 30, clearCount: 0 }),
      wide("hidden", { count: 99, clearCount: 0 }),
    ],
    new Set(["hidden"]),
  );
  assert.deepEqual(
    found.map((rendered) => rendered.finding.id),
    ["big", "small", "bulk", "keep"],
  );
});
