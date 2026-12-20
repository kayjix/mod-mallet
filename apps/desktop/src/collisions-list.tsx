// The worklist of the collisions: its groups, rows and marks (ADR 0040).

import { Check } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useDecisions, useSession } from "./Actions";
import { type Group, type Grouping, groupOf, type Item } from "./collisions-model";
import { doorTexts } from "./door-texts";
import { keptLabel } from "./doors";
import type { NotFineMark } from "./game-check-tests";
import { dayOf, gameCheckTexts } from "./game-check-texts";
import type { DoorGroup, ObjectRef } from "./generated/rendered-report";
import { LocateButton, locate } from "./locate";
import { framing } from "./locate-frame";
import { PlaceIcon } from "./MapView";
import { KINDS_WORST_FIRST } from "./map-places";
import { NotFineSign } from "./not-fine-mark";
import { useObjectReasonTexts } from "./object-reason-texts";
import { matchKey } from "./patch";
import { PinIcon, usePinTexts } from "./pins";
import { objectHex, pluginName } from "./plugin-names";
import { Disclosure } from "./ui/disclosure";
import { Icon } from "./ui/icon";
import { IconBadge, SignButton } from "./ui/icon-badge";
import { Chip } from "./ui/kit";
import { Eye } from "./view-tools";
import { type Listing, rowsOf } from "./work-rows";

/** An object the patch hides without a conflict, as the list offers it again (ADR 0102). */
export interface Orphan {
  object: ObjectRef;
  /** Its name, where the view holds it. */
  name: string | null;
  /** Where it stands, if known. */
  at: readonly number[] | null;
}

/**
 * Makes the objects a place's patch hides without a conflict glow in the 3D
 * view for a moment, like the locate button of one object (ADR 0105); where
 * the view does not hold them, an arrow points to where they stand.
 */
function flashOrphans(objects: Orphan[]) {
  const centre = framing(objects.flatMap(({ at }) => (at !== null && at.length >= 3 ? [at] : [])));
  locate(
    objects.map(({ object }) => object),
    centre?.target ?? null,
  );
}

/**
 * The objects a place's patch hides without a conflict (ADR 0102), as a
 * small group under its spots: each to find in the view and to show again.
 * Clicking its heading makes them all glow in the view (ADR 0105).
 */
function Orphans({ objects }: { objects: Orphan[] }) {
  const r = useObjectReasonTexts();
  const { decisions, setChoices } = useDecisions();
  return (
    <Disclosure
      className="work-orphans"
      hint={`${r.withoutConflictHint} ${r.flashHint}`}
      title={
        <>
          <Eye open={false} /> {r.withoutConflict}
        </>
      }
      aside={objects.length}
      onToggle={(now) => {
        // Opening the group makes its objects glow in the view (ADR 0105).
        if (now) {
          flashOrphans(objects);
        }
      }}
    >
      <ul>
        {objects.map(({ object, name, at }) => (
          <li key={matchKey(object)}>
            <span title={object.plugin}>{name ?? r.unnamed(object.plugin, objectHex(object))}</span>
            <LocateButton objects={[object]} at={at} />
            <SignButton
              icon={<Eye open />}
              label={r.showAgain}
              onClick={() => setChoices(decisions.show([object]))}
            />
          </li>
        ))}
      </ul>
    </Disclosure>
  );
}

interface WorkListProps {
  groups: { group: Group; items: Item[] }[];
  by: Grouping;
  current: Item | null;
  /** How the filters narrow the groups; a passage's group keeps its decided spots. */
  listing: Listing<Item>;
  /** Whether a search is on: every group with a find is open. */
  searching: boolean;
  decision: (item: Item) => string | null | undefined;
  /** The spots pinned to solve later, by key. */
  pins: Set<string>;
  /** The day a visit in the game found a spot fine, by its key or its place. */
  checkedOf: (item: Item) => number | null;
  /** What a visit in the game found not fine at a spot: by its key or its place. */
  markOf: (item: Item) => NotFineMark | null;
  onPick: (item: Item) => void;
  /** The passage framed in the view, by key. */
  passageAt: string | null;
  /** Frames a passage in the view, to decide it as a whole (ADR 0072). */
  onPassage: (key: string) => void;
  /** What the patch hides without a conflict, by the key of the region it stands in (ADR 0102). */
  orphans: Map<string, { group: Group; objects: Orphan[] }>;
  /** The spot gone to from an object's card (ADR 0102): its group opens, and it is marked. */
  revealed: { key: string; at: number } | null;
}

