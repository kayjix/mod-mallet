// Tests that every object explains why it is hidden, moved or kept
// (ADR 0102), from the shared snapshot of the decisions (ADR 0081), as a
// page asks it, and that the notes kept beside the decisions follow the
// changes the pages make.
//
// Made up: a bunkhouse two mods build (a passage with two spots and a
// crate no spot names), a forge where they collide alone, three doors
// stacked in one doorway, a lamp near the forge and a bench far away,
// neither named by any collision.

import assert from "node:assert/strict";
import { test } from "node:test";
import { activePatch, bookFromChoices, withNewPatch } from "../src/book.ts";
import {
  bookWith,
  type DecisionWorld,
  type HiddenWithNotes,
  mergeDoors,
  snapshotOf,
  spotsByFinding,
} from "../src/decisions.ts";
import type { PatchBook } from "../src/generated/patch-book";
import { moveKey } from "../src/moves.ts";
import { chooseSpot, matchKey, type PatchChoices, spotKey } from "../src/patch.ts";
import {
  aroundNotes,
  handNotes,
  hiddenWithoutConflict,
  provenanceOf,
  togetherNotes,
  type Whereabouts,
} from "../src/provenance.ts";

const HOUSE = "House Mod.esp";
const TOWN = "Town Mod.esp";
const THIRD = "Third Mod.esp";
const PAIR = "objects.overlap-house-town";
const FORGE = "objects.overlap-forge";
const DOORS = "doors.stacked-doorway";

const part = (plugin: string, localId: number, name: string) => ({
  object: { plugin, localId },
  plugin,
  name,
  hideable: true,
  suggested: false,
});

const wall = part(HOUSE, 1, "Wall");
const roof = part(HOUSE, 2, "Roof");
const townWall = part(TOWN, 11, "Wall");
const ladder = part(TOWN, 12, "Ladder");
const crate = part(TOWN, 13, "Crate");
const anvil = part(HOUSE, 50, "Anvil");
const bellows = part(HOUSE, 51, "Bellows");
const stone = part(TOWN, 52, "Stone");
const doorA = part(HOUSE, 21, "Door");
const doorB = part(TOWN, 22, "Door");
const doorC = part(THIRD, 31, "Door");
const lamp = { plugin: HOUSE, localId: 40 };
const bench = { plugin: HOUSE, localId: 41 };

const location = { type: "exterior" as const, world: "Tamriel", x: 0, y: 0 };
const spotAt = (
  finding: string,
  parts: ReturnType<typeof part>[],
  position: [number, number, number] = [0, 0, 0],
  doors?: unknown,
) => ({
  finding,
  parts,
  location,
  position,
  console: "",
  objects: "",
  doors: doors ?? null,
});

const walls = spotAt(PAIR, [wall, townWall]);
const top = spotAt(PAIR, [roof, ladder]);
const forge = spotAt(FORGE, [anvil, bellows, stone], [10000, 0, 0]);
const doorObjects = [doorA, doorB, doorC].map((door) => door.object);
const doorGroup = {
  doors: [doorA, doorB, doorC].map((door) => ({
    object: door.object,
    plugin: door.object.plugin,
    name: door.name,
    front: true,
    leadsBack: true,
  })),
  plans: doorObjects.map((keep) => ({
    keep,
    hide: doorObjects.filter((other) => other !== keep),
    changes: [],
    lost: [],
  })),
  flicker: true,
};
const doorway = spotAt(DOORS, [doorA, doorB, doorC], [0, 5000, 0], doorGroup);

const passage = {
  plugins: [HOUSE, TOWN] as [string, string],
  parts: [
    [wall, roof],
    [townWall, ladder, crate],
  ],
  min: [-100, -100, 0],
  max: [100, 100, 300],
  centre: [0, 0, 150],
  console: "",
  duplicates: 0,
};

// biome-ignore lint/suspicious/noExplicitAny: made-up spots carry only what the code reads.
const everySpot: any[] = [walls, top, forge, doorway];

const worldWith = (spots = everySpot): DecisionWorld => ({
  spots: spotsByFinding(spots),
  ignored: new Set(),
  passages: [passage as never],
  switchedOff: [],
  installedPatch: { objects: [], patches: [] },
});

/** The window: a book, the snapshot every page reads, and a page's change put back. */
class Window {
  book: PatchBook;
  world: DecisionWorld;
  constructor(book: PatchBook = bookFromChoices({}), world = worldWith()) {
    this.book = book;
    this.world = world;
  }
  get decisions() {
    return snapshotOf(this.book, this.world).decisions;
  }
  change(
    next: (decisions: Window["decisions"]) => PatchChoices,
    notes?: (decisions: Window["decisions"]) => HiddenWithNotes,
  ) {
    const { decisions, waiting } = snapshotOf(this.book, this.world);
    this.book = bookWith(this.book, waiting, next(decisions), notes?.(decisions));
  }
  why(object: { plugin: string; localId: number }, where?: Whereabouts) {
    return provenanceOf(this.decisions, object, where);
  }
}

