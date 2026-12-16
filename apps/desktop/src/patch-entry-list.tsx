// A patch's decisions on the page (ADR 0121, package 7.9): grouped, the
// collisions by pair of mods, every group and pair folded with its count,
// a search over all of them, pages for what is long, and several decisions
// picked at once for one bulk action: move or copy to another patch, leave
// out of this one, include again.

import { Eye, EyeOff } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useSession } from "./Actions";
import { dayOf, gameCheckTexts } from "./game-check-texts";
import type { BookPatch } from "./generated/patch-book";
import { usePatchCompactTexts } from "./patch-compact-texts";
import type { Entry, Target } from "./patch-entries";
import {
  allSelected,
  type Bucket,
  ENTRIES_PER_PAGE,
  groupedEntries,
  indexOfKey,
  narrowed,
  stillListed,
  withSelected,
} from "./patch-list";
import type { PatchTexts } from "./patch-texts";
import { IconButton, Select } from "./ui/controls";
import { Disclosure } from "./ui/disclosure";
import { SearchField, Toolbar } from "./ui/kit";
import { Pager } from "./ui/pager";
import { pageOfIndex, pageSlice } from "./ui/paging";

/** How many pairs of mods one page of the collisions lists. */
const PAIRS_PER_PAGE = 10;

/** A menu that moves or copies the picked decisions to another patch of the user's own. */
function MoveMenu({
  p,
  others,
  copyOnly,
  onMove,
}: {
  p: PatchTexts;
  others: BookPatch[];
  copyOnly: boolean;
  onMove: (to: string, copy: boolean) => void;
}) {
  if (others.length === 0) {
    return null;
  }
  return (
    <Select
      className="patch-move"
      value=""
      aria-label={p.moveMenu}
      onChange={(event) => {
        const [how, to] = event.target.value.split(":", 2);
        if (to !== undefined) {
          onMove(to, how === "copy");
        }
      }}
    >
      <option value="">{p.moveMenu}</option>
      {!copyOnly &&
        others.map((other) => (
          <option key={`move:${other.id}`} value={`move:${other.id}`}>
            {p.moveTo(other.name)}
          </option>
        ))}
      {others.map((other) => (
        <option key={`copy:${other.id}`} value={`copy:${other.id}`}>
          {p.copyTo(other.name)}
        </option>
      ))}
    </Select>
  );
}

interface ListContext {
  p: PatchTexts;
  checked: Map<string, number>;
  marked: string | null;
  selected: ReadonlySet<string>;
  editable: boolean;
  onPick: (keys: string[], on: boolean) => void;
  onTick: (keys: string[], ticked: boolean) => void;
  onGo: (target: Target, entry: Entry) => void;
}

/** One decision: a pick box, its words, where it was decided, and a way to leave it out. */
function EntryRow({ entry, list }: { entry: Entry; list: ListContext }) {
  const { lang } = useSession();
  const g = gameCheckTexts[lang];
  const c = usePatchCompactTexts();
  const { p } = list;
  const ref = useRef<HTMLLIElement>(null);
  const isMarked = entry.key === list.marked;
  useEffect(() => {
    if (isMarked) {
      ref.current?.scrollIntoView({ block: "center" });
    }
  }, [isMarked]);
  const day = list.checked.get(entry.key);
  return (
    <li
      ref={ref}
      className={["patch-entry", entry.ticked ? "" : "unticked", isMarked ? "marked" : ""].join(
        " ",
      )}
    >
      <input
        type="checkbox"
        checked={list.selected.has(entry.key)}
        aria-label={c.pickEntry(entry.text)}
        onChange={(event) => list.onPick([entry.key], event.target.checked)}
      />
      {entry.target === null ? (
        <span className="patch-entry-text">{entry.text}</span>
      ) : (
        <button
          type="button"
          className="patch-entry-text link"
          title={p.goHint}
          onClick={() => entry.target !== null && list.onGo(entry.target, entry)}
        >
          {entry.text}
        </button>
      )}
      {day !== undefined && (
        <span className="patch-entry-where" title={g.title}>
          ✓ {g.checkedBadge(dayOf(day, lang))}
        </span>
      )}
      {entry.where !== null && <span className="patch-entry-where">{entry.where}</span>}
      {list.editable && (
        <IconButton
          icon={entry.ticked ? EyeOff : Eye}
          label={entry.ticked ? c.leaveOutOne : c.includeOne}
          onClick={() => list.onTick([entry.key], !entry.ticked)}
        />
      )}
    </li>
  );
}

/** The entries of one bucket, a page at a time; it opens at the marked one. */
function EntryPage({ entries, list }: { entries: Entry[]; list: ListContext }) {
  const [wanted, setWanted] = useState(() =>
    pageOfIndex(indexOfKey(entries, list.marked), ENTRIES_PER_PAGE),
  );
  const slice = pageSlice(entries.length, wanted, ENTRIES_PER_PAGE);
  return (
    <>
      <ul className="patch-entries">
        {entries.slice(slice.start, slice.end).map((entry) => (
          <EntryRow key={entry.key} entry={entry} list={list} />
        ))}
      </ul>
      <Pager slice={slice} total={entries.length} onPage={setWanted} />
    </>
  );
}

