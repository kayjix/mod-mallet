// Tests of the check list for the game (package 9.1), with a made-up setup.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  checkedDecisions,
  checkedPlaces,
  checkListOf,
  checksWanted,
  consoleCommand,
  latestCheck,
  stateOfRow,
  summaryOf,
  withCheck,
  withoutCheck,
  withTakenBack,
  worldOfCell,
} from "../src/game-check.ts";
import type { BookPatch } from "../src/generated/patch-book";
import type { Patch, RenderedReport } from "../src/generated/rendered-report";

const obj = (plugin: string, localId: number) => ({ plugin, localId });

const spot = (
  finding: string,
  location: unknown,
  objects: { plugin: string; localId: number }[],
  doors = false,
) => ({
  finding,
  location,
  objects: "x",
  console: "",
  parts: objects.map((object) => ({
    object,
    plugin: object.plugin,
    name: "Thing",
    hideable: true,
    suggested: false,
  })),
  doors: doors ? { doors: [] } : null,
});

const OUT = { type: "exterior", world: "Tamriel", x: 8, y: -4 };
const IN = { type: "interior", cell: "WhiterunBanneredMare" };

function report(): RenderedReport {
  return {
    map: {
      worlds: [{ name: "Tamriel" }],
      spots: [
        spot("f1", OUT, [obj("a.esp", 1), obj("b.esp", 2)]),
        spot("f2", IN, [obj("a.esp", 3), obj("b.esp", 4)], true),
      ],
    },
  } as unknown as RenderedReport;
}

const written = (): Patch =>
  ({
    name: "Roads",
    parts: [{ plugin: "a.esp", against: "b.esp", objects: [obj("a.esp", 1), obj("a.esp", 3)] }],
    moves: {
      moves: [
        {
          object: obj("c.esp", 9),
          cell: null,
          from: [8 * 4096 + 5, -4 * 4096 + 7, 0],
          offset: [1, 0, 0],
          turn: 0,
        },
        {
          object: obj("Skyrim.esm", 5),
          cell: "Riften",
          from: [0, 0, 0],
          offset: [0, 0, 0],
          turn: 0,
          restore: "Old.esp",
        },
      ],
    },
    repairs: {
      places: [
        {
          place: "Tamriel",
          centre: [8 * 4096 + 2048, -4 * 4096 + 2048],
          navmeshes: [],
          every: true,
        },
        { place: "WhiterunBanneredMare", centre: null, navmeshes: [], doors: [{}, {}] },
      ],
      between: [],
      edits: [],
      builds: [],
    },
  }) as unknown as Patch;

const ticked = {
  f1: "a.esp",
  "spot:f2|zzz": "a.esp",
  "move:c.esp|9": JSON.stringify({
    dx: 1,
    dy: 0,
    dz: 0,
    rz: 0,
    at: [8 * 4096 + 5, -4 * 4096 + 7, 0],
    cell: null,
  }),
};

const patch = (checks?: BookPatch["checks"]): BookPatch => ({
  id: "p",
  name: "Roads",
  decisions: ticked,
  checks,
});

test("one row per place, sorted, with the console command", () => {
  const rows = checkListOf(report(), written(), ticked);
  assert.deepEqual(
    rows.map((row) => [row.key, row.command]),
    [
      ["cell:Riften", "coc Riften"],
      ["Tamriel|8,-4", "cow Tamriel 8 -4"],
      ["cell:WhiterunBanneredMare", "coc WhiterunBanneredMare"],
    ],
  );
});

test("a row lists what the patch did there, in a fixed order", () => {
  const rows = checkListOf(report(), written(), ticked);
  const outside = rows.find((row) => row.key === "Tamriel|8,-4");
  assert.deepEqual(outside?.changes, [
    { kind: "hidden", count: 1 },
    { kind: "moved", count: 1 },
    { kind: "pathsRepaired", count: 1 },
  ]);
  const inside = rows.find((row) => row.key === "cell:WhiterunBanneredMare");
  assert.deepEqual(inside?.changes, [
    { kind: "doors", count: 1 },
    { kind: "doorPaths", count: 2 },
  ]);
  assert.deepEqual(rows.find((row) => row.key === "cell:Riften")?.changes, [
    { kind: "restored", count: 1 },
  ]);
});

