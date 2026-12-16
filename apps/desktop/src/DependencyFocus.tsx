// One mod's dependencies at a time, the default of the Mods page's
// "Dependencies" tab: what its plugins need and what needs them, two steps
// each way, with the plugins that are not loaded marked as removed. The
// whole load order as arcs is one click away (DependencyView); with
// hundreds of plugins that picture is for finding a place, this list for
// reading it.

import { use, useEffect, useMemo, useState } from "react";
import { InfoTip } from "./info-tip";
import "./removal.css";
import {
  type DependencyGraph,
  dependentsLevel,
  focusOf,
  type Group,
  modsInGraph,
  mostNeeded,
  pluginsOfMod,
  search,
  stem,
} from "./dependencies";
import { useDependencyTexts } from "./dependency-texts";
import type { MissingMaster } from "./generated/rendered-report";
import { DependencyContext } from "./ModDependencies";
import { useRemovalTexts } from "./removal-texts";
import { EmptyState, SearchField } from "./ui/kit";

/** How many hits a search lists. */
const RESULTS = 12;

/** How many groups a level lists before the rest is counted. */
const SHORT = 12;

/** What the focused view looks at. */
type Pick =
  | { kind: "mod"; id: string; label: string }
  | { kind: "plugin"; place: number }
  | { kind: "missing"; plugin: string };

/** The focused view of one mod's, plugin's or missing plugin's dependencies. */
export function DependencyFocus({ onWhole }: { onWhole: () => void }) {
  const { graph, pickAt, missing = [] } = use(DependencyContext);
  const d = useDependencyTexts();
  const r = useRemovalTexts();
  const [pick, setPick] = useState<Pick | null>(null);
  const [needle, setNeedle] = useState("");
  // A plugin another page asked for.
  useEffect(() => {
    const place = pickAt == null ? undefined : graph?.byName.get(pickAt.plugin.toLowerCase());
    if (place !== undefined) {
      setPick({ kind: "plugin", place });
    }
  }, [graph, pickAt]);
  const mods = useMemo(() => (graph === null ? [] : modsInGraph(graph)), [graph]);
  const found = useMemo(() => {
    const wanted = needle.trim().toLowerCase();
    if (graph === null || wanted === "") {
      return [];
    }
    const byMod = mods.filter((group) => group.label.toLowerCase().includes(wanted));
    const byPlugin = search(graph, needle).filter(
      (node) => !byMod.some((group) => group.plugins.includes(node.index)),
    );
    const gone = missing.filter((entry) => entry.plugin.toLowerCase().includes(wanted));
    return [
      ...byMod.map((group): [string, Pick] => [
        group.label,
        group.modId === null
          ? { kind: "plugin", place: group.plugins[0] ?? 0 }
          : { kind: "mod", id: group.modId, label: group.label },
      ]),
      ...gone.map((entry): [string, Pick] => [
        entry.plugin,
        { kind: "missing", plugin: entry.plugin },
      ]),
      ...byPlugin.map((node): [string, Pick] => [node.name, { kind: "plugin", place: node.index }]),
    ];
  }, [graph, mods, missing, needle]);

  if (graph === null || graph.nodes.length === 0) {
    return <EmptyState>{d.noLoadOrder}</EmptyState>;
  }

  return (
    <section className="dep-page dep-focus">
      <div className="dep-focus-pick">
        <div className="removal-buttons">
          <SearchField
            value={needle}
            onChange={setNeedle}
            placeholder={r.focusSearch}
            onEnter={() => {
              const first = found[0];
              if (first !== undefined) {
                setPick(first[1]);
                setNeedle("");
              }
            }}
          />
          <span className="aside">{r.modsCount(mods.length)}</span>
          <button type="button" className="small" onClick={onWhole}>
            {r.wholeOrder}
          </button>
        </div>
        {found.length > 0 && (
          <ul className="dep-results">
            {found.slice(0, RESULTS).map(([label, target]) => (
              <li key={`${target.kind}:${label}`}>
                <button
                  type="button"
                  className="small"
                  onClick={() => {
                    setPick(target);
                    setNeedle("");
                  }}
                >
                  {label}
                </button>
              </li>
            ))}
            {found.length > RESULTS && <li className="aside">+{found.length - RESULTS}</li>}
          </ul>
        )}
      </div>
      {pick === null ? (
        <Start graph={graph} missing={missing} onPick={setPick} />
      ) : (
        <Focused graph={graph} pick={pick} missing={missing} onPick={setPick} />
      )}
    </section>
  );
}

