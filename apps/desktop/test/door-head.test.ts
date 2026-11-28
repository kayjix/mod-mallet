// Tests of the first line of a spot of stacked doors: every door's line is
// there at once, so that pointing at a card never changes the layout.

import assert from "node:assert/strict";
import { test } from "node:test";
import { outcomeLines } from "../src/door-head.ts";
import { doorTexts } from "../src/door-texts.ts";
import type { DoorGroup, StackedDoor } from "../src/generated/rendered-report.ts";

const door = (plugin: string, localId: number, leadsBack: boolean): StackedDoor => ({
  front: false,
  leadsBack,
  leadsTo: {
    location: { type: "exterior", world: "SomeWorld", x: 4, y: -2 },
    door: { plugin: "Base.esm", localId: 0x99 },
  },
  name: "SomeGate",
  object: { plugin, localId },
  offset: 0,
  otherSideWalkable: true,
  plugin,
  suggested: false,
  walkable: true,
});

const group = (doors: StackedDoor[]): DoorGroup =>
  ({
    doors,
    flicker: false,
    plans: doors.map((kept) => ({
      changes: [],
      hide: doors.filter((other) => other !== kept).map((other) => other.object),
      keep: kept.object,
      lost: [],
    })),
  }) as unknown as DoorGroup;

test("each door of the spot gets its own line, in the doors' order", () => {
  const lines = outcomeLines(
    doorTexts.en,
    group([door("First Mod.esp", 1, true), door("Second Mod.esp", 2, false)]),
  );
  assert.deepEqual(lines, [
    { heading: "Door of First Mod kept:", text: "It leads to SomeWorld 4, -2 and back." },
    { heading: "Door of Second Mod kept:", text: "It leads to SomeWorld 4, -2." },
  ]);
});

test("a door without a plan keeps its place with no line", () => {
  const doors = [door("First Mod.esp", 1, true), door("Second Mod.esp", 2, true)];
  const spot = group(doors);
  spot.plans = spot.plans.slice(0, 1);
  const lines = outcomeLines(doorTexts.de, spot);
  assert.equal(lines.length, 2);
  assert.equal(lines[0]?.heading, "Tür von First Mod behalten:");
  assert.equal(lines[1], null);
});

test("the head's texts stay short in every language", () => {
  for (const d of Object.values(doorTexts)) {
    const line = `${d.intro(2)} ${d.ifKept("A Mod Name")} ${d.outcomeLeadsBack("SomeWorld 42, -25")}`;
    assert.ok(line.length <= 140, `${line.length}: ${line}`);
  }
});
