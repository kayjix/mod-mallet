// Tests of the mods of which little is left after the decisions: a mod is
// matched to its plugins by name, exactly. Made up.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { RenderedReport } from "../src/generated/rendered-report";
import { leftoversOf } from "../src/mod-leftovers.ts";

function report(plugins: string[], mod: string, total: number): RenderedReport {
  return {
    map: { spots: [{ parts: plugins.map((plugin) => ({ plugin })) }] },
    findings: [{ finding: { kind: "mods.collides-widely", args: { mod, total, interiors: 0 } } }],
  } as unknown as RenderedReport;
}

const gone = (plugin: string, count: number) =>
  new Set(Array.from({ length: count }, (_, index) => `${plugin}:${index}`));

test("a mod is matched to the plugin of the same name, whatever the case or ending", () => {
  const found = leftoversOf(
    report(["Stone Bridges.esp"], "stone-bridges", 20),
    gone("stone bridges.esp", 19),
  );
  assert.deepEqual(found, [{ mod: "stone-bridges", total: 20, left: 1 }]);
});

test("a name that only contains the other is not the same mod", () => {
  const longer = leftoversOf(report(["Bridges.esp"], "Stone Bridges", 20), gone("bridges.esp", 19));
  assert.deepEqual(longer, []);
  const shorter = leftoversOf(
    report(["Stone Bridges Extra.esp"], "Stone Bridges", 20),
    gone("stone bridges extra.esp", 19),
  );
  assert.deepEqual(shorter, []);
});

test("a mod of which nothing is hidden is not named", () => {
  assert.deepEqual(leftoversOf(report(["Roads.esp"], "Roads", 20), new Set()), []);
});
