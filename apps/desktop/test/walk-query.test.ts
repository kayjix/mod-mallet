// Tests how the paths characters walk on are asked: a failed asking rejects
// and is asked again next time, it is never "nobody walks here".

import assert from "node:assert/strict";
import { test } from "node:test";
import type { Api } from "../src/api";
import { walkedOn } from "../src/walk-query.ts";

const one = { id: { plugin: "Walls.esp", localId: 1 } };
const two = { id: { plugin: "Walls.esp", localId: 2 } };

function apiOf(answer: () => unknown, calls: string[] = []): Api {
  return {
    hiddenWalkways: async (place: string) => {
      calls.push(place);
      return answer();
    },
  } as unknown as Api;
}

test("a setup that could not be read rejects, and the next asking asks again", async () => {
  const calls: string[] = [];
  await assert.rejects(
    walkedOn(
      apiOf(() => null, calls),
      "Cell One",
      null,
      [one, two],
    ),
  );
  await assert.rejects(
    walkedOn(
      apiOf(() => {
        throw new Error("down");
      }, calls),
      "Cell One",
      null,
      [one],
    ),
  );
  assert.equal(calls.length, 2, "a failure is not kept");
  const found = {
    walkways: [{ used: true, object: { plugin: "Walls.esp", localId: 1 }, triangles: 7 }],
  };
  const walked = await walkedOn(
    apiOf(() => found, calls),
    "Cell One",
    null,
    [one, two],
  );
  assert.deepEqual([...walked], [["walls.esp:1", 7]]);
  assert.equal(calls.length, 3);
});

test("one failed square fails the whole asking, though others answered", async () => {
  const far = {
    id: { plugin: "Walls.esp", localId: 3 },
    position: [9000, 9000, 0] as [number, number, number],
  };
  const near = {
    id: { plugin: "Walls.esp", localId: 4 },
    position: [10, 10, 0] as [number, number, number],
  };
  let count = 0;
  const api = apiOf(() => {
    count += 1;
    return count === 1 ? { walkways: [] } : null;
  });
  await assert.rejects(walkedOn(api, "Outside", [0, 0], [near, far]));
});

test("an answer is kept per place and object, and walkways of a replaced version do not count", async () => {
  const calls: string[] = [];
  const found = {
    walkways: [
      { used: false, object: { plugin: "Walls.esp", localId: 1 }, triangles: 5 },
      { used: true, object: { plugin: "walls.esp", localId: 2 }, triangles: 3 },
    ],
  };
  const api = apiOf(() => found, calls);
  const first = await walkedOn(api, "Cell Two", null, [one, two]);
  assert.deepEqual([...first], [["walls.esp:2", 3]]);
  await walkedOn(api, "Cell Two", null, [one, two]);
  assert.equal(calls.length, 1, "asked once");
});