/** What the view offers before anything is picked: what is missing, and what is needed most. */
function Start({
  graph,
  missing,
  onPick,
}: {
  graph: DependencyGraph;
  missing: MissingMaster[];
  onPick: (pick: Pick) => void;
}) {
  const d = useDependencyTexts();
  const r = useRemovalTexts();
  // The plugins most needed, each mod once.
  const top = mostNeeded(graph, 16)
    .filter(
      (node, index, all) =>
        node.modId === null || all.findIndex((other) => other.modId === node.modId) === index,
    )
    .slice(0, 8);
  return (
    <div className="dep-detail">
      <div className="hint-row">
        <InfoTip text={r.focusHint} />
      </div>
      {missing.length > 0 && (
        <>
          <h4>{r.missingTitle}</h4>
          <ul className="dep-top">
            {missing.map((entry) => (
              <li key={entry.plugin}>
                <button
                  type="button"
                  className="dep-plugin"
                  onClick={() => onPick({ kind: "missing", plugin: entry.plugin })}
                >
                  {entry.plugin}
                </button>
                <MissingTag entry={entry} />
                <span className="aside">{r.neededByCount(entry.dependents.length)}</span>
              </li>
            ))}
          </ul>
        </>
      )}
      {top.length > 0 && (
        <>
          <h4>{d.mostNeeded}</h4>
          <ul className="dep-top">
            {top.map((node) => (
              <li key={node.index}>
                <button
                  type="button"
                  className="dep-plugin"
                  onClick={() =>
                    onPick(
                      node.modId !== null && node.hasPage
                        ? { kind: "mod", id: node.modId, label: node.modName ?? node.name }
                        : { kind: "plugin", place: node.index },
                    )
                  }
                >
                  {node.modName ?? node.name}
                </button>
                <span className="aside">{d.dependentsCount(node.dependents.length)}</span>
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}

/** Where a plugin that is not loaded is: switched off with a mod, or not installed. */
function MissingTag({ entry }: { entry: MissingMaster }) {
  const r = useRemovalTexts();
  return (
    <>
      <span className="dep-removed">{entry.source == null ? r.missingTag : r.removed}</span>
      <span className="aside">
        {entry.source == null ? r.notInstalled : r.offWith(entry.source.name)}
      </span>
    </>
  );
}

/** The two sides of what was picked, two levels each. */
function Focused({
  graph,
  pick,
  missing,
  onPick,
}: {
  graph: DependencyGraph;
  pick: Pick;
  missing: MissingMaster[];
  onPick: (pick: Pick | null) => void;
}) {
  const d = useDependencyTexts();
  const r = useRemovalTexts();
  const { openMod } = use(DependencyContext);
  const gone =
    pick.kind === "missing"
      ? missing.find((entry) => entry.plugin.toLowerCase() === pick.plugin.toLowerCase())
      : undefined;
  // The plugins looked at; for a plugin that is not loaded, those that need it.
  const focus = useMemo(() => {
    switch (pick.kind) {
      case "mod":
        return pluginsOfMod(graph, pick.id);
      case "plugin":
        return [pick.place];
      case "missing":
        return (gone?.dependents ?? []).flatMap((name) => {
          const place = graph.byName.get(name.toLowerCase());
          return place === undefined ? [] : [place];
        });
    }
  }, [graph, pick, gone]);
  const sides = useMemo(() => focusOf(graph, focus), [graph, focus]);
  const leftBehind = useMemo(() => dependentsLevel(graph, focus), [graph, focus]);
  // What the picked plugins need that is not loaded.
  const notLoaded = useMemo(() => {
    if (pick.kind === "missing") {
      return [];
    }
    const names = new Set<string>();
    for (const place of focus) {
      for (const master of graph.nodes[place]?.missing ?? []) {
        names.add(master);
      }
    }
    return [...names].map(
      (name) =>
        missing.find((entry) => entry.plugin.toLowerCase() === name.toLowerCase()) ?? {
          plugin: name,
          fileThere: false,
          dependents: [],
        },
    );
  }, [graph, focus, missing, pick]);

  const title =
    pick.kind === "mod"
      ? pick.label
      : pick.kind === "plugin"
        ? (graph.nodes[pick.place]?.name ?? "")
        : pick.plugin;
  const pickGroup = (group: Group) =>
    onPick(
      group.modId !== null
        ? { kind: "mod", id: group.modId, label: group.label }
        : { kind: "plugin", place: group.plugins[0] ?? 0 },
    );

  return (
    <div className="dep-detail">
      <div className="dep-detail-head">
        <h3>{title}</h3>
        {gone !== undefined && (
          <>
            <MissingTag entry={gone} />
            <span className="aside">{r.neededByCount(gone.dependents.length)}</span>
          </>
        )}
        {pick.kind === "mod" && (
          <button type="button" className="link-button" onClick={() => openMod(pick.id)}>
            {d.fromMod(pick.label)}
          </button>
        )}
        {pick.kind === "plugin" && graph.nodes[pick.place]?.modName != null && (
          <span className="aside">{d.fromMod(graph.nodes[pick.place]?.modName ?? "")}</span>
        )}
        <button type="button" className="small quiet" onClick={() => onPick(null)}>
          {d.clear}
        </button>
      </div>
      {pick.kind === "mod" && (
        <p className="aside">
          {d.ownPlugins(focus.map((place) => graph.nodes[place]?.name ?? "").join(", "))}
        </p>
      )}
      <div className="dep-focus-sides">
        {pick.kind !== "missing" && (
          <Side
            title={d.needs}
            groups={sides.needs.groups}
            next={sides.needs.next}
            graph={graph}
            removed={notLoaded}
            onGroup={pickGroup}
            onRemoved={(plugin) => onPick({ kind: "missing", plugin })}
          />
        )}
        <Side
          title={d.neededBy}
          groups={pick.kind === "missing" ? leftBehind.groups : sides.neededBy.groups}
          next={pick.kind === "missing" ? leftBehind.next : sides.neededBy.next}
          graph={graph}
          removed={[]}
          onGroup={pickGroup}
          onRemoved={() => {}}
        />
      </div>
      {notLoaded.length > 0 && <p className="aside">{d.notLoadedNote}</p>}
    </div>
  );
}

/** One side of the focused view: the first level by mod, the second under each. */
function Side({
  title,
  groups,
  next,
  graph,
  removed,
  onGroup,
  onRemoved,
}: {
  title: string;
  groups: Group[];
  next: Map<string, Group[]>;
  graph: DependencyGraph;
  /** Plugins needed that are not loaded, listed first. */
  removed: MissingMaster[];
  onGroup: (group: Group) => void;
  onRemoved: (plugin: string) => void;
}) {
  const r = useRemovalTexts();
  const [all, setAll] = useState(false);
  const shown = all ? groups : groups.slice(0, SHORT);
  return (
    <div className="dep-focus-side">
      <h4>{title}</h4>
      {groups.length === 0 && removed.length === 0 ? (
        <p className="aside">{r.nothing}</p>
      ) : (
        <ul className="dep-focus-tree">
          {removed.map((entry) => (
            <li key={`removed:${entry.plugin}`}>
              <span className="dep-focus-entry">
                <button
                  type="button"
                  className="dep-plugin"
                  onClick={() => onRemoved(entry.plugin)}
                >
                  {stem(entry.plugin)}
                </button>
                <MissingTag entry={entry} />
              </span>
            </li>
          ))}
          {shown.map((group) => {
            const further = next.get(group.key) ?? [];
            return (
              <li key={group.key}>
                <span className="dep-focus-entry">
                  <button type="button" className="link-button" onClick={() => onGroup(group)}>
                    {group.label}
                  </button>
                  {!group.solo && (
                    <span className="aside">
                      {group.plugins.map((place) => graph.nodes[place]?.name ?? "").join(", ")}
                    </span>
                  )}
                </span>
                {further.length > 0 && (
                  <ul className="dep-focus-next" aria-label={r.through(group.label)}>
                    {further.slice(0, SHORT).map((inner) => (
                      <li key={inner.key}>
                        <button
                          type="button"
                          className="link-button"
                          onClick={() => onGroup(inner)}
                        >
                          {inner.label}
                        </button>
                      </li>
                    ))}
                    {further.length > SHORT && <li className="aside">+{further.length - SHORT}</li>}
                  </ul>
                )}
              </li>
            );
          })}
        </ul>
      )}
      {groups.length > SHORT && (
        <button type="button" className="small quiet" onClick={() => setAll(!all)}>
          {all ? "−" : `+${groups.length - SHORT}`}
        </button>
      )}
    </div>
  );
}
