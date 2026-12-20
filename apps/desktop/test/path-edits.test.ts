// Tests the edits of the paths by hand (ADR 0098): kept as `pathedit:`
// choices in the order they were made, undone by taking the choice back,
// checked after the earlier edits only, and carried into the patch's
// plugin of paths.
//
// Made up: two edits in Tamriel 6,1.

import assert from "node:assert/strict";
import { test } from "node:test";
import { decisionsOf } from "../src/decisions.ts";
import { pathEditTexts } from "../src/path-edit-texts.ts";
import {
  attachDoor,
  block,
  checkPathEdit,
  connectEdges,
  fill,
  newPathEdit,
  type PathEdit,
  pathEdge,
  pathEditKey,
  pathEditsOf,
  pathTriangle,
  readPathEdit,
  withoutPathEdit,
  withPathEdit,
} from "../src/path-edits.ts";

const location = { type: "exterior", world: "Tamriel", x: 6, y: 1 } as const;

test("edits are kept in the order they were made and undone one by one", () => {
  const first = newPathEdit(
    connectEdges(pathEdge("skyrim.esm:00a1b3", 4, 1), pathEdge("skyrim.esm:00a1b4", 0, 2)),
    location,
    {},
    1000,
    () => 0.5,
  );
  let choices = withPathEdit({ "spot:x": "A.esp" }, first);
  // Made in the same millisecond, the next still comes after it.
  const second = newPathEdit(
    block([pathTriangle("skyrim.esm:00a1b3", 7)]),
    location,
    choices,
    1000,
  );
  assert.equal(second.order, 1001);
  assert.notEqual(second.id, first.id);
  choices = withPathEdit(choices, second);
  assert.deepEqual(pathEditsOf(choices), [first, second]);
  assert.deepEqual(readPathEdit(choices[pathEditKey(first.id)]), first);
  assert.equal(readPathEdit("leave"), null);
  assert.equal(readPathEdit('{"id":1}'), null);

  // The decisions snapshot asks and changes the same.
  const decisions = decisionsOf({ choices, spots: new Map() });
  assert.deepEqual(decisions.pathEdits(), [first, second]);
  const undone = decisions.undoPathEdit(first.id);
  assert.deepEqual(pathEditsOf(undone), [second]);
  assert.equal(undone["spot:x"], "A.esp");
  assert.deepEqual(withoutPathEdit(undone, second.id), { "spot:x": "A.esp" });
});

test("an edit is checked after the earlier edits only", async () => {
  const at = (order: number, id: string): PathEdit => ({
    id,
    order,
    location,
    tool: attachDoor({ plugin: "House.esp", localId: 0x800 }),
  });
  let choices = {};
  for (const edit of [at(1, "a"), at(2, "b"), at(3, "c")]) {
    choices = withPathEdit(choices, edit);
  }
  const asked: string[][] = [];
  const api = {
    pathEdit: (_edit: PathEdit, earlier: PathEdit[]) => {
      asked.push(earlier.map((other) => other.id));
      return Promise.resolve(null);
    },
  };
  await checkPathEdit(api, at(2, "b"), choices);
  await checkPathEdit(api, at(4, "d"), choices);
  assert.deepEqual(asked, [["a"], ["a", "b", "c"]]);
});

test("an outline is kept in whole game units", () => {
  assert.deepEqual(
    fill([
      [0.4, 1.6, 2],
      [10, 0, 0],
      [0, 10, 0],
    ]),
    {
      type: "fill",
      outline: [
        [0, 2, 2],
        [10, 0, 0],
        [0, 10, 0],
      ],
    },
  );
});

test("every refusal is told in every language", () => {
  for (const texts of Object.values(pathEditTexts)) {
    const told = texts.refused({ type: "too-large", size: 3000, most: 2048 });
    assert.match(told, /3000/);
    assert.ok(texts.refused({ type: "overlaps", count: 2 }).includes("2"));
  }
});

test("an edit of an unknown kind is not read", () => {
  const stored = (type: string) =>
    JSON.stringify({
      id: "a",
      order: 1,
      location: { type: "interior", cell: "Hall" },
      tool: { type },
    });
  assert.notEqual(readPathEdit(stored("block")), null);
  assert.equal(readPathEdit(stored("teleport")), null);
  assert.equal(readPathEdit(JSON.stringify({ id: "a", order: 1, location: {}, tool: {} })), null);
});

test("an edit without a real place is not read, so the patch list cannot trip over it", () => {
  const stored = (location: unknown) =>
    JSON.stringify({ id: "a", order: 1, location, tool: { type: "block" } });
  assert.equal(readPathEdit(stored(null)), null);
  assert.equal(readPathEdit(stored({})), null);
  assert.equal(readPathEdit(stored({ type: "exterior", world: "W", x: "1", y: 2 })), null);
  assert.notEqual(readPathEdit(stored({ type: "exterior", world: "W", x: 1, y: 2 })), null);
});