const near: Whereabouts = { place: "Tamriel", interior: false, position: [10500, 0, 0] };
const far: Whereabouts = { place: "Tamriel", interior: false, position: [90000, 0, 0] };

test("a spot's decision names the spot, its key and the patch", () => {
  const w = new Window();
  const key = spotKey(forge as never) ?? "";
  w.change((d) => chooseSpot(d.choices, key, HOUSE));
  const why = w.why(anvil.object);
  assert.equal(why.state, "hidden");
  assert.equal(why.reason, "spot");
  assert.equal(why.key, key);
  assert.equal(why.spot, forge);
  assert.equal(why.conflict, true);
  assert.equal(why.wider, false);
  assert.deepEqual(
    why.patches.map((patch) => patch.name),
    [activePatch(w.book)?.name],
  );
  // The other side is kept there.
  assert.equal(w.why(stone.object).state, "kept");
  assert.equal(w.why(stone.object).spot, forge);
});

test("a pair decided as a whole is wider than the object, and shown again for it only", () => {
  const w = new Window();
  w.change((d) => ({ ...d.choices, [FORGE]: HOUSE }));
  const why = w.why(bellows.object);
  assert.equal(why.reason, "pair");
  assert.equal(why.key, FORGE);
  assert.equal(why.wider, true);

  // Showing only the bellows again leaves the anvil hidden, with a note.
  w.change(
    (d) => d.showOnly([bellows.object]).choices,
    (d) => d.showOnly([bellows.object]).notes,
  );
  assert.equal(w.decisions.isHidden(bellows.object), false);
  assert.equal(w.decisions.isHidden(anvil.object), true);
  const anvilWhy = w.why(anvil.object);
  assert.equal(anvilWhy.reason, "decision");
  assert.equal(anvilWhy.spot, forge);
  assert.equal(w.book.hiddenWith?.[matchKey(anvil.object)]?.key, FORGE);
});

test("a passage decided as a whole names the passage, also for a part no spot names", () => {
  const w = new Window();
  w.change((d) => {
    let next = d.choices;
    for (const spot of [walls, top]) {
      next = chooseSpot(next, spotKey(spot as never) ?? "", TOWN);
    }
    // The passage's part no spot names goes with it.
    return d.whatIf(next).hide([crate.object]);
  });
  for (const object of [townWall.object, crate.object]) {
    const why = w.why(object);
    assert.equal(why.reason, "passage", object.localId.toString());
    assert.equal(why.passage, passage);
    assert.equal(why.wider, true);
    assert.equal(why.conflict, true);
  }
});

test("a part a passage decision left standing says it stays with the passage", () => {
  const w = new Window();
  // Decided against the town mod; its crate, which the game relies on, stays.
  w.change((d) => {
    let next = d.choices;
    for (const spot of [walls, top]) {
      next = chooseSpot(next, spotKey(spot as never) ?? "", TOWN);
    }
    return next;
  });
  const why = w.why(crate.object);
  assert.equal(why.state, "kept");
  assert.equal(why.reason, "held");
  assert.equal(why.passage, passage);
  // The kept side's parts are kept at their spots, as before.
  assert.equal(w.why(wall.object).reason, "kept");
});

test("stacked doors merged into one say so", () => {
  const w = new Window();
  const key = spotKey(doorway as never) ?? "";
  w.change((d) =>
    mergeDoors(d.choices, key, doorGroup as never, doorGroup.plans[0] as never, d.spots),
  );
  const why = w.why(doorB.object);
  assert.equal(why.reason, "door");
  assert.equal(why.key, key);
  assert.equal(why.spot, doorway);
});

test("objects hidden around a spot remember the spot, until shown again", () => {
  const w = new Window();
  const key = spotKey(forge as never) ?? "";
  w.change(
    (d) => d.whatIf(chooseSpot(d.choices, key, HOUSE)).hide([lamp]),
    () => aroundNotes(forge as never, [lamp]),
  );
  assert.deepEqual(w.book.hiddenWith?.[matchKey(lamp)], { by: "around", key, place: "Tamriel" });
  const why = w.why(lamp);
  assert.equal(why.reason, "around");
  assert.equal(why.spot, forge);
  assert.equal(why.guessed, false);
  // No collision names the lamp, but it has a conflict to go to.
  assert.equal(why.conflict, true);
  assert.deepEqual(hiddenWithoutConflict(w.decisions), []);

  // Shown again, the note goes with it; hidden by hand, it is the user's own.
  w.change((d) => d.show([lamp]));
  assert.equal(w.book.hiddenWith?.[matchKey(lamp)], undefined);
  w.change(
    (d) => d.hide([lamp]),
    () => handNotes([{ id: lamp, position: [0, 0, 0] }], null),
  );
  assert.equal(w.why(lamp, far).reason, "hand");
  // Hidden without a note (before there were notes), no conflict is left.
  w.book = { ...w.book, hiddenWith: {} };
  assert.equal(w.why(lamp, far).reason, "orphan");
});

