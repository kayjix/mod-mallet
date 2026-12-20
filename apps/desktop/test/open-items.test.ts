// Tests of what Mal speaks up about (ADR 0107): meshes between mods that
// lost places and nobody decided, patches that are not in the game, and a
// setup that changed since the scan. Made up: Old Town's mesh in Tamriel
// 6,1 undoes Patch Hub's.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { BookPatch, PatchBook } from "../src/generated/patch-book";
import type { ObjectRef, RenderedReport } from "../src/generated/rendered-report";
import {
  itemKey,
  MOST_AT_ONCE,
  type OpenInput,
  type OpenItem,
  openItemsOf,
  type PatchState,
  shownOf,
  sizeOf,
} from "../src/open-items.ts";
import type { Pair } from "../src/patch.ts";
import { pathBuildKey } from "../src/path-builds.ts";
import { LEAVE, pathFixKey } from "../src/paths-between.ts";
import { lostArea, relayBuild } from "../src/paths-relay.ts";

const NAVMESH = "skyrim.esm:00a1b3";

function lostPlace(id: number) {
  return {
    how: "door-unused" as const,
    destination: {
      object: { plugin: "Patch Hub.esp", localId: id },
      kind: "door" as const,
      name: "Door",
      position: [0, 0, 0] as [number, number, number],
    },
  };
}

/** A report with one broken mesh that lost `lost` places. */
function reportWith(lost: number, finding = "navmeshes.paths-broken:a"): RenderedReport {
  return {
    pathConflicts: [
      {
        navmesh: NAVMESH,
        place: "Tamriel 6,1",
        location: { type: "exterior", world: "Tamriel", x: 6, y: 1 },
        winner: "Old Town.esp",
        losers: ["Patch Hub.esp"],
        doorsCutOff: lost,
        finding,
        state: {
          type: "broken",
          loser: "Patch Hub.esp",
          lost: Array.from({ length: lost }, (_, index) => lostPlace(index + 1)),
        },
      },
    ],
  } as unknown as RenderedReport;
}

const crate: ObjectRef = { plugin: "Patch Hub.esp", localId: 0x10 };
const barrel: ObjectRef = { plugin: "Patch Hub.esp", localId: 0x11 };

const pair: Pair = {
  id: "collision:a",
  headline: "Crates",
  mods: ["Old Town", "Patch Hub"],
  sides: [
    { plugin: "Old Town.esp", objects: [] },
    { plugin: "Patch Hub.esp", objects: [crate, barrel] },
  ],
  suggested: null,
  spots: [],
};

function patch(over: Partial<BookPatch> = {}): BookPatch {
  return { id: "p1", name: "Mod Mallet Patch", decisions: { [pair.id]: "Patch Hub.esp" }, ...over };
}

function bookOf(...patches: BookPatch[]): PatchBook {
  return { patches, active: patches[0]?.id ?? "", pins: [] } as unknown as PatchBook;
}

function input(over: Partial<OpenInput> = {}): OpenInput {
  return {
    report: { pathConflicts: [] } as unknown as RenderedReport,
    book: bookOf(patch()),
    choices: {},
    ignored: new Set(),
    pairs: [pair],
    stateOf: () => "in-game",
    installedObjects: () => [crate, barrel],
    setupChanged: false,
    ...over,
  };
}

const kinds = (items: OpenItem[]) => items.map((item) => item.kind);

test("nothing is open where everything is decided and installed", () => {
  assert.deepEqual(openItemsOf(input()), []);
});

test("a broken mesh nobody decided is named with its places and the way to it", () => {
  const items = openItemsOf(input({ report: reportWith(3) }));
  assert.deepEqual(items, [{ kind: "paths", meshes: 1, places: 3, at: NAVMESH }]);
});

test("a mesh left on purpose, repaired or set aside is not open any more", () => {
  const report = reportWith(2);
  assert.deepEqual(openItemsOf(input({ report, choices: { [pathFixKey(NAVMESH)]: LEAVE } })), []);
  assert.deepEqual(
    openItemsOf(input({ report, ignored: new Set(["navmeshes.paths-broken:a"]) })),
    [],
  );
});

test("Mal's count leaves out a place laid anew in the patch, as the Paths list does", () => {
  const report = reportWith(3);
  const conflict = report.pathConflicts?.[0];
  assert.ok(conflict !== undefined);
  const lost = conflict.state.type === "broken" ? conflict.state.lost : [];
  const build = relayBuild(lostArea(conflict.location, lost));
  const kept = { [pathBuildKey(build)]: JSON.stringify(build) };
  assert.deepEqual(openItemsOf(input({ report, choices: kept })), []);
  // Another place laid anew does not settle this one.
  const other = relayBuild(lostArea({ type: "exterior", world: "Tamriel", x: 9, y: 9 }, lost));
  assert.equal(
    openItemsOf(input({ report, choices: { [pathBuildKey(other)]: JSON.stringify(other) } }))
      .length,
    1,
  );
});

