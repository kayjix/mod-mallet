// Tests of how the paths mode tells the ways characters walk apart and
// counts them (ADR 0106), with a made-up answer of the engine: no view, no
// game files. Run by `npm test --workspace apps/desktop`.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { AreaRoutes } from "../src/generated/area-routes";
import { changedRoutes, countRoutes, halfway, routeStyle } from "../src/routes-view.ts";

/** A made-up answer: a door, a bed, a forge and two markers. */
function answer(): AreaRoutes {
  const stop = (localId: number, kind: AreaRoutes["stops"][number]["kind"]) => ({
    object: { plugin: "Skyrim.esm", localId },
    kind,
    name: null,
    position: [0, 0, 0] as [number, number, number],
  });
  const route = (
    kind: AreaRoutes["routes"][number]["kind"],
    to: number,
    state: AreaRoutes["routes"][number]["state"],
  ) => ({
    kind,
    from: 0,
    to,
    state,
    metres: 10,
    afterMetres: state === "longer" ? 40 : null,
    lines: [
      [
        [0, 0, 0],
        [100, 0, 0],
      ] as [number, number, number][],
    ],
    after: null,
  });
  return {
    place: "Tamriel",
    stops: [stop(1, "door"), stop(2, "sleep"), stop(3, "work"), stop(4, "marker"), stop(5, "door")],
    routes: [
      route("between", 4, "same"),
      route("to-place", 1, "longer"),
      route("to-place", 2, "broken"),
      route("patrol", 3, "new"),
    ],
    leftOut: 0,
    changed: true,
  };
}

test("a way is coloured by what it leads to", () => {
  const routes = answer();
  assert.deepEqual(
    routes.routes.map((route) => routeStyle(route, routes.stops)),
    ["between", "sleep", "work", "patrol"],
  );
});

test("the ways are counted by kind and by what the choices do", () => {
  const counts = countRoutes(answer());
  assert.equal(counts.styles.between, 1);
  assert.equal(counts.styles.sleep, 1);
  assert.equal(counts.styles.patrol, 1);
  assert.deepEqual([counts.longer, counts.broken, counts.new], [1, 1, 1]);
});

test("the changed ways are named broken first", () => {
  assert.deepEqual(
    changedRoutes(answer()).map((route) => route.state),
    ["broken", "longer", "new"],
  );
});

test("the middle of a way lies halfway along all its lines", () => {
  assert.deepEqual(
    halfway([
      [
        [0, 0, 0],
        [100, 0, 0],
      ],
      [
        [500, 0, 0],
        [500, 300, 0],
      ],
    ]),
    [500, 100, 0],
  );
  assert.equal(halfway([]), null);
});
