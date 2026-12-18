// Tests of the achievements' rules (package 19): what earns each one, what
// is remembered between runs, the events from outside, and the skins.

import assert from "node:assert/strict";
import { test } from "node:test";
import { achievementText, skinNames } from "../src/achievement-texts.ts";
import {
  ACHIEVEMENTS,
  type DecisionLook,
  decisionMade,
  earnedBy,
  emptyProgress,
  evaluate,
  isEventAchievement,
  LOADING_GRACE_MS,
  parseProgress,
  type Snapshot,
  showsToasts,
} from "../src/achievements.ts";
import {
  applySkin,
  CLASSIC,
  isUnlocked,
  SKINS,
  skinOf,
  skinProperties,
  wornSkin,
} from "../src/skins.ts";

const quiet: Snapshot = {
  scanned: false,
  patches: 0,
  patchInGame: false,
  spotsDecided: 0,
  spotsTotal: 0,
  duels: 0,
  pairWhole: false,
  moves: 0,
  doorMerged: false,
  checked: 0,
  games: 0,
  health: null,
  runs: 0,
  pathsBroken: 0,
  pathsDecided: 0,
  changed: false,
  game: "skyrim",
  hour: 12,
  day: "2026-12-17",
};

const earnedWith = (snapshot: Partial<Snapshot>, from = emptyProgress()) =>
  evaluate(from, { ...quiet, ...snapshot }, 1000).fresh;

test("nothing is earned by a window that has done nothing", () => {
  assert.deepEqual(earnedWith({}), []);
});

test("the first patch, a patch in the game and three patches", () => {
  assert.deepEqual(earnedWith({ patches: 1 }), ["first-patch"]);
  assert.deepEqual(earnedWith({ patches: 1, patchInGame: true }), ["first-patch", "patch-in-game"]);
  assert.ok(earnedWith({ patches: 3 }).includes("three-patches"));
});

test("spots decided count what was ever decided, not what is decided now", () => {
  const first = evaluate(emptyProgress(), { ...quiet, spotsDecided: 100 }, 1);
  assert.deepEqual(first.fresh, ["spots-100"]);
  const later = evaluate(first.progress, { ...quiet, spotsDecided: 0 }, 2);
  assert.equal(later.progress.peakSpots, 100);
  assert.deepEqual(later.fresh, []);
  assert.ok(earnedWith({ spotsDecided: 1000 }).includes("spots-1000"));
});

test("tidy needs every spot decided, and at least five spots", () => {
  assert.ok(!earnedWith({ spotsTotal: 3, spotsDecided: 3 }).includes("all-tidy"));
  assert.ok(!earnedWith({ spotsTotal: 8, spotsDecided: 7 }).includes("all-tidy"));
  assert.ok(earnedWith({ spotsTotal: 8, spotsDecided: 8 }).includes("all-tidy"));
});

test("every broken path decided needs at least one", () => {
  assert.ok(!earnedWith({ pathsBroken: 0, pathsDecided: 0 }).includes("pathfinder"));
  assert.ok(!earnedWith({ pathsBroken: 2, pathsDecided: 1 }).includes("pathfinder"));
  assert.ok(earnedWith({ pathsBroken: 2, pathsDecided: 2 }).includes("pathfinder"));
});

test("the night owl changes something between 3 and 5 in the morning", () => {
  assert.ok(earnedWith({ changed: true, hour: 3 }).includes("night-owl"));
  assert.ok(earnedWith({ changed: true, hour: 4 }).includes("night-owl"));
  assert.ok(!earnedWith({ changed: true, hour: 5 }).includes("night-owl"));
  assert.ok(!earnedWith({ changed: true, hour: 2 }).includes("night-owl"));
  assert.ok(!earnedWith({ changed: false, hour: 3 }).includes("night-owl"));
});

test("three games managed", () => {
  assert.ok(!earnedWith({ games: 2 }).includes("three-games"));
  assert.ok(earnedWith({ games: 3 }).includes("three-games"));
});

test("health over 90 and a perfect score", () => {
  assert.ok(!earnedWith({ health: 90 }).includes("health-90"));
  assert.ok(earnedWith({ health: 91 }).includes("health-90"));
  assert.ok(earnedWith({ health: 100 }).includes("health-100"));
  assert.ok(!earnedWith({ health: null }).includes("health-90"));
});

test("a comeback needs a low score seen before and a high one now", () => {
  const low = evaluate(emptyProgress(), { ...quiet, health: 45 }, 1);
  assert.equal(low.progress.lowestHealth.skyrim, 45);
  assert.ok(!low.fresh.includes("comeback"));
  const mid = evaluate(low.progress, { ...quiet, health: 70 }, 2);
  assert.ok(!mid.fresh.includes("comeback"));
  const high = evaluate(mid.progress, { ...quiet, health: 85 }, 3);
  assert.ok(high.fresh.includes("comeback"));
  assert.ok(!earnedWith({ health: 85 }).includes("comeback"));
});

