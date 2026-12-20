// Tests of the package that made the automatic run, the preferences and the
// patch list say what really happened: made-up books, choices and findings.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { Api } from "../src/api.ts";
import { automaticHooks } from "../src/automatic-hooks.ts";
import { findingsPlan } from "../src/automatic-plan.ts";
import { bookAfterInstall, decidePlaces } from "../src/automatic-steps.ts";
import { duelsOf } from "../src/book.ts";
import type { PatchBook, PatchWritten } from "../src/generated/patch-book.ts";
import type { Action, RenderedFinding, RenderedReport } from "../src/generated/rendered-report.ts";
import { layAfterMove } from "../src/relay-after.ts";

const written = { at: 1, mods: [] } as unknown as PatchWritten;
const book = {
  active: "p",
  patches: [{ id: "p", name: "Patch", decisions: {}, unticked: [] }],
} as unknown as PatchBook;

test("a patch is marked written only where the mod manager took the install", () => {
  for (const status of ["failed", "link-missing", "no-answer"]) {
    assert.equal(bookAfterInstall(book, "p", written, status), null);
  }
  for (const status of ["installing", "started", "applied"]) {
    const marked = bookAfterInstall(book, "p", written, status);
    assert.deepEqual(marked?.patches[0]?.written, written);
  }
  // The book given in is not changed.
  assert.equal(book.patches[0]?.written, undefined);
});

test("no choice of a duel is not a win for the first side", () => {
  assert.deepEqual(duelsOf({ "duel:a": null, "duel:b": "", "duel:c": "1", "duel:d": "0" }), [
    { id: "c", side: 1 },
    { id: "d", side: 0 },
  ]);
});

test("a failed read of the conflicts' points is reported as incomplete and never taken by itself", async () => {
  const api = {
    relayConflictPoints: () => Promise.reject(new Error("no")),
    pathBuild: () => Promise.resolve({ lost: [], quality: { tier: "good" } }),
    spotsReachRelaid: () => Promise.resolve(null),
  } as unknown as Api;
  const laid = await layAfterMove({
    api,
    place: "World",
    centre: [0, 0],
    parts: [{ object: { plugin: "A.esp", localId: 1 }, from: [0, 0, 0], offset: [1, 1, 0] }],
    conflicts: [],
    stacks: [],
    world: undefined,
    asked: [],
    stale: () => false,
    onArea: () => {},
  });
  assert.equal(laid?.incomplete, true);
  assert.equal(laid?.good, false);
});

test("the game's version is brought back for a kept mod, never where the kept side is the game", async () => {
  const before = automaticHooks.gameVersion;
  try {
    const run = async (keep: unknown) => {
      const asked: unknown[] = [];
      automaticHooks.gameVersion = (_passage, kept) => {
        asked.push(kept);
        return [];
      };
      let calls = 0;
      await decidePlaces(
        {} as Api,
        async (_api, input) => ({
          choices: input.choices,
          taken: [{ key: "k", keep, loser: "A.esp", gone: [], stays: [] } as never],
          left: [],
        }),
        {
          report: { map: { worlds: [] } } as unknown as RenderedReport,
          choices: {},
          rules: [],
          // The first call is for the rules (nothing to match), later ones see the place.
          clustersOf: (() => {
            calls += 1;
            return calls === 1 ? [] : [{ key: "k", spots: [], passage: { passage: {} } }];
          }) as never,
          survey: new Map(),
          modOf: (plugin: string) => plugin,
        },
      );
      return asked;
    };
    assert.deepEqual(await run(0), [0]);
    assert.deepEqual(await run("game"), []);
  } finally {
    automaticHooks.gameVersion = before;
  }
});

function finding(id: string, kind: string, actions: Action[] = []): RenderedFinding {
  return {
    finding: {
      id,
      kind,
      severity: "warning",
      confidence: "certain",
      actions,
      subject: {},
      args: {},
    },
    headline: id,
    actions: [],
  } as unknown as RenderedFinding;
}

test("a refused door merge and several plugins are left with their own reasons", () => {
  const { left } = findingsPlan(
    [
      finding("m", "doors.merge-refused"),
      finding("s", "plugins.switched-off-but-loaded", [
        { type: "disable-plugins", plugins: ["A.esp", "B.esp"] },
      ]),
    ],
    new Set(),
  );
  assert.deepEqual(
    left.map((item) => [item.id, item.why, item.step]),
    [
      ["m", "merge-refused", "places"],
      ["s", "several-plugins", "cleanup"],
    ],
  );
});
