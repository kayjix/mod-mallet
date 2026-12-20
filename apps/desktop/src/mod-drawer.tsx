// A mod's page as a side panel (ADR 0121, package 7.11): an opened mod on
// the Mods page shows here, beside the list, in tabs: what was found, what
// it collides with, what of it is covered or covers, what its plugins need
// and the trouble report. Long lists show their first few and a button for
// the rest, so that where a mod ends is clear.

import { X } from "lucide-react";
import { use, useMemo, useState } from "react";
import { useSession } from "./Actions";
import { duelNames } from "./Duels";
import { pluginsOfMod } from "./dependencies";
import type { RenderedReport } from "./generated/rendered-report";
import { DependencyContext, ModDependencies } from "./ModDependencies";
import { KINDS_WORST_FIRST } from "./map-step";
import { useModDrawerTexts } from "./mod-drawer-texts";
import { duelTopicIndexes, firstTab, type ModState, type ModTab, tabsOf } from "./mod-state";
import { useOverviewTexts } from "./overview-texts";
import type { Cluster } from "./review-clusters";
import { StillLoadedHelp } from "./still-loaded";
import { FindingRow } from "./Tasks";
import { GradeChip, TroubleSection } from "./trouble-panel";
import { IconButton } from "./ui/controls";
import { Chip, Tabs } from "./ui/kit";
import { CappedList } from "./ui/pager";
import { COLLIDES_WIDELY, toneOf, WideAdvice } from "./wide-advice";
import "./mod-drawer.css";

/** The suggestion that a mod collides widely, if there is one (ADR 0043). */
export const wideOf = (state: ModState) =>
  state.advice.find((rendered) => rendered.finding.kind === COLLIDES_WIDELY);

/** The findings tab: what was found, then the recommendations. */
function FindingsPanel({
  problems,
  advice,
}: {
  problems: ModState["problems"];
  advice: ModState["advice"];
}) {
  const o = useOverviewTexts();
  const d = useModDrawerTexts();
  if (problems.length === 0 && advice.length === 0) {
    return <p className="aside">{d.empty.findings}</p>;
  }
  return (
    <>
      {problems.length > 0 && (
        <div className="mod-section tasks">
          <h3>{o.sectionFindings}</h3>
          <CappedList
            items={problems}
            size={6}
            render={(rendered) => <FindingRow key={rendered.finding.id} rendered={rendered} />}
          />
        </div>
      )}
      {advice.length > 0 && (
        <div className="mod-section tasks">
          <h3>
            {o.sectionAdvice} <span className="tag optional-tag">{o.optional}</span>
          </h3>
          <CappedList
            items={advice}
            size={4}
            render={(rendered) => <FindingRow key={rendered.finding.id} rendered={rendered} />}
          />
        </div>
      )}
    </>
  );
}

/** The collisions tab: one line per other mod, with the kinds and a way to decide. */
function CollisionsPanel({ state }: { state: ModState }) {
  const { t, decideSpot } = useSession();
  const o = useOverviewTexts();
  const d = useModDrawerTexts();
  if (state.collisions.length === 0) {
    return <p className="aside">{d.empty.collisions}</p>;
  }
  return (
    <div className="mod-section">
      <h3>{o.sectionCollisions}</h3>
      <CappedList
        className="mod-collisions"
        items={state.collisions}
        size={8}
        render={(collided) => {
          const first = collided.spots.find((spot) => spot.state === "open") ?? collided.spots[0];
          return (
            <li key={collided.other} className="mod-collision">
              <strong>{collided.other}</strong>
              <span className="mod-collision-kinds">
                {KINDS_WORST_FIRST.filter((kind) => collided.kinds[kind] > 0).map((kind) => (
                  <Chip key={kind} colour={`var(--spot-${kind})`}>
                    {t.spotKinds[kind]} {collided.kinds[kind]}
                  </Chip>
                ))}
              </span>
              <span className="aside">
                {o.collisionSpots(collided.open, collided.spots.length)}
              </span>
              {first !== undefined && (
                <button
                  type="button"
                  className={collided.open > 0 ? "small primary" : "small"}
                  onClick={() => decideSpot(first.spot)}
                >
                  {o.decideInWorklist}
                </button>
              )}
            </li>
          );
        }}
      />
    </div>
  );
}

