// What removing or switching off a mod left behind, where the user works:
// a group "After removing ‹mod›" at the top of the task page with one
// recommended step per mod and a "take all steps" that asks once, and the
// chain shown before a mod is switched off from inside the app.

import { useMemo, useState } from "react";
import { Notice } from "./ui/notice";
import "./removal.css";
import { LinkRepairButton, useSession } from "./Actions";
import { HANDED_ON, UNREACHABLE } from "./action-outcomes";
import {
  buildGraph,
  type ChainEntry,
  chainOf,
  type DependencyGraph,
  pluginsOfMod,
} from "./dependencies";
import type { RenderedOutcome } from "./generated/rendered-outcome";
import type { LoadedPlugin, RenderedFinding } from "./generated/rendered-report";
import {
  type RemovalGroup,
  removalGroups,
  requestsToRun,
  type StepRequest,
  withOutcome,
} from "./removal-chain";
import { useRemovalTexts } from "./removal-texts";

/** The groups of what removals left behind, at the top of "Next up" on the overview while any is open. */
export function RemovalGroups({ findings }: { findings: RenderedFinding[] }) {
  const { ignored } = useSession();
  const groups = useMemo(() => removalGroups(findings, ignored), [findings, ignored]);
  // One runner for every group: an installer with patches for two mods
  // that went is one step in both groups, and is taken once.
  const runner = useRunner();
  if (groups.length === 0) {
    return null;
  }
  return (
    <div className="removal-groups">
      {groups.map((group) => (
        <RemovalPanel key={group.gone} group={group} runner={runner} />
      ))}
    </div>
  );
}

/** What became of the steps, by key, as of one scan. */
interface Outcomes {
  scannedAt: number | null;
  byKey: Map<string, RenderedOutcome>;
}

const NO_OUTCOMES: ReadonlyMap<string, RenderedOutcome> = new Map();

/**
 * Hands actions to the mod manager one after another and keeps what became
 * of each until the next scan: a step handed on and then cancelled in the
 * mod manager is offered again once a scan shows it is still to do.
 */
function useRunner() {
  const { api, lang, linkChanged, scannedAt } = useSession();
  const [kept, setKept] = useState<Outcomes>({ scannedAt, byKey: new Map() });
  const [busy, setBusy] = useState(false);
  const outcomes = kept.scannedAt === scannedAt ? kept.byKey : NO_OUTCOMES;
  const runAll = async (requests: StepRequest[]) => {
    setBusy(true);
    const spoilt = new Set<string>();
    try {
      for (const { keys, action } of requests) {
        let result: RenderedOutcome;
        try {
          result = await api.runAction(action, lang);
        } catch (error: unknown) {
          result = { outcome: { status: "failed" }, message: String(error) };
        }
        setKept((known) => ({
          scannedAt,
          byKey: withOutcome(
            known.scannedAt === scannedAt ? known.byKey : NO_OUTCOMES,
            keys,
            result,
            spoilt,
          ),
        }));
        // When the mod manager cannot be reached, the next step cannot succeed either.
        if (UNREACHABLE.has(result.outcome.status)) {
          break;
        }
      }
    } finally {
      setBusy(false);
      linkChanged();
    }
  };
  return { outcomes, busy, runAll };
}

type Runner = ReturnType<typeof useRunner>;