test("a low score in one game is no comeback in another", () => {
  const low = evaluate(emptyProgress(), { ...quiet, health: 30, game: "fallout4" }, 1);
  const other = evaluate(low.progress, { ...quiet, health: 95, game: "skyrim" }, 2);
  assert.ok(!other.fresh.includes("comeback"));
});

test("the first look does not stack up toasts", () => {
  assert.equal(showsToasts(false, ["a", "b", "c"]), false);
  assert.equal(showsToasts(false, ["a"]), true);
  assert.equal(showsToasts(true, ["a", "b", "c", "d"]), true);
  const first = evaluate(emptyProgress(), { ...quiet, scanned: true }, 1);
  assert.equal(first.progress.seeded, true);
});

test("runs, pair rules, moves, door merges, checks and duels", () => {
  assert.deepEqual(earnedWith({ runs: 1 }), ["fix-run"]);
  assert.deepEqual(earnedWith({ pairWhole: true }), ["pair-whole"]);
  assert.deepEqual(earnedWith({ moves: 2 }), ["first-move"]);
  assert.deepEqual(earnedWith({ doorMerged: true }), ["door-merge"]);
  assert.deepEqual(earnedWith({ checked: 1 }), ["place-checked"]);
  assert.deepEqual(earnedWith({ checked: 10 }), ["place-checked", "ten-places-checked"]);
  assert.deepEqual(earnedWith({ duels: 1 }), ["first-duel"]);
  assert.deepEqual(earnedWith({ duels: 10 }), ["first-duel", "ten-duels"]);
});

test("a regular comes back on seven different days", () => {
  let progress = emptyProgress();
  for (let day = 1; day <= 6; day += 1) {
    progress = evaluate(progress, { ...quiet, day: `2026-12-0${day}` }, day).progress;
  }
  assert.equal(progress.days.length, 6);
  const same = evaluate(progress, { ...quiet, day: "2026-12-06" }, 7);
  assert.equal(same.progress.days.length, 6);
  assert.ok(!same.fresh.includes("regular"));
  const seventh = evaluate(progress, { ...quiet, day: "2026-12-07" }, 8);
  assert.ok(seventh.fresh.includes("regular"));
});

test("an earned achievement keeps its time and is not announced again", () => {
  const first = evaluate(emptyProgress(), { ...quiet, patches: 1 }, 111);
  assert.equal(first.progress.earned["first-patch"], 111);
  const again = evaluate(first.progress, { ...quiet, patches: 2 }, 999);
  assert.equal(again.progress.earned["first-patch"], 111);
  assert.deepEqual(again.fresh, []);
});

test("the ids the hidden game sends are earned from outside only", () => {
  assert.ok(isEventAchievement("secret-game"));
  assert.ok(isEventAchievement("game-distance-100"));
  assert.ok(!isEventAchievement("first-patch"));
  const found = earnedBy(emptyProgress(), "secret-game", 5);
  assert.equal(found.fresh, true);
  assert.equal(found.progress.earned["secret-game"], 5);
  const twice = earnedBy(found.progress, "secret-game", 9);
  assert.equal(twice.fresh, false);
  assert.equal(twice.progress.earned["secret-game"], 5);
  assert.equal(earnedBy(emptyProgress(), "no-such-thing", 1).fresh, false);
});

test("what is kept is read back, and what is broken is forgiven", () => {
  const kept = evaluate(emptyProgress(), { ...quiet, patches: 1, spotsDecided: 40 }, 77).progress;
  const back = parseProgress(JSON.stringify(kept));
  assert.deepEqual(back, kept);
  assert.deepEqual(parseProgress(null), emptyProgress());
  assert.deepEqual(parseProgress("not json"), emptyProgress());
  assert.deepEqual(parseProgress("42"), emptyProgress());
  const odd = parseProgress(
    JSON.stringify({ earned: { a: 1, b: "x" }, peakSpots: -3, days: ["d", 5], lowestHealth: "q" }),
  );
  assert.deepEqual(odd.earned, { a: 1 });
  assert.equal(odd.peakSpots, 0);
  assert.deepEqual(odd.days, ["d"]);
  assert.deepEqual(odd.lowestHealth, {});
});

test("every achievement has a title and a line in both languages", () => {
  const ids = ACHIEVEMENTS.map((one) => one.id);
  assert.equal(new Set(ids).size, ids.length);
  assert.ok(ids.length >= 20);
  for (const lang of ["en", "de"] as const) {
    for (const id of ids) {
      const text = achievementText[lang][id];
      assert.ok(text !== undefined && text.title !== "" && text.line !== "", `${lang} ${id}`);
    }
  }
});