test("an object taken along by the magic wand names the object it went with", () => {
  const w = new Window();
  const placed = [lamp, bench].map((id, index) => ({ id, position: [index * 100.4, 0, 0] }));
  w.change(
    (d) => d.hide([lamp, bench]),
    () => togetherNotes(lamp, placed, { place: "Tamriel", interior: false }),
  );
  assert.deepEqual(w.book.hiddenWith?.[matchKey(bench)], {
    by: "together",
    key: matchKey(lamp),
    place: "Tamriel",
    at: [100, 0, 0],
  });
  const why = w.why(bench);
  assert.equal(why.reason, "together");
  assert.deepEqual(why.with && matchKey(why.with), matchKey(lamp));
  // The lamp is the one picked: hidden by hand, without a conflict.
  assert.equal(w.why(lamp, far).reason, "hand");
  assert.deepEqual(
    hiddenWithoutConflict(w.decisions)
      .map(({ object }) => matchKey(object))
      .sort(),
    [matchKey(bench), matchKey(lamp)].sort(),
  );
});

test("hidden before there were notes: near a spot decided against its mod, or no conflict left", () => {
  const w = new Window();
  const key = spotKey(forge as never) ?? "";
  w.change((d) => d.whatIf(chooseSpot(d.choices, key, HOUSE)).hide([lamp]));
  const guessed = w.why(lamp, near);
  assert.equal(guessed.reason, "around");
  assert.equal(guessed.spot, forge);
  assert.equal(guessed.guessed, true);
  // Far from every spot, or with the forge decided the other way, nothing is left.
  assert.equal(w.why(lamp, far).reason, "orphan");
  assert.equal(w.why(lamp, { ...near, place: "Elsewhere" }).reason, "orphan");
  w.change((d) => chooseSpot(d.choices, key, TOWN));
  assert.equal(w.why(lamp, near).reason, "orphan");
});

test("a spot that is gone since leaves its objects without a conflict", () => {
  const w = new Window();
  const key = spotKey(forge as never) ?? "";
  w.change(
    (d) => d.hide([lamp]),
    () => ({ [matchKey(lamp)]: { by: "around", key } }),
  );
  assert.equal(w.why(lamp).reason, "around");
  // The forge's other mod was removed: the scan finds no collision there.
  w.world = worldWith([walls, top, doorway]);
  const why = w.why(lamp);
  assert.equal(why.reason, "orphan");
  assert.equal(why.conflict, false);
  assert.equal(why.state, "hidden");
  assert.deepEqual(
    hiddenWithoutConflict(w.decisions).map((entry) => entry.note?.key),
    [key],
  );
});

test("a decision of another patch is named by that patch", () => {
  const first = bookFromChoices({ [FORGE]: HOUSE });
  const { book } = withNewPatch(first, "Second");
  const w = new Window(book);
  const why = w.why(anvil.object);
  assert.equal(why.reason, "pair");
  assert.deepEqual(
    why.patches.map((patch) => [patch.name, patch.edited]),
    [["Mod Mallet Patch", false]],
  );
});

test("moved, shown again, pinned and untouched objects say so", () => {
  const w = new Window();
  w.change((d) =>
    d.move([{ object: lamp, move: { dx: 10, dy: 0, dz: 0, rz: 0, at: [0, 0, 0], cell: null } }]),
  );
  const moved = w.why(lamp);
  assert.equal(moved.state, "moved");
  assert.equal(moved.key, moveKey(lamp));

  const key = spotKey(forge as never) ?? "";
  w.change((d) => d.whatIf(chooseSpot(d.choices, key, HOUSE)).show([anvil.object]));
  const again = w.why(anvil.object);
  assert.equal(again.state, "kept");

  w.change((d) => ({ ...d.choices, [`pin:${spotKey(walls as never)}`]: "pinned" }));
  const pinned = w.why(wall.object);
  assert.equal(pinned.state, "shown");
  assert.equal(pinned.pinned, true);
  assert.equal(pinned.spot, walls);
  assert.equal(w.why(bench).reason, "none");
});