/** One group: what went, the steps for what it left behind, and the way back. */
function RemovalPanel({ group, runner }: { group: RemovalGroup; runner: Runner }) {
  const { api, lang, linkChanged, mods, rescan, t } = useSession();
  const r = useRemovalTexts();
  const { outcomes: known, busy, runAll } = runner;
  const [asking, setAsking] = useState(false);
  const backKey = `back:${group.gone}`;
  // Only this group's steps, and its way back.
  const outcomes = new Map(
    [...group.steps.map((step) => step.key), backKey].flatMap((key) => {
      const outcome = known.get(key);
      return outcome === undefined ? [] : [[key, outcome] as const];
    }),
  );
  const handed = (key: string) => {
    const status = outcomes.get(key)?.outcome.status;
    return status !== undefined && HANDED_ON.has(status);
  };
  const anyHanded = [...outcomes.values()].some(({ outcome }) => HANDED_ON.has(outcome.status));
  const linkMissing = [...outcomes.values()].some(
    ({ outcome }) => outcome.status === "link-missing",
  );
  const tooOld = [...outcomes.values()].find(({ outcome }) => outcome.status === "unsupported");
  const page = mods.get(group.gone)?.page ?? null;
  const reinstalls = group.steps.some((step) => step.way === "reinstall");

  return (
    <section className="removal-panel" aria-label={r.title(group.gone)}>
      <h3 className="removal-title">{r.title(group.gone)}</h3>
      <p className="removal-intro">{r.intro(group.steps.length)}</p>
      <ol className="removal-steps">
        {group.steps.map((step) => {
          const outcome = outcomes.get(step.key);
          return (
            <li key={step.key} className="removal-step" data-way={step.way}>
              <div className="removal-step-text">
                <span className="removal-step-label">{step.action.label}</span>
                {step.plugins.length > 0 && (
                  <span className="aside">{r.plugins(step.plugins.join(", "))}</span>
                )}
                {step.options.length > 0 && (
                  <span className="aside">{r.options(step.options.join(", "))}</span>
                )}
                {outcome !== undefined && (
                  <span
                    className="removal-outcome"
                    data-status={outcome.outcome.status}
                    role="status"
                  >
                    {handed(step.key) ? r.handed : outcome.message}
                  </span>
                )}
              </div>
              {!handed(step.key) && (
                <button
                  type="button"
                  className="small"
                  title={step.action.description}
                  disabled={busy}
                  onClick={() => void runAll([{ keys: [step.key], action: step.action.action }])}
                >
                  {r.doIt}
                </button>
              )}
            </li>
          );
        })}
      </ol>
      {asking ? (
        <Notice tone="warning" role="alertdialog" className="removal-confirm">
          <p>{r.confirmAll(group.gone)}</p>
          <ul>
            {group.steps.map((step) => (
              <li key={step.key}>{step.action.label}</li>
            ))}
          </ul>
          {reinstalls && <p className="aside">{r.reinstallNote}</p>}
          <span className="removal-buttons">
            <button
              type="button"
              className="primary"
              disabled={busy}
              onClick={() => {
                setAsking(false);
                // A request marks the steps it covers: its own, or every
                // step whose plugins a merged request switches off.
                void runAll(requestsToRun(group));
              }}
            >
              {r.confirmYes(group.steps.length)}
            </button>
            <button type="button" onClick={() => setAsking(false)}>
              {r.cancel}
            </button>
          </span>
        </Notice>
      ) : (
        <span className="removal-buttons">
          <button type="button" className="primary" disabled={busy} onClick={() => setAsking(true)}>
            {r.handleAll(group.steps.length)}
          </button>
          {group.back !== null && (
            <button
              type="button"
              disabled={busy}
              title={group.back.description}
              onClick={() =>
                group.back !== null && void runAll([{ keys: [backKey], action: group.back.action }])
              }
            >
              {r.bringBack(group.gone)}
            </button>
          )}
          {page?.startsWith("https://") === true && (
            <button type="button" className="quiet" onClick={() => api.openPage(page)}>
              {r.getAgain(group.gone)}
            </button>
          )}
          {anyHanded && (
            <button type="button" className="quiet" onClick={rescan}>
              {t.rescan}
            </button>
          )}
          {linkMissing && (
            <button
              type="button"
              disabled={busy}
              onClick={() => void api.installManagerLink(lang).finally(linkChanged)}
            >
              {t.installLink}
            </button>
          )}
          {tooOld !== undefined && <LinkRepairButton status={tooOld.outcome.status} busy={busy} />}
        </span>
      )}
    </section>
  );
}

/** The graph of each load order, made once however many rows ask. */
const graphs = new WeakMap<LoadedPlugin[], DependencyGraph>();

/** What switching off a mod would leave behind, by mod, each with the way out. */
export function useChain(modId: string | null): ChainEntry[] {
  const { loadOrder, mods } = useSession();
  return useMemo(() => {
    if (modId === null || loadOrder === undefined || loadOrder.length === 0) {
      return [];
    }
    let graph = graphs.get(loadOrder);
    if (graph === undefined) {
      graph = buildGraph(loadOrder, [...mods.values()]);
      graphs.set(loadOrder, graph);
    }
    return chainOf(graph, pluginsOfMod(graph, modId));
  }, [modId, loadOrder, mods]);
}

/** The chain of what switching off `mod` would leave behind, before it is switched off. */
export function ChainPreview({ mod, chain }: { mod: string; chain: ChainEntry[] }) {
  const { loadOrder } = useSession();
  const r = useRemovalTexts();
  if (chain.length === 0) {
    return null;
  }
  const names = (entry: ChainEntry) =>
    entry.plugins.map((place) => loadOrder?.[place]?.name ?? "").filter((name) => name !== "");
  const plugins = chain.reduce((sum, entry) => sum + entry.plugins.length, 0);
  return (
    <div className="removal-chain">
      <p>{r.chainTitle(mod, plugins)}</p>
      <ul>
        {chain.map((entry) => (
          <li key={`${entry.modId ?? ""}:${entry.label}`} data-way={entry.way}>
            <span>{r.way[entry.way](entry.label, entry.options.join(", "))}</span>
            <span className="aside">{names(entry).join(", ")}</span>
          </li>
        ))}
      </ul>
      <p className="aside">{r.chainNote}</p>
    </div>
  );
}