/** The overridden tab: what of the mod wins or loses against another, and what else covers it. */
function OverriddenPanel({ state }: { state: ModState }) {
  const { mods } = useSession();
  const o = useOverviewTexts();
  const d = useModDrawerTexts();
  const rows = useMemo(
    () => [
      ...state.duels.flatMap((rendered) => {
        const names = duelNames(rendered.duel, mods);
        return duelTopicIndexes(rendered).map((index) => {
          const topic = rendered.duel.topics[index];
          const label = rendered.topicLabels[index] ?? topic?.topic ?? "";
          const winner = topic?.winning == null ? undefined : names[topic.winning];
          return {
            key: `${rendered.duel.id}/${topic?.topic}`,
            names: names.join(" · "),
            text: winner === undefined ? o.undecidedTopic(label) : o.wins(label, winner),
          };
        });
      }),
      ...state.overridden.map((rendered) => ({
        key: rendered.finding.id,
        names: null,
        text: rendered.headline,
      })),
    ],
    [state.duels, state.overridden, mods, o],
  );
  if (rows.length === 0) {
    return <p className="aside">{d.empty.overridden}</p>;
  }
  return (
    <div className="mod-section">
      <h3>{o.sectionOverridden}</h3>
      <CappedList
        className="mod-overridden"
        items={rows}
        size={10}
        render={(row) => (
          <li key={row.key}>
            {row.names !== null && <span className="aside">{row.names}</span>} {row.text}
          </li>
        )}
      />
    </div>
  );
}

/**
 * One opened mod. `key` it by the mod, so that another mod starts on its
 * own first tab.
 */
export function ModDrawer({
  state,
  report,
  clusters,
  onClose,
}: {
  state: ModState;
  report?: RenderedReport;
  clusters: readonly Cluster[];
  onClose: () => void;
}) {
  const { showModOnMap, api } = useSession();
  const d = useModDrawerTexts();
  const o = useOverviewTexts();
  const { graph } = use(DependencyContext);
  const { info } = state;
  const wide = wideOf(state);
  // The mod switched off but still in the game leads its page (ADR 0073).
  const still = state.stillLoaded;
  const leads = useMemo(
    () => new Set([wide, still].filter((each) => each !== undefined)),
    [wide, still],
  );
  // The tab is offered only for a mod with a plugin in the load order: without one its page would be blank.
  const hasPlugins = graph !== null && pluginsOfMod(graph, info.mod.id).length > 0;
  const tabs = tabsOf(state, leads, { dependencies: hasPlugins });
  const [chosen, setChosen] = useState<ModTab | null>(null);
  const shown =
    tabs.some((tab) => tab.id === chosen) && chosen !== null ? chosen : firstTab(tabs, state);
  const spotCount = state.collisions.reduce((sum, collided) => sum + collided.spots.length, 0);
  const problems = state.problems.filter((rendered) => !leads.has(rendered));
  const advice = state.advice.filter((rendered) => !leads.has(rendered));
  const page = info.page;
  return (
    <aside
      className="mod-drawer"
      aria-label={d.label(info.mod.name)}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          onClose();
        }
      }}
    >
      <header className="mod-drawer-head">
        <div className="mod-drawer-title">
          <h2>{info.mod.name}</h2>
          <span className="aside">
            {[info.version, info.author].filter((part) => part != null && part !== "").join(" · ")}
          </span>
        </div>
        <span className="mod-state" data-enabled={info.enabled}>
          {info.enabled ? o.enabled : o.disabled}
        </span>
        {report !== undefined && <GradeChip trouble={state.trouble} />}
        {page?.startsWith("https://www.nexusmods.com/") && (
          <button type="button" className="small quiet" onClick={() => api.openPage(page)}>
            {o.page}
          </button>
        )}
        <IconButton icon={X} label={d.close} onClick={onClose} />
      </header>
      <div className="mod-drawer-leads">
        {still !== undefined && <StillLoadedHelp rendered={still} lead spots={spotCount} />}
        {wide !== undefined && (
          <WideAdvice
            rendered={wide}
            onShowMod={toneOf(wide) === "keep" ? undefined : () => showModOnMap(info.mod.name)}
          />
        )}
      </div>
      <Tabs
        label={d.tabsLabel}
        items={tabs.map((tab) => ({
          id: tab.id,
          label: d.tabs[tab.id],
          count: tab.count !== null && tab.count > 0 ? tab.count : undefined,
        }))}
        value={shown}
        onChange={setChosen}
      />
      <div className="mod-drawer-body">
        {shown === "findings" && <FindingsPanel problems={problems} advice={advice} />}
        {shown === "collisions" && <CollisionsPanel state={state} />}
        {shown === "overridden" && <OverriddenPanel state={state} />}
        {shown === "dependencies" && <ModDependencies modId={info.mod.id} />}
        {shown === "trouble" && report !== undefined && (
          <TroubleSection report={report} trouble={state.trouble} clusters={clusters} />
        )}
      </div>
    </aside>
  );
}
