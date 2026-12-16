// Tests of the tabs of a mod's side panel with a made-up mod: which tabs
// there are, how many each holds, and which one opens first.

import assert from "node:assert/strict";
import { test } from "node:test";
import type { RenderedDuel, RenderedFinding } from "../src/generated/rendered-report";
import {
  duelTopicIndexes,
  findingsCount,
  firstTab,
  type ModState,
  overriddenCount,
  tabsOf,
} from "../src/mod-state.ts";

const finding = (id: string) => ({ finding: { id } }) as unknown as RenderedFinding;

const duel = (...topics: string[]) =>
  ({ duel: { id: "d", topics: topics.map((topic) => ({ topic })) } }) as unknown as RenderedDuel;

const state = (over: Partial<ModState> = {}): ModState => ({
  info: { mod: { id: "m", name: "Mod" } } as ModState["info"],
  problems: [],
  advice: [],
  overridden: [],
  duels: [],
  collisions: [],
  openSpots: 0,
  crash: false,
  ...over,
});

const none = new Set<RenderedFinding>();

test("a mod with nothing about it has empty lists and opens on the findings", () => {
  const mod = state();
  const tabs = tabsOf(mod, none, { dependencies: true });
  assert.deepEqual(
    tabs.map((tab) => tab.id),
    ["findings", "collisions", "overridden", "dependencies"],
  );
  assert.equal(firstTab(tabs, mod), "findings");
});

test("the dependencies tab is there only where the load order is known", () => {
  const tabs = tabsOf(state(), none, { dependencies: false });
  assert.equal(
    tabs.some((tab) => tab.id === "dependencies"),
    false,
  );
});

test("the trouble tab is there only where the scan reported trouble for the mod", () => {
  const mod = state({ trouble: { grade: "minor" } as ModState["trouble"] });
  const tabs = tabsOf(mod, none, { dependencies: false });
  assert.equal(tabs.at(-1)?.id, "trouble");
});

test("what is said above the tabs is not counted in them", () => {
  const lead = finding("still");
  const mod = state({ problems: [lead, finding("a")], advice: [finding("b")] });
  assert.equal(findingsCount(mod, new Set([lead])), 2);
  assert.equal(findingsCount(mod, none), 3);
});

test("collisions are counted by their places", () => {
  const mod = state({
    collisions: [
      { other: "A", spots: [{}, {}] as never, open: 1, kinds: {} as never },
      { other: "B", spots: [{}] as never, open: 0, kinds: {} as never },
    ],
  });
  const tabs = tabsOf(mod, none, { dependencies: false });
  assert.equal(tabs.find((tab) => tab.id === "collisions")?.count, 3);
  assert.equal(firstTab(tabs, mod), "collisions");
});

test("the objects of two plugins are not what a duel says is overridden", () => {
  const two = duel("textures", "objects", "contained", "meshes");
  assert.deepEqual(duelTopicIndexes(two), [0, 3]);
  const mod = state({ duels: [two], overridden: [finding("x")] });
  assert.equal(overriddenCount(mod), 3);
});

test("notable or severe trouble opens the trouble report first", () => {
  const notable = state({
    problems: [finding("a")],
    trouble: { grade: "notable" } as ModState["trouble"],
  });
  assert.equal(firstTab(tabsOf(notable, none, { dependencies: true }), notable), "trouble");
  const fine = state({
    problems: [finding("a")],
    trouble: { grade: "fine" } as ModState["trouble"],
  });
  assert.equal(firstTab(tabsOf(fine, none, { dependencies: true }), fine), "findings");
});