/** One pair of mods: folded, with its count and a box that picks all of its decisions. */
function PairBucket({ bucket, list, open }: { bucket: Bucket; list: ListContext; open: boolean }) {
  const c = usePatchCompactTexts();
  const keys = bucket.entries.map((entry) => entry.key);
  const hasMarked = indexOfKey(bucket.entries, list.marked) >= 0;
  return (
    <div className="patch-pair">
      <input
        type="checkbox"
        className="patch-pair-pick"
        checked={allSelected(list.selected, keys)}
        aria-label={c.pickAll(bucket.section ?? "")}
        onChange={(event) => list.onPick(keys, event.target.checked)}
      />
      <Disclosure
        title={<strong>{bucket.section}</strong>}
        aside={bucket.entries.length}
        defaultOpen={open || hasMarked}
      >
        <EntryPage entries={bucket.entries} list={list} />
      </Disclosure>
    </div>
  );
}

/** The pairs of one group's collisions, ten to a page. */
function PairBuckets({
  buckets,
  list,
  open,
}: {
  buckets: Bucket[];
  list: ListContext;
  open: boolean;
}) {
  const [wanted, setWanted] = useState(() =>
    pageOfIndex(
      buckets.findIndex((bucket) => indexOfKey(bucket.entries, list.marked) >= 0),
      PAIRS_PER_PAGE,
    ),
  );
  const slice = pageSlice(buckets.length, wanted, PAIRS_PER_PAGE);
  return (
    <>
      {buckets.slice(slice.start, slice.end).map((bucket) => (
        <PairBucket key={bucket.id} bucket={bucket} list={list} open={open} />
      ))}
      <Pager slice={slice} total={buckets.length} onPage={setWanted} />
    </>
  );
}

/**
 * The decisions of a patch. `others` are the user's other patches, where
 * the picked ones can go; `copyOnly` is set for a patch somebody else made,
 * whose decisions are copied and never moved or left out here.
 */
export function EntryList({
  entries,
  checked,
  marked,
  p,
  others,
  copyOnly,
  onTick,
  onMove,
  onGo,
}: {
  entries: Entry[];
  /** The decisions confirmed in the game, with the time it was. */
  checked: Map<string, number>;
  marked: string | null;
  p: PatchTexts;
  others: BookPatch[];
  copyOnly: boolean;
  onTick: (keys: string[], ticked: boolean) => void;
  onMove: (keys: string[], to: string, copy: boolean) => void;
  onGo: (target: Target, entry: Entry) => void;
}) {
  const c = usePatchCompactTexts();
  const [search, setSearch] = useState("");
  const [selected, setSelected] = useState<Set<string>>(() => new Set());
  const shown = useMemo(() => narrowed(entries, search), [entries, search]);
  const groups = useMemo(() => groupedEntries(shown), [shown]);
  // What was picked and is gone from the patch is no longer picked.
  useEffect(() => {
    setSelected((was) => {
      const now = stillListed(was, entries);
      return now.size === was.size ? was : now;
    });
  }, [entries]);
  if (entries.length === 0) {
    return null;
  }
  const searching = search.trim() !== "";
  const picked = [...selected];
  const list: ListContext = {
    p,
    checked,
    marked,
    selected,
    editable: !copyOnly,
    onPick: (keys, on) => setSelected((was) => withSelected(was, keys, on)),
    onTick,
    onGo,
  };
  return (
    <section className="patch-entry-list">
      <Toolbar className="patch-entry-toolbar">
        <SearchField value={search} onChange={setSearch} placeholder={c.search} />
        {searching && <span className="aside">{c.matching(shown.length, entries.length)}</span>}
        {picked.length > 0 && (
          <fieldset className="patch-bulk" aria-label={c.picked(picked.length)}>
            <strong>{c.picked(picked.length)}</strong>
            <MoveMenu
              p={p}
              others={others}
              copyOnly={copyOnly}
              onMove={(to, copy) => {
                onMove(picked, to, copy);
                setSelected(new Set());
              }}
            />
            {!copyOnly && (
              <>
                <button
                  type="button"
                  className="small"
                  title={c.leaveOutHint}
                  onClick={() => {
                    onTick(picked, false);
                    setSelected(new Set());
                  }}
                >
                  {c.leaveOut}
                </button>
                <button
                  type="button"
                  className="small"
                  title={c.includeAgainHint}
                  onClick={() => {
                    onTick(picked, true);
                    setSelected(new Set());
                  }}
                >
                  {c.includeAgain}
                </button>
              </>
            )}
            <button type="button" className="small quiet" onClick={() => setSelected(new Set())}>
              {c.clearPicked}
            </button>
          </fieldset>
        )}
      </Toolbar>
      {groups.length === 0 && <p className="aside">{c.noMatch}</p>}
      {groups.map(({ group, count, buckets }) => {
        const pairs = buckets.filter((bucket) => bucket.section !== null);
        const loose = buckets.filter((bucket) => bucket.section === null);
        const hasMarked = shown.some((entry) => entry.group === group && entry.key === marked);
        return (
          <Disclosure
            key={`${group}:${searching}`}
            className="patch-group"
            title={<strong>{p.groups[group]}</strong>}
            aside={count}
            defaultOpen={searching || hasMarked}
          >
            {pairs.length > 0 && <PairBuckets buckets={pairs} list={list} open={searching} />}
            {loose.map((bucket) => (
              <EntryPage key="loose" entries={bucket.entries} list={list} />
            ))}
          </Disclosure>
        );
      })}
    </section>
  );
}
