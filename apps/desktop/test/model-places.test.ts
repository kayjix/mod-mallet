// Where a model is used: the index of the setup where it can be read, else what the window has read.

import assert from "node:assert/strict";
import { describe, test } from "node:test";
import { placesToList } from "../src/model-places.ts";

const seen = [{ place: { type: "interior" as const, cell: "Read" }, count: 1 }];

describe("the places of a model", () => {
  test("come from the index of the whole setup, not from what was read", () => {
    const found = placesToList(
      {
        placeCount: 70,
        places: [{ place: { type: "exterior", world: "Tamriel", x: 1, y: 2 }, count: 9 }],
      },
      seen,
    );
    assert.equal(found.complete, true);
    assert.equal(found.total, 70);
    assert.deepEqual(found.places, [
      { place: { type: "exterior", world: "Tamriel", x: 1, y: 2 }, count: 9 },
    ]);
  });

  test("a model nobody uses is complete with nothing", () => {
    const found = placesToList({ placeCount: 0, places: [] }, seen);
    assert.deepEqual(found, { places: [], total: 0, complete: true });
  });

  test("fall back on the places read where the index cannot be read", () => {
    const found = placesToList(null, seen);
    assert.deepEqual(found, { places: seen, total: 1, complete: false });
  });
});