/** The spots by group; the group of the current spot is open, others open on a click. */
export function WorkList({
  groups,
  by,
  current,
  listing,
  searching,
  decision,
  pins,
  checkedOf,
  markOf,
  onPick,
  passageAt,
  onPassage,
  orphans,
  revealed,
}: WorkListProps) {
  const r = useObjectReasonTexts();
  const { t, lang } = useSession();
  const g = gameCheckTexts[lang];
  const pinText = usePinTexts();
  const [open, setOpen] = useState<Set<string>>(new Set());
  const currentGroup = current === null ? null : groupOf(current, by).key;
  const list = useRef<HTMLDivElement>(null);
  // The current spot stays in sight when it changes.
  const currentKey = current?.key;
  useEffect(() => {
    if (currentKey === undefined) {
      return;
    }
    const row = list.current?.querySelector<HTMLElement>(`[data-key="${CSS.escape(currentKey)}"]`);
    row?.scrollIntoView({ block: "nearest" });
  }, [currentKey]);
  // A spot gone to from an object's card: its group opens, and it comes into sight.
  const marked = current === null ? (revealed?.key ?? null) : null;
  // biome-ignore lint/correctness/useExhaustiveDependencies: only a new reveal opens a group.
  useEffect(() => {
    const found = groups.find(({ items }) => items.some((item) => item.key === revealed?.key));
    if (revealed === null || found === undefined) {
      return;
    }
    setOpen((before) => new Set([...before, found.group.key]));
    window.requestAnimationFrame(() => {
      const row = list.current?.querySelector<HTMLElement>(
        `[data-key="${CSS.escape(revealed.key)}"]`,
      );
      row?.scrollIntoView({ block: "nearest" });
    });
  }, [revealed]);

  // Regions with nothing but objects hidden without a conflict come last.
  const listed = new Set(groups.map(({ group }) => group.key));
  const alone = [...orphans.values()].filter(({ group }) => !listed.has(group.key));
  return (
    <div className="work-list" ref={list}>
      {groups.map(({ group, items }) => {
        // A passage is a checklist: its decided spots go below, never away.
        const checklist = group.passage !== undefined;
        const visible = rowsOf(items, checklist, listing);
        const without = orphans.get(group.key)?.objects ?? [];
        if (visible.length === 0 && without.length === 0) {
          return null;
        }
        const isOpen = searching || open.has(group.key) || group.key === currentGroup;
        const decided = items.filter((item) => decision(item) !== undefined).length;
        const kinds = KINDS_WORST_FIRST.map((kind) => ({
          kind,
          count: items.filter((item) => item.kind === kind).length,
        })).filter((entry) => entry.count > 0);
        return (
          <section
            className="work-group"
            key={group.key}
            data-done={decided === items.length || undefined}
          >
            <button
              type="button"
              className="work-group-head"
              aria-expanded={isOpen}
              aria-current={
                group.passage !== undefined && group.passage === passageAt ? "true" : undefined
              }
              data-passage={group.passage === undefined ? undefined : true}
              onClick={(event) => {
                // The sign of what is hidden without a conflict makes it glow in the view
                // (ADR 0105), and opens the list of it; it never closes the group.
                if (
                  without.length > 0 &&
                  event.target instanceof Element &&
                  event.target.closest(".icon-badge") !== null
                ) {
                  flashOrphans(without);
                  if (!isOpen) {
                    setOpen(new Set(open).add(group.key));
                  }
                  return;
                }
                const next = new Set(open);
                // A passage's name frames the passage; it closes only when framed already.
                if (group.passage !== undefined && group.passage !== passageAt) {
                  next.add(group.key);
                  onPassage(group.passage);
                } else if (isOpen) {
                  next.delete(group.key);
                } else {
                  next.add(group.key);
                }
                setOpen(next);
              }}
            >
              <span className="work-group-name">
                {group.label}
                {group.aside !== null && <span className="aside"> · {group.aside}</span>}
              </span>
              <span className="work-group-counts">
                {kinds.map(({ kind, count }) => (
                  <Chip key={kind} colour={`var(--spot-${kind})`} title={t.spotKinds[kind]}>
                    <span className="visually-hidden">{t.spotKinds[kind]} </span>
                    {count}
                  </Chip>
                ))}
                {without.length > 0 && (
                  <IconBadge
                    icon={<Eye open={false} />}
                    count={without.length}
                    label={`${r.withoutConflict} · ${r.flashHint}`}
                    tone="warning"
                  />
                )}
                <span className="aside">
                  {decided}/{items.length}
                </span>
              </span>
            </button>
            {isOpen && without.length > 0 && <Orphans objects={without} />}
            {isOpen && (
              <ul className="work-items">
                {visible.map((item, index) => {
                  const day = checkedOf(item);
                  const mark = markOf(item);
                  return (
                    <li
                      key={item.key}
                      className={
                        index > 0 && visible[index - 1]?.passage === item.passage
                          ? "work-in-passage"
                          : undefined
                      }
                    >
                      <button
                        type="button"
                        className="work-item"
                        aria-current={item === current || item.key === marked ? "true" : undefined}
                        data-key={item.key}
                        data-done={(checklist && decision(item) !== undefined) || undefined}
                        onClick={() => onPick(item)}
                      >
                        <PlaceIcon shape="circle" origin="spot" kind={item.kind} />
                        <span className="work-item-text">
                          <span className="work-item-names">
                            {[
                              ...new Set(
                                item.sides.map((side) => side.parts[0]?.name ?? side.plugin),
                              ),
                            ].join(" · ")}
                          </span>
                          <span className="aside">
                            {by === "mods"
                              ? item.region.label
                              : item.sides.map((side) => side.plugin).join(" · ")}
                          </span>
                        </span>
                        {pins.has(item.key) && (
                          <span className="work-pin" title={pinText.pinned}>
                            <PinIcon />
                          </span>
                        )}
                        {day !== null && (
                          <span
                            className="work-checked-mark"
                            title={g.checkedBadge(dayOf(day, lang))}
                          >
                            <Icon of={Check} />
                          </span>
                        )}
                        {mark !== null && <NotFineSign mark={mark} className="work-checked-mark" />}
                        <Status decided={decision(item)} doors={item.spot.doors} />
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </section>
        );
      })}
      {alone.map(({ group, objects }) => (
        <section className="work-group" key={group.key}>
          <div className="work-group-head work-group-plain">
            <span className="work-group-name">
              {group.label}
              {group.aside !== null && <span className="aside"> · {group.aside}</span>}
            </span>
            <span className="work-group-counts">
              <IconBadge
                icon={<Eye open={false} />}
                count={objects.length}
                label={`${r.withoutConflict} · ${r.flashHint}`}
                tone="warning"
                onClick={() => flashOrphans(objects)}
              />
            </span>
          </div>
          <Orphans objects={objects} />
        </section>
      ))}
    </div>
  );
}

/** What is decided for a spot, as a small mark. */
function Status({
  decided,
  doors,
}: {
  decided: string | null | undefined;
  /** The spot's doors, where it is a group of stacked doors. */
  doors?: DoorGroup | null;
}) {
  const { t, lang } = useSession();
  if (decided === undefined) {
    return <span className="work-status open">{t.workOpen}</span>;
  }
  // Merged doors: the one kept is named (ADR 0067).
  const kept = keptLabel(doors, decided);
  if (kept !== null) {
    return <span className="work-status hidden">{doorTexts[lang].statusKept(kept)}</span>;
  }
  if (decided === null) {
    return <span className="work-status kept">{t.workKept}</span>;
  }
  return (
    <span className="work-status hidden" title={t.workHidden(decided)}>
      {t.workHidden(pluginName(decided))}
    </span>
  );
}
