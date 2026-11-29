// What removing or switching off a mod left behind, gathered in one place
// for the task page: every plugin whose master is gone and every installer
// option made for it, grouped by what went, with one recommended step per
// mod. The engine names the way out of each finding (its first action,
// `wayOut`, `gone`); this only groups and merges.

import { HANDED_ON } from "./action-outcomes.ts";
import type { Action, RenderedAction, RenderedFinding } from "./generated/rendered-report";

/** The kinds a removal leaves behind. */
export const MASTER_MISSING = "plugins.master-missing";
export const OPTIONS_NO_LONGER_FIT = "installer.options-no-longer-fit";

/** How many plugins the mod manager switches off in one request. */
const PLUGINS_PER_REQUEST = 50;

/** The way a step takes, the engine's `wayOut`. */
export type StepWay = "reinstall" | "patch-mod" | "plugin" | "other";

/** One recommended step: an action and the findings it settles. */
export interface RemovalStep {
  /** The action, as one key, so that the same step is listed once. */
  key: string;
  /** The action with its words. */
  action: RenderedAction;
  /** Which way it is. */
  way: StepWay;
  /** The findings it settles. */
  findings: RenderedFinding[];
  /** The plugins it takes out, by file name. */
  plugins: string[];
  /** The installer options it leaves out, as `step › group › option`. */
  options: string[];
}

/** What a removed or switched-off mod left behind. */
export interface RemovalGroup {
  /** What went: the mod, or the plugin where no mod is known. */
  gone: string;
  /** One step per mod that is left behind, reinstalls first. */
  steps: RemovalStep[];
  /** Switching the mod that went back on, where the mod manager still has it. */
  back: RenderedAction | null;
  /** The plugins of the group that lose a master. */
  plugins: number;
}

const WAY_ORDER: Record<StepWay, number> = { reinstall: 0, "patch-mod": 1, plugin: 2, other: 3 };

/** An argument of a finding as text, empty if it has none. */
function text(rendered: RenderedFinding, name: string): string {
  const value = rendered.finding.args[name];
  return typeof value === "string" ? value : "";
}

/** The same action spelt the same way, whatever the order of its fields. */
export function actionKey(action: Action): string {
  const sorted = (value: unknown): unknown =>
    Array.isArray(value)
      ? value.map(sorted)
      : value !== null && typeof value === "object"
        ? Object.fromEntries(
            Object.entries(value as Record<string, unknown>)
              .sort(([a], [b]) => a.localeCompare(b))
              .map(([key, inner]) => [key, sorted(inner)]),
          )
        : value;
  return JSON.stringify(sorted(action));
}

/** The way a finding's first action takes. */
function wayOf(rendered: RenderedFinding): StepWay {
  if (rendered.finding.kind === OPTIONS_NO_LONGER_FIT) {
    return "reinstall";
  }
  const way = text(rendered, "wayOut");
  return way === "reinstall" || way === "patch-mod" || way === "plugin" ? way : "other";
}

/** The parts of a list argument, split at commas. */
function listOf(rendered: RenderedFinding, name: string): string[] {
  return text(rendered, name)
    .split(", ")
    .filter((part) => part !== "");
}

/**
 * The groups of what removals left behind, from the findings the task page
 * lists, the group with the most plugins first. Findings set aside and
 * findings that name nothing that went are left out.
 */