test("skins: free ones are open, the others open with their achievement", () => {
  assert.ok(SKINS.length >= 6 && SKINS.length <= 8);
  assert.equal(skinOf(null).id, CLASSIC);
  assert.equal(skinOf("nonsense").id, CLASSIC);
  assert.ok(SKINS.some((skin) => skin.unlockedBy === null && skin.id !== CLASSIC));
  assert.ok(SKINS.some((skin) => skin.unlockedBy !== null));
  const ids = new Set(ACHIEVEMENTS.map((one) => one.id));
  for (const skin of SKINS) {
    assert.ok(skin.unlockedBy === null || ids.has(skin.unlockedBy), skin.id);
    for (const lang of ["en", "de"] as const) {
      assert.ok(skinNames[lang][skin.id] !== undefined, `${lang} ${skin.id}`);
    }
  }
  const gold = skinOf("gold");
  assert.equal(isUnlocked(gold, {}), false);
  assert.equal(isUnlocked(gold, { [gold.unlockedBy ?? ""]: 1 }), true);
  assert.equal(wornSkin("gold", {}).id, CLASSIC);
  assert.equal(wornSkin("gold", { [gold.unlockedBy ?? ""]: 1 }).id, "gold");
  assert.equal(wornSkin("oak", {}).id, "oak");
});

test("a skin sets the five custom properties, the classic one none", () => {
  assert.deepEqual(skinProperties(skinOf(CLASSIC)), {});
  const properties = skinProperties(skinOf("oak"));
  assert.deepEqual(Object.keys(properties).sort(), [
    "--mallet-band",
    "--mallet-handle",
    "--mallet-handle-shade",
    "--mallet-head",
    "--mallet-head-shade",
  ]);
});

test("applying a skin sets the properties and the attribute, and the classic clears them", () => {
  const set = new Map<string, string>();
  const attributes = new Map<string, string>();
  const root = {
    style: {
      setProperty: (name: string, value: string) => set.set(name, value),
      removeProperty: (name: string) => set.delete(name),
    },
    setAttribute: (name: string, value: string) => attributes.set(name, value),
  } as unknown as HTMLElement;
  applySkin(skinOf("oak"), root);
  assert.equal(set.size, 5);
  assert.equal(attributes.get("data-mallet-skin"), "oak");
  applySkin(skinOf(CLASSIC), root);
  assert.equal(set.size, 0);
  assert.equal(attributes.get("data-mallet-skin"), CLASSIC);
});

const report = { scan: 1 };
const look = (signature: string, patch = "p1", seen: unknown = report): DecisionLook => ({
  patch,
  signature,
  report: seen,
  reportAt: 1000,
});
const later = 1000 + LOADING_GRACE_MS + 10;

test("the very first decision in an empty patch counts as a decision", () => {
  assert.ok(decisionMade(look("{}"), { patch: "p1", signature: '{"a":"b"}', report }, later));
});

test("a later decision counts, an unchanged patch does not", () => {
  assert.ok(
    decisionMade(look('{"a":"b"}'), { patch: "p1", signature: '{"a":"c"}', report }, later),
  );
  assert.ok(
    !decisionMade(look('{"a":"b"}'), { patch: "p1", signature: '{"a":"b"}', report }, later),
  );
  assert.ok(!decisionMade(null, { patch: "p1", signature: '{"a":"b"}', report }, later));
});

test("switching the patch is not a decision, whatever it holds", () => {
  assert.ok(!decisionMade(look("{}"), { patch: "p2", signature: '{"a":"b"}', report }, later));
  assert.ok(
    !decisionMade(look('{"x":"y"}'), { patch: "p2", signature: '{"a":"b"}', report }, later),
  );
  assert.ok(!decisionMade(look("{}", ""), { patch: "p1", signature: '{"a":"b"}', report }, later));
});

test("choices that load into an empty patch are not a decision", () => {
  // With a new scan.
  assert.ok(
    !decisionMade(look("{}"), { patch: "p1", signature: '{"a":"b"}', report: { scan: 2 } }, later),
  );
  // Right after the report appeared.
  assert.ok(!decisionMade(look("{}"), { patch: "p1", signature: '{"a":"b"}', report }, 1000 + 100));
});

test("the night owl fires for a first decision between 3 and 5", () => {
  const changed = decisionMade(look("{}"), { patch: "p1", signature: '{"a":"b"}', report }, later);
  assert.ok(earnedWith({ changed, hour: 4 }).includes("night-owl"));
});
