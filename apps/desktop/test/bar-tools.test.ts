// Tests of "Tools each view keeps" (rules T1 to T6 in
// docs/src/features/3d-interaction.md): the tools of each 3D view's bar as a
// pure function of the view's state. Removing or doubling a tool fails here.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  type BarToolId,
  compareBarTools,
  pathsPageTools,
  type ReliefBar,
  reliefBarTools,
} from "../src/bar-tools.ts";

/** A room view at rest: objects picked, no floors, a cut, no page tools. */
const room: ReliefBar = {
  room: true,
  editTargetAvailable: false,
  target: "objects",
  withObjects: true,
  floors: 0,
  pageTools: false,
};

/** The open world's relief at rest, with objects near and paths shown. */
const map: ReliefBar = {
  room: false,
  editTargetAvailable: false,
  target: "objects",
  withObjects: true,
  floors: 0,
  pageTools: false,
};

const unique = (tools: readonly string[]) => new Set(tools).size === tools.length;

test("T1 map 3D relief: its tools, once each, in order", () => {
  const tools = reliefBarTools({ ...map, pageTools: true });
  assert.deepEqual(tools, [
    "ring",
    "wand",
    "selection",
    "page",
    "cut",
    "trees",
    "names",
    "actions",
    "markings",
  ]);
  assert.ok(unique(tools));
});

test("T1 room view: its tools, once each, in order", () => {
  assert.deepEqual(reliefBarTools(room), [
    "ring",
    "wand",
    "selection",
    "cut",
    "trees",
    "names",
    "actions",
    "markings",
  ]);
});

test("T1 Paths outside: the page's mode and menu, the cut, the one sit switch", () => {
  const tools = reliefBarTools({ ...map, editTargetAvailable: true, pageTools: true });
  assert.deepEqual(tools, [
    "ring",
    "edit-target",
    "wand",
    "selection",
    "page",
    "cut",
    "trees",
    "names",
    "actions",
    "markings",
  ]);
  assert.deepEqual(pathsPageTools(true), ["paths-mode", "paths-display"]);
  assert.deepEqual(pathsPageTools(false), ["paths-mode"]);
});

test("T1 Paths in a room, on two floors: floors stand before the page's tools, the cut after", () => {
  assert.deepEqual(
    reliefBarTools({ ...room, editTargetAvailable: true, pageTools: true, floors: 3 }),
    [
      "ring",
      "edit-target",
      "wand",
      "selection",
      "floors",
      "page",
      "cut",
      "trees",
      "names",
      "actions",
      "markings",
    ],
  );
});

test("T1 Map collisions stage: the page's pin and undo come with the view's tools", () => {
  const tools = reliefBarTools({ ...room, pageTools: true });
  assert.ok(tools.includes("page"));
  assert.ok(unique(tools));
  assert.deepEqual(
    reliefBarTools({ ...map, pageTools: true }).filter((id) => id === "page"),
    ["page"],
  );
});

test("T1 Compare stage: wand, selection, trees, names, the one sit switch, markings, then the page's", () => {
  assert.deepEqual(compareBarTools({ pageTools: false }), [
    "wand",
    "selection",
    "trees",
    "names",
    "actions",
    "markings",
  ]);
  assert.deepEqual(compareBarTools({ pageTools: true }).at(-1), "page");
});

test("T2 the cut has a button wherever there is something to cut, whatever the page adds", () => {
  for (const target of ["objects", "paths"] as const) {
    for (const pageTools of [false, true]) {
      const tools = reliefBarTools({ ...room, target, pageTools });
      assert.ok(tools.includes("cut"), `${target} ${pageTools}`);
      assert.ok(!pathsPageTools(true).includes("cut" as never));
    }
  }
  // The map keeps the button even where there is nothing to cut (the view disables it).
  assert.ok(reliefBarTools(map).includes("cut"));
  // The compare stage has no paths with heights to cut: its bar has no cut, by design.
});

test("T3 one switch for the places where characters sit, lean, sleep or work, in every bar", () => {
  const bars: BarToolId[][] = [
    reliefBarTools(room),
    reliefBarTools({ ...room, pageTools: true, floors: 2, target: "paths" }),
    reliefBarTools(map),
    reliefBarTools({ ...map, pageTools: true, editTargetAvailable: true }),
    compareBarTools({ pageTools: true }),
  ];
  for (const bar of bars) {
    assert.equal(bar.filter((id) => id === "actions").length, 1);
  }
  // What the paths page adds is its mode and its menu of nets, never a sit switch.
  for (const id of [...pathsPageTools(true), ...pathsPageTools(false)]) {
    assert.ok(id === "paths-mode" || id === "paths-display");
  }
});

test("T4 the floor switch shows in a room with two or more floors, whatever else is on", () => {
  for (const target of ["objects", "paths"] as const) {
    for (const pageTools of [false, true]) {
      assert.ok(reliefBarTools({ ...room, target, pageTools, floors: 2 }).includes("floors"));
      assert.ok(!reliefBarTools({ ...room, target, pageTools, floors: 1 }).includes("floors"));
      assert.ok(!reliefBarTools({ ...map, target, pageTools, floors: 2 }).includes("floors"));
    }
  }
});

test("T5 wand and selection belong to objects, the path tools to paths, never both", () => {
  const objects = reliefBarTools({ ...room, target: "objects" });
  const paths = reliefBarTools({ ...room, target: "paths" });
  assert.ok(objects.includes("wand") && !objects.includes("path-tools"));
  assert.ok(paths.includes("path-tools") && !paths.includes("wand"));
  assert.ok(!paths.includes("selection"));
});

test("T6 the ring first, the markings last, in the views that have a ring", () => {
  for (const bar of [reliefBarTools(room), reliefBarTools(map)]) {
    assert.equal(bar[0], "ring");
    assert.equal(bar.at(-1), "markings");
  }
});
