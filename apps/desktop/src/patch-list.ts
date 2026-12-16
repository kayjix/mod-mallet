// The decisions of a patch as the page lists them (ADR 0121): grouped, by
// pair of mods where they are collisions, narrowed by a search, cut into
// pages, and picked several at a time for one bulk action. Pure, so that the
// page only draws what these say.

import type { Entry } from "./patch-entries";

/** The groups of a patch's entries, in the order the page lists them. */
export const GROUPS = ["collisions", "objects", "moves", "paths", "files", "other"] as const;
export type Group = (typeof GROUPS)[number];

/** How many entries one page of a group shows. */
export const ENTRIES_PER_PAGE = 20;

/** A run of entries that belong together: one pair of mods, or a whole group without pairs. */
export interface Bucket {
  /** Names it within its group. */
  id: string;
  /** The pair of mods; null for a group that has none. */
  section: string | null;
  entries: Entry[];
}

/** The entries of one group, in buckets. */
export interface GroupOfEntries {
  group: Group;
  /** How many entries the group has. */
  count: number;
  buckets: Bucket[];
}

/** Whether `entry` says something about `needle` (lower case, trimmed): its words, its place or its pair. */
export function entryMatches(entry: Entry, needle: string): boolean {
  if (needle === "") {
    return true;
  }
  return [entry.text, entry.where ?? "", entry.section ?? ""].some((part) =>
    part.toLowerCase().includes(needle),
  );
}

/** The entries that match a search; all of them for none. */
export function narrowed(entries: readonly Entry[], search: string): Entry[] {
  const needle = search.trim().toLowerCase();
  return entries.filter((entry) => entryMatches(entry, needle));
}

/**
 * The entries by group in the page's order, each group by pair of mods
 * (the order the entries came in is kept, which {@link entriesOf} sorted).
 * Groups without an entry are left out.
 */
export function groupedEntries(entries: readonly Entry[]): GroupOfEntries[] {
  return GROUPS.flatMap((group) => {
    const inGroup = entries.filter((entry) => entry.group === group);
    if (inGroup.length === 0) {
      return [];
    }
    const buckets: Bucket[] = [];
    for (const entry of inGroup) {
      const known = buckets.find((bucket) => bucket.section === entry.section);
      if (known === undefined) {
        buckets.push({ id: entry.section ?? "", section: entry.section, entries: [entry] });
      } else {
        known.entries.push(entry);
      }
    }
    return [{ group, count: inGroup.length, buckets }];
  });
}

/** The selection with `keys` added, or taken out where `on` is false. */
export function withSelected(
  selected: ReadonlySet<string>,
  keys: readonly string[],
  on: boolean,
): Set<string> {
  const next = new Set(selected);
  for (const key of keys) {
    if (on) {
      next.add(key);
    } else {
      next.delete(key);
    }
  }
  return next;
}

/** The selection without what the page no longer lists. */
export function stillListed(selected: ReadonlySet<string>, entries: readonly Entry[]): Set<string> {
  const known = new Set(entries.map((entry) => entry.key));
  return new Set([...selected].filter((key) => known.has(key)));
}

/** Whether every one of `keys` is selected; false for none. */
export function allSelected(selected: ReadonlySet<string>, keys: readonly string[]): boolean {
  return keys.length > 0 && keys.every((key) => selected.has(key));
}

/** The index of the entry with `key` among `entries`, or -1. */
export function indexOfKey(entries: readonly Entry[], key: string | null): number {
  return key === null ? -1 : entries.findIndex((entry) => entry.key === key);
}
