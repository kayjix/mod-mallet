// The fixed test places of the check list for the game (package 23 of the
// plan): places worth a look in the game whatever a patch wrote, in two groups (the
// harbour places and others worth a look). Each has a console command and a thing to watch for; the
// user's result is kept in the patch book like any other place's, under the
// key `test:<id>`. The same list is written out in
// `docs/src/contributing/in-game-tests.md`. This module only works out rows
// and what is not fine; the texts are in `game-check-tests-texts.ts`.

import {
  type CheckPlace,
  type CheckRow,
  consoleCommand,
  placeKey,
  placeLabel,
  stateOfRow,
} from "./game-check.ts";
import type { BookPatch } from "./generated/patch-book";

/** The group a test place belongs to: the places of a phase of the plan, or others worth a look. */
export type TestGroup = "harbour" | "more";

/** One test place. */
export interface TestPlace {
  id: string;
  group: TestGroup;
  place: CheckPlace;
}

/** The test places, in the order the list names them. */
export const TEST_PLACES: readonly TestPlace[] = [
  {
    id: "solitude-harbour",
    group: "harbour",
    place: { type: "exterior", world: "Tamriel", x: -16, y: 22 },
  },
  {
    id: "rift-retreat",
    group: "harbour",
    place: { type: "exterior", world: "Tamriel", x: 19, y: -18 },
  },
  {
    id: "windhelm-palace",
    group: "harbour",
    place: { type: "interior", cell: "WindhelmPalaceOfTheKings" },
  },
  {
    id: "raven-rock",
    group: "more",
    place: { type: "exterior", world: "DLC2SolstheimWorld", x: 5, y: 8 },
  },
  {
    id: "honningbrew",
    group: "more",
    place: { type: "interior", cell: "HonningbrewMeadery" },
  },
];

/** What a test place's result is kept under in the patch book. */
export const TEST_PREFIX = "test:";

/** The key of a test place's result. */
export function testKey(id: string): string {
  return `${TEST_PREFIX}${id}`;
}

/** Whether a result's key is a test place's. */
export function isTestKey(key: string): boolean {
  return key.startsWith(TEST_PREFIX);
}

/** The signature of a test row: nothing a patch changes can make its result stale. */
const TEST_SIGNATURE = "test";

/** A test place as a row of the check list, so that results are kept and read like any row's. */
export function testRow(test: TestPlace): CheckRow {
  return {
    key: testKey(test.id),
    place: test.place,
    label: placeLabel(test.place),
    command: consoleCommand(test.place),
    changes: [],
    decisions: [],
    signature: TEST_SIGNATURE,
  };
}

/** The rows of the test places of a group, or of all of them. */
export function testRows(group?: TestGroup): CheckRow[] {
  return TEST_PLACES.filter((test) => group === undefined || test.group === group).map(testRow);
}

/** The test place a result's key belongs to, if it is one. */
export function testOfKey(key: string): TestPlace | undefined {
  return TEST_PLACES.find((test) => testKey(test.id) === key);
}

/** The test places that stand at the place with this {@link placeKey}. */
export function testsAt(key: string): TestPlace[] {
  return TEST_PLACES.filter((test) => placeKey(test.place) === key);
}

/** A place that was not fine in the game. */
export interface NotFinePlace {
  /** The row's key. */
  key: string;
  label: string;
  /** When it was marked, Unix milliseconds. */
  at: number;
  /** What the user wrote, if anything. */
  note?: string;
  /** The ticked decisions of the patch that make the changes here; for a test place those of the patch's own row at the same place, if any. */
  decisions: string[];
  /** The id of the test place, where it is one. */
  test?: string;
}

/**
 * The places of `rows` (the patch's rows, with the test places as the caller
 * wishes) whose result in the patch is "not fine", latest first. A result
 * from before the patch changed there is not counted: that place is to be
 * looked at again. Marking it fine again or taking its changes back (which
 * drops the result) ends the entry.
 */
export function notFinePlaces(rows: readonly CheckRow[], patch: BookPatch): NotFinePlace[] {
  const found: NotFinePlace[] = [];
  // A test place that is also a place the patch changed marks that place's
  // decisions too, so that its spot and card show the mark.
  const decisionsAt = new Map<string, string[]>();
  for (const row of rows) {
    if (!isTestKey(row.key)) {
      decisionsAt.set(placeKey(row.place), row.decisions);
    }
  }
  for (const row of rows) {
    const state = stateOfRow(row, patch);
    if (state.status !== "notFine") {
      continue;
    }
    const test = testOfKey(row.key);
    found.push({
      key: row.key,
      label: row.label,
      at: state.check.at,
      ...(state.check.note ? { note: state.check.note } : {}),
      decisions: test === undefined ? row.decisions : (decisionsAt.get(placeKey(row.place)) ?? []),
      ...(test === undefined ? {} : { test: test.id }),
    });
  }
  return found.sort((a, b) => b.at - a.at || a.key.localeCompare(b.key));
}

/** What is known of a decision or a place that was not fine. */
export interface NotFineMark {
  at: number;
  note?: string;
}

/**
 * The decisions of the patch at places that were not fine, by key, with the
 * latest day and note: what the pages mark next to the "fine" mark.
 */
export function notFineDecisions(places: readonly NotFinePlace[]): Map<string, NotFineMark> {
  const found = new Map<string, NotFineMark>();
  for (const place of places) {
    for (const key of place.decisions) {
      const known = found.get(key);
      if (known === undefined || place.at > known.at) {
        found.set(key, { at: place.at, ...(place.note === undefined ? {} : { note: place.note }) });
      }
    }
  }
  return found;
}

/** The latest mark in `marks` that any of `keys` has, if any has one. */
export function latestMark(
  marks: ReadonlyMap<string, NotFineMark>,
  keys: readonly string[],
): NotFineMark | null {
  let latest: NotFineMark | null = null;
  for (const key of keys) {
    const mark = marks.get(key);
    if (mark !== undefined && (latest === null || mark.at > latest.at)) {
      latest = mark;
    }
  }
  return latest;
}
