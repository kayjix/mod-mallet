// Tests of where the level of detail leaves its reduced objects out up
// close (ADR 0101), with a made-up place. Run by
// `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { clearedSquare, RealTops } from "../src/real-tops.ts";

const place = { centre: [70000, 46000] as [number, number], radius: 4096 };

test("once every model is there, the whole square read is cleared", () => {
  assert.deepEqual(clearedSquare(place, { done: 12, total: 12 }), [65904, 41904, 74096, 50096]);
});

test("while models are on their way, nothing is cleared as a whole", () => {
  assert.equal(clearedSquare(place, { done: 11, total: 12 }), null);
});

test("a place without models clears its square at once", () => {
  assert.deepEqual(clearedSquare(place, { done: 0, total: 0 }), [65904, 41904, 74096, 50096]);
});

/** A drawing context that only answers what {@link RealTops} asks of it. */
function stubContext(): WebGL2RenderingContext {
  const constants: Record<string, number> = {
    MAX_TEXTURE_SIZE: 0x0d33,
    VIEWPORT: 0x0ba2,
    FRAMEBUFFER_COMPLETE: 0x8cd5,
  };
  return new Proxy({} as WebGL2RenderingContext, {
    get(_, name) {
      if (typeof name === "string" && name in constants) {
        return constants[name];
      }
      if (name === "getParameter") {
        return (which: number) =>
          which === constants.VIEWPORT ? new Int32Array([0, 0, 800, 600]) : 4096;
      }
      if (name === "checkFramebufferStatus") {
        return () => constants.FRAMEBUFFER_COMPLETE;
      }
      return () => ({});
    },
  });
}

test("a square read with nothing in it clears its level of detail too", () => {
  // A mod removed everything there: no objects, and so no models to wait for.
  const tops = new RealTops(stubContext());
  const empty = {
    area: { ...place, world: "Tamriel", objects: [] },
    version: 1,
    progress: { done: 0, total: 0 },
    drawTops: () => {},
  } as unknown as Parameters<RealTops["update"]>[0];
  assert.deepEqual(tops.update(empty)?.cleared, [65904, 41904, 74096, 50096]);
});