test("a move outside without a spot is placed by its position and the main world", () => {
  const rows = checkListOf(
    { map: { worlds: [{ name: "Tamriel" }], spots: [] } } as unknown as RenderedReport,
    written(),
    ticked,
  );
  assert.ok(rows.some((row) => row.key === "Tamriel|8,-4" && row.changes[0]?.kind === "moved"));
});

test("a place from a negative position rounds down", () => {
  assert.equal(consoleCommand({ type: "exterior", world: "W", x: -1, y: 0 }), "cow W -1 0");
  const moved = {
    ...written(),
    parts: [],
    repairs: null,
    moves: {
      moves: [
        { object: obj("c.esp", 1), cell: null, from: [-1, -4097, 0], offset: [1, 0, 0], turn: 0 },
      ],
    },
  } as unknown as Patch;
  const rows = checkListOf(
    { map: { worlds: [], spots: [] } } as unknown as RenderedReport,
    moved,
    {},
  );
  assert.equal(rows[0]?.key, "Tamriel|-1,-2");
});

test("decisions are matched to the places they change", () => {
  const rows = checkListOf(report(), written(), ticked);
  assert.deepEqual(rows.find((row) => row.key === "Tamriel|8,-4")?.decisions, [
    "f1",
    "move:c.esp|9",
  ]);
  // A spot key is made by the engine from the finding and its parts, so a made-up key matches nothing.
  assert.deepEqual(rows.find((row) => row.key === "cell:WhiterunBanneredMare")?.decisions, []);
});

test("nothing written, nothing to check", () => {
  const nothing = { name: "x", parts: [], moves: null, repairs: null } as unknown as Patch;
  assert.deepEqual(checkListOf(report(), nothing, {}), []);
});

test("a result is kept per place and goes stale when the changes differ", () => {
  const rows = checkListOf(report(), written(), ticked);
  const row = rows[0];
  assert.ok(row);
  assert.equal(stateOfRow(row, patch()).status, "open");
  const fine = withCheck(patch(), row, true, "  looks good  ", 1000);
  assert.equal(stateOfRow(row, fine).status, "fine");
  assert.equal(fine.checks?.[row.key]?.note, "looks good");
  const changed = { ...row, signature: `${row.signature},hidden:2` };
  assert.equal(stateOfRow(changed, fine).status, "stale");
  const no = withCheck(patch(), row, false, "", 2000);
  assert.equal(stateOfRow(row, no).status, "notFine");
  assert.equal(no.checks?.[row.key]?.note, undefined);
  assert.deepEqual(summaryOf(rows, no), { total: 3, fine: 0, notFine: 1, open: 2 });
  assert.deepEqual(summaryOf(rows, fine), { total: 3, fine: 1, notFine: 0, open: 2 });
});

test("looking again forgets the result; taking back unticks the decisions", () => {
  const rows = checkListOf(report(), written(), ticked);
  const row = rows.find((each) => each.key === "Tamriel|8,-4");
  assert.ok(row);
  const no = withCheck(patch(), row, false, "floats", 5);
  assert.deepEqual(withoutCheck(no, row.key).checks, {});
  const back = withTakenBack({ ...no, unticked: ["other"] }, row);
  assert.deepEqual(back.unticked, ["other", "f1", "move:c.esp|9"]);
  assert.equal(back.checks?.[row.key], undefined);
});

test("only confirmed places confirm their decisions", () => {
  const rows = checkListOf(report(), written(), ticked);
  const row = rows.find((each) => each.key === "Tamriel|8,-4");
  assert.ok(row);
  const fine = withCheck(patch(), row, true, "", 77);
  const found = checkedDecisions(rows, fine);
  assert.equal(found.get("f1"), 77);
  assert.equal(found.size, 2);
  assert.equal(checkedDecisions(rows, withCheck(patch(), row, false, "", 1)).size, 0);
});

test("a passage shows the latest day any of its spots was found fine", () => {
  const days = new Map([
    ["spot:a", 1000],
    ["spot:b", 3000],
  ]);
  assert.equal(latestCheck(days, ["spot:a", "spot:b", "spot:c"]), 3000);
  assert.equal(latestCheck(days, ["spot:c"]), null);
  assert.equal(latestCheck(days, []), null);
});