test("a mesh that still works needs nothing", () => {
  const report = {
    pathConflicts: [{ ...reportWith(0).pathConflicts?.[0], state: { type: "changed" } }],
  } as unknown as RenderedReport;
  assert.deepEqual(openItemsOf(input({ report })), []);
});

test("where the paths were not read, a door cut off counts as a place lost", () => {
  const report = {
    pathConflicts: [
      { ...reportWith(0).pathConflicts?.[0], state: { type: "unchecked" }, doorsCutOff: 2 },
    ],
  } as unknown as RenderedReport;
  const [item] = openItemsOf(input({ report }));
  assert.equal(item?.kind === "paths" && item.places, 2);
});

test("a patch that does something and is not in the game is named", () => {
  const [item] = openItemsOf(input({ stateOf: (): PatchState => "not-installed" }));
  assert.deepEqual(item, {
    kind: "patch",
    patches: 1,
    name: "Mod Mallet Patch",
    id: "p1",
    state: "not-installed",
    missing: 0,
  });
});

test("an empty patch, a switched-off one and somebody else's are not nagged about", () => {
  const notInstalled = (): PatchState => "not-installed";
  assert.deepEqual(
    openItemsOf(input({ book: bookOf(patch({ decisions: {} })), stateOf: notInstalled })),
    [],
  );
  assert.deepEqual(
    openItemsOf(input({ book: bookOf(patch({ off: true })), stateOf: notInstalled })),
    [],
  );
  assert.deepEqual(
    openItemsOf(input({ book: bookOf(patch({ foreign: true })), stateOf: notInstalled })),
    [],
  );
  assert.deepEqual(openItemsOf(input({ book: null, stateOf: notInstalled })), []);
});

test("a patch in the game that lacks hidden objects says how many", () => {
  const installed = [crate];
  const [item] = openItemsOf(input({ installedObjects: () => installed }));
  assert.equal(item?.kind === "patch" && item.state, "behind");
  assert.equal(item?.kind === "patch" && item.missing, 1);
});

test("an unticked decision is not asked to be installed", () => {
  const unticked = patch({ unticked: [pair.id] });
  assert.deepEqual(
    openItemsOf(input({ book: bookOf(unticked), stateOf: () => "not-installed" })),
    [],
  );
});

test("several patches are one item that counts them", () => {
  const second = patch({ id: "p2", name: "Second" });
  const [item] = openItemsOf(
    input({ book: bookOf(patch(), second), stateOf: () => "not-installed" }),
  );
  assert.equal(item?.kind === "patch" && item.patches, 2);
  assert.equal(item?.kind === "patch" && item.name, "Mod Mallet Patch");
});

test("a changed setup advises a scan, after what is more pressing", () => {
  const items = openItemsOf(
    input({
      report: reportWith(1),
      stateOf: () => "not-installed",
      setupChanged: true,
    }),
  );
  assert.deepEqual(kinds(items), ["paths", "patch", "rescan"]);
});

test("an item put aside stays aside until it gets worse, and few are shown at once", () => {
  const items = openItemsOf(input({ report: reportWith(1), setupChanged: true }));
  const first = items[0] as OpenItem;
  const asideNow = new Map([[itemKey(first), sizeOf(first)]]);
  assert.deepEqual(kinds(shownOf(items, asideNow)), ["rescan"]);
  const worse = openItemsOf(input({ report: reportWith(4), setupChanged: true }));
  assert.deepEqual(kinds(shownOf(worse, asideNow)), ["paths", "rescan"]);
  const many = Array.from({ length: MOST_AT_ONCE + 2 }, () => ({ kind: "rescan" }) as OpenItem);
  assert.equal(shownOf(many, new Map()).length, MOST_AT_ONCE);
});

test("an item put aside does not come back when it gets smaller", () => {
  const big = openItemsOf(input({ report: reportWith(4) }));
  const first = big[0] as OpenItem;
  const asideNow = new Map([[itemKey(first), sizeOf(first)]]);
  const smaller = openItemsOf(input({ report: reportWith(2) }));
  assert.deepEqual(kinds(smaller), ["paths"]);
  assert.deepEqual(shownOf(smaller, asideNow), []);
});

test("a second patch that falls behind makes a put-aside item bigger", () => {
  const second = patch({ id: "p2", name: "Second Patch" });
  const behind = (missingOf: Record<string, number>) =>
    openItemsOf(
      input({
        book: bookOf(patch(), second),
        installedObjects: (each) => ((missingOf[each.id] ?? 0) === 0 ? [crate, barrel] : [crate]),
      }),
    )[0];
  const one = behind({ p1: 1 });
  const both = behind({ p1: 1, p2: 1 });
  assert.ok(one !== undefined && both !== undefined);
  assert.ok(sizeOf(both) > sizeOf(one));
});