export function removalGroups(findings: RenderedFinding[], ignored: Set<string>): RemovalGroup[] {
  const groups = new Map<string, RemovalGroup>();
  for (const rendered of findings) {
    const { kind, id } = rendered.finding;
    if ((kind !== MASTER_MISSING && kind !== OPTIONS_NO_LONGER_FIT) || ignored.has(id)) {
      continue;
    }
    const gone = text(rendered, "gone");
    const first = rendered.actions[0];
    if (gone === "" || first === undefined) {
      continue;
    }
    let group = groups.get(gone);
    if (group === undefined) {
      group = { gone, steps: [], back: null, plugins: 0 };
      groups.set(gone, group);
    }
    const key = actionKey(first.action);
    let step = group.steps.find((candidate) => candidate.key === key);
    if (step === undefined) {
      step = { key, action: first, way: wayOf(rendered), findings: [], plugins: [], options: [] };
      group.steps.push(step);
    }
    step.findings.push(rendered);
    if (kind === MASTER_MISSING) {
      group.plugins += 1;
      const plugin = text(rendered, "plugin");
      if (plugin !== "" && !step.plugins.includes(plugin)) {
        step.plugins.push(plugin);
      }
      if (group.back === null) {
        group.back =
          rendered.actions.find((available) => available.action.type === "enable-mod") ?? null;
      }
    } else {
      for (const plugin of listOf(rendered, "plugins")) {
        if (!step.plugins.includes(plugin)) {
          step.plugins.push(plugin);
        }
      }
    }
    if (first.action.type === "reinstall-mod") {
      for (const left of first.leaveOut ?? []) {
        const { step: page, group: part, option } = left.tick;
        const place = [page, part, option].filter((name) => name.trim() !== "").join(" › ");
        if (!step.options.includes(place)) {
          step.options.push(place);
        }
      }
    }
  }
  for (const group of groups.values()) {
    group.steps.sort((a, b) => WAY_ORDER[a.way] - WAY_ORDER[b.way]);
  }
  return [...groups.values()].sort((a, b) => b.plugins - a.plugins || a.gone.localeCompare(b.gone));
}

/** One request of "take every step", with the steps it settles, by key. */
export interface StepRequest {
  /** The request to the mod manager. */
  action: Action;
  /** The keys of the steps whose outcome is this request's. */
  keys: string[];
}

/**
 * The requests that take every step of a group, in order: reinstalls and
 * mods switched off one by one, the plugins to switch off merged into as
 * few requests as the mod manager takes. Each request names the steps it
 * settles; a step whose plugins are split over two requests is named by
 * both.
 */
export function requestsToRun(group: RemovalGroup): StepRequest[] {
  const requests: StepRequest[] = [];
  const plugins: string[] = [];
  for (const step of group.steps) {
    const { action } = step.action;
    if (action.type === "disable-plugins") {
      for (const plugin of action.plugins) {
        if (!plugins.some((known) => known.toLowerCase() === plugin.toLowerCase())) {
          plugins.push(plugin);
        }
      }
    } else {
      requests.push({ action, keys: [step.key] });
    }
  }
  for (let from = 0; from < plugins.length; from += PLUGINS_PER_REQUEST) {
    const chunk = plugins.slice(from, from + PLUGINS_PER_REQUEST);
    const lower = new Set(chunk.map((plugin) => plugin.toLowerCase()));
    const keys = group.steps
      .filter(
        ({ action: { action } }) =>
          action.type === "disable-plugins" &&
          action.plugins.some((plugin) => lower.has(plugin.toLowerCase())),
      )
      .map((step) => step.key);
    requests.push({ action: { type: "disable-plugins", plugins: chunk }, keys });
  }
  return requests;
}

/**
 * What became of each step after one more request: `result` for each of
 * `keys`. A step that a request of the same run did not hand on keeps
 * that outcome, even when another request for it went through: half its
 * plugins switched off is not the step taken. `spoilt` holds those steps
 * for the run, and is added to.
 */
export function withOutcome<T extends { outcome: { status: string } }>(
  known: ReadonlyMap<string, T>,
  keys: readonly string[],
  result: T,
  spoilt: Set<string>,
): Map<string, T> {
  const next = new Map(known);
  const handed = HANDED_ON.has(result.outcome.status);
  for (const key of keys) {
    if (handed && spoilt.has(key)) {
      continue;
    }
    if (!handed) {
      spoilt.add(key);
    }
    next.set(key, result);
  }
  return next;
}
