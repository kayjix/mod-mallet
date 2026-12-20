// The head of the collisions' worklist: what is left to decide, the filter
// menu, how the list is grouped, and the search with its order.

import type { Dispatch, ReactNode, SetStateAction } from "react";
import { useSession } from "./Actions";
import { collisionsBarTexts } from "./collisions-bar-texts";
import { type Grouping, remember, SORTINGS, type Sorting } from "./collisions-model";
import { collisionsTexts } from "./collisions-texts";
import { KINDS_WORST_FIRST, type WorkKind } from "./map-places";
import { usePassageTexts } from "./passage-texts";
import { PinIcon, usePinTexts } from "./pins";
import { Select } from "./ui/controls";
import { FilterMenu } from "./ui/filter-menu";
import { SearchSort, Toolbar } from "./ui/kit";
import { ListProgress } from "./work-list-bits";

/** What the worklist toolbar shows and changes. */
export interface WorklistToolbarProps {
  /** The buttons that take suggestions and write the patch. */
  actions: ReactNode;
  /** The spots decided, and all in the list. */
  decided: number;
  total: number;
  /** The open spots of the kinds switched off, by kind, and all together. */
  notShown: { kind: WorkKind; open: number }[];
  notShownCount: number;
  /** The advice about mods that collide widely. */
  banners: ReactNode;
  /** The kinds listed, and how many spots each has. */
  kinds: ReadonlySet<WorkKind>;
  counts: Record<WorkKind, number>;
  setKinds: Dispatch<SetStateAction<Set<WorkKind>>>;
  hideDecided: boolean;
  setHideDecided: Dispatch<SetStateAction<boolean>>;
  /** The spots pinned, and whether only they are listed. */
  pinned: number;
  pinnedOnly: boolean;
  setPinnedOnly: Dispatch<SetStateAction<boolean>>;
  /** How many filters narrow the list. */
  activeFilters: number;
  by: Grouping;
  onBy: (by: Grouping) => void;
  query: string;
  onQuery: (query: string) => void;
  sort: Sorting;
  onSort: (sort: Sorting) => void;
}

/** The toolbar over the worklist. */
export function WorklistToolbar(props: WorklistToolbarProps) {
  const { t, lang } = useSession();
  const own = collisionsTexts[lang];
  const bar = collisionsBarTexts[lang];
  const p = usePassageTexts();
  const pinText = usePinTexts();
  const { kinds, by, notShown, notShownCount } = props;
  return (
    <Toolbar stacked className="work-filters">
      <div className="work-actions">
        {props.actions}
        <ListProgress
          decided={props.decided}
          total={props.total}
          asideCount={notShownCount}
          aside={
            notShownCount > 0
              ? own.notShown(
                  notShownCount,
                  notShown.map((entry) => `${t.spotKinds[entry.kind]} ${entry.open}`).join(", "),
                )
              : null
          }
        />
      </div>
      {props.banners}
      <div className="work-filter-row">
        <FilterMenu
          label={bar.filter}
          active={props.activeFilters}
          activeHint={bar.filterActive(props.activeFilters)}
          groups={[
            KINDS_WORST_FIRST.map((kind) => ({
              id: kind,
              on: kinds.has(kind),
              colour: `var(--spot-${kind})`,
              label: t.spotKinds[kind],
              count: props.counts[kind],
              hint: t.spotKindHints[kind],
              onChange: (on: boolean) => {
                const next = new Set(kinds);
                if (on) {
                  next.add(kind);
                } else {
                  next.delete(kind);
                }
                props.setKinds(next);
                remember("mallet.workKinds3", [...next].join(","));
              },
            })),
            [
              {
                id: "hide-decided",
                on: props.hideDecided,
                label: t.workHideDecided,
                onChange: (on: boolean) => {
                  props.setHideDecided(on);
                  remember("mallet.workHideDecided", on ? "on" : "off");
                },
              },
              ...(props.pinned > 0 || props.pinnedOnly
                ? [
                    {
                      id: "pinned",
                      on: props.pinnedOnly,
                      icon: <PinIcon />,
                      label: pinText.filter(props.pinned),
                      onChange: (on: boolean) => {
                        props.setPinnedOnly(on);
                        remember("mallet.workPinned", on ? "on" : "off");
                      },
                    },
                  ]
                : []),
            ],
          ]}
        />
        <label className="work-group-by">
          <span className="aside">{t.workGroupBy}</span>
          <Select
            className="small"
            value={by}
            title={bar.groupHint[by]}
            onChange={(event) => props.onBy(event.target.value as Grouping)}
          >
            <option value="region" title={bar.groupHint.region}>
              {t.workByRegion}
            </option>
            <option value="mods" title={bar.groupHint.mods}>
              {t.workByMods}
            </option>
            <option value="passage" title={bar.groupHint.passage}>
              {p.groupBy}
            </option>
          </Select>
        </label>
      </div>
      <SearchSort
        value={props.query}
        onChange={props.onQuery}
        placeholder={t.workSearch}
        orders={SORTINGS.map((id) => ({
          id,
          label: own.orders[id],
          up: id.endsWith("up"),
        }))}
        order={props.sort}
        onOrder={props.onSort}
      />
    </Toolbar>
  );
}