test("an exterior move gets the world its cell lies in, not Tamriel by assumption", () => {
  const cell = (x: number, y: number, owners: number[], objects = 1) => ({ x, y, owners, objects });
  const setup = {
    map: {
      owners: ["Mod C", "Other"],
      worlds: [
        { name: "Tamriel", main: true, cells: [cell(1, 1, [1], 9)] },
        { name: "ModLand", cells: [cell(8, -4, [0], 3), cell(1, 1, [0], 2)] },
        { name: "Bigger", cells: [cell(8, -4, [1], 50)] },
      ],
      spots: [],
    },
  } as unknown as RenderedReport;
  const modOf = (plugin: string) => (plugin === "c.esp" ? "Mod C" : plugin);
  const rows = checkListOf(setup, written(), {}, modOf);
  // The move's object belongs to Mod C, which places objects in ModLand's cell.
  assert.ok(rows.some((row) => row.command === "cow ModLand 8 -4"));
  // Without knowing the mod, the world with most objects there wins.
  const unknown = checkListOf(setup, written(), {});
  assert.ok(unknown.some((row) => row.command === "cow Bigger 8 -4"));
  assert.equal(worldOfCell(setup, 1, 1), "Tamriel");
  // A cell nobody placed anything in: the world whose bounds hold it, else the main world.
  const bounded = {
    map: {
      owners: [],
      worlds: [
        { name: "Tamriel", main: true, cells: [] },
        { name: "Small", cells: [], bounds: { west: 0, east: 3, south: 0, north: 3 } },
      ],
      spots: [],
    },
  } as unknown as RenderedReport;
  assert.equal(worldOfCell(bounded, 2, 2), "Small");
  assert.equal(worldOfCell(bounded, 40, 40), "Tamriel");
});

test("objects hidden on their own that no spot places get a row per mod, without a command", () => {
  const own = {
    ...written(),
    parts: [{ plugin: "d.esp", against: "", objects: [obj("d.esp", 7), obj("d.esp", 8)] }],
  } as unknown as Patch;
  const choices = { "object:d.esp|7": "d.esp", "object:d.esp|8": "d.esp" };
  const rows = checkListOf(report(), own, choices);
  const row = rows.find((each) => each.key === "objects:d.esp");
  assert.ok(row !== undefined);
  assert.equal(row.command, "");
  assert.deepEqual(row.changes, [{ kind: "hidden", count: 2 }]);
  assert.deepEqual(row.decisions, ["object:d.esp|7", "object:d.esp|8"]);
  // Taken back, both decisions are unticked and nothing is left to find fine.
  const back = withTakenBack(patchWith(choices), row);
  assert.deepEqual(back.unticked, ["object:d.esp|7", "object:d.esp|8"]);
});

function patchWith(decisions: Record<string, string | null>): BookPatch {
  return { id: "p", name: "Roads", decisions };
}

test("a place found fine is known by its place key, not only by its decisions", () => {
  const rows = checkListOf(report(), written(), ticked);
  const row = rows.find((each) => each.key === "Tamriel|8,-4");
  assert.ok(row);
  const found = checkedPlaces(rows, withCheck(patch(), row, true, "", 77));
  assert.equal(found.get("Tamriel|8,-4"), 77);
  assert.equal(found.size, 1);
  assert.equal(checkedPlaces(rows, withCheck(patch(), row, false, "", 1)).size, 0);
});

test("no check list before a scan has a report, whatever the patch holds", () => {
  // The overview asked a made-up report without mods whether the patch was
  // in the game, and the whole window went blank (0.13.0).
  const checked = patch({ "Tamriel 5,-2": { fine: true, day: 20261218 } } as BookPatch["checks"]);
  assert.equal(checksWanted(null, checked, "checked"), false);
  assert.equal(checksWanted(null, checked, "installed"), false);
  assert.equal(checksWanted(null, undefined, "installed"), false);
  const standIn = { findings: [], map: { spots: [] } } as unknown as RenderedReport;
  assert.equal(checksWanted(standIn, { ...checked, checks: undefined }, "installed"), false);
});

test("a patch with checks wants its list once there is a report", () => {
  const report = { mods: [], findings: [], map: { spots: [] } } as unknown as RenderedReport;
  const checked = patch({ "Tamriel 5,-2": { fine: true, day: 20261218 } } as BookPatch["checks"]);
  assert.equal(checksWanted(report, checked, "checked"), true);
  assert.equal(checksWanted(report, patch(), "checked"), false);
  assert.equal(checksWanted(report, checked, "installed"), false);
});
