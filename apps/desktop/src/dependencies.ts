// Which plugin needs which (ADR 0068): the load order of the report as a
// graph, and what one plugin or the plugins of one mod need and are
// needed by.

import type { LoadedPlugin, ModInfo } from "./generated/rendered-report";

/** Whether a plugin comes with the game, its Creation Club content or a mod. */
export type WorldOrigin = LoadedPlugin["origin"];

/** An active plugin at its place in the load order. */
export interface PluginNode {
  /** Its place in the load order, from 0. */
  index: number;
  /** The file name, as the load order spells it. */
  name: string;
  /** Whether it comes with the game, the Creation Club or a mod. */
  origin: WorldOrigin;
  /** The mod it comes from, by the mod manager's identity, if known. */
  modId: string | null;
  /** The name to show for its mod, if it comes from one. */
  modName: string | null;
  /** Whether the mod is in the report's list of mods, so it has a page. */
  hasPage: boolean;
  /** The option of its mod's installer that put it in, as `step › group › option`. */
  option: string | null;
  /** The plugins it needs that are loaded, by place. */
  masters: number[];
  /** The plugins it needs that are not loaded, as it names them. */
  missing: string[];
  /** The plugins that need it, by place. */
  dependents: number[];
}

/** A stretch of the load order whose plugins share an origin. */
export interface Band {
  origin: WorldOrigin;
  /** The first place of the stretch. */
  from: number;
  /** The last place of the stretch. */
  to: number;
}

/** The load order as a graph of plugins and the plugins they need. */
export interface DependencyGraph {
  nodes: PluginNode[];
  /** Places by file name in lower case. */
  byName: Map<string, number>;
  /** How many master links join two loaded plugins. */
  links: number;
  /** The stretches of the game's own plugins, the Creation Club and the mods. */
  bands: Band[];
}

/** The load order of a report as a graph, with each plugin's mod named as the mod manager names it. */
export function buildGraph(loadOrder: LoadedPlugin[], mods: ModInfo[]): DependencyGraph {
  const modsById = new Map(mods.map((info) => [info.mod.id, info]));
  const byName = new Map<string, number>();
  for (const [index, plugin] of loadOrder.entries()) {
    byName.set(plugin.name.toLowerCase(), index);
  }
  const nodes: PluginNode[] = loadOrder.map((plugin, index) => {
    const known = plugin.provider == null ? undefined : modsById.get(plugin.provider.id);
    return {
      index,
      name: plugin.name,
      origin: plugin.origin,
      modId: plugin.provider?.id ?? null,
      modName: known?.mod.name ?? plugin.provider?.name ?? null,
      hasPage: known !== undefined,
      option: plugin.option ?? null,
      masters: [],
      missing: [],
      dependents: [],
    };
  });
  let links = 0;
  for (const [index, plugin] of loadOrder.entries()) {
    const node = nodes[index];
    if (node === undefined) {
      continue;
    }
    for (const master of plugin.masters) {
      const at = byName.get(master.toLowerCase());
      const other = at === undefined ? undefined : nodes[at];
      if (at === undefined || other === undefined) {
        node.missing.push(master);
      } else if (at !== index && !node.masters.includes(at)) {
        node.masters.push(at);
        other.dependents.push(index);
        links += 1;
      }
    }
  }
  const bands: Band[] = [];
  for (const node of nodes) {
    const last = bands.at(-1);
    if (last !== undefined && last.origin === node.origin) {
      last.to = node.index;
    } else {
      bands.push({ origin: node.origin, from: node.index, to: node.index });
    }
  }
  return { nodes, byName, links, bands };
}

/** The places of the plugins a mod brings. */
export function pluginsOfMod(graph: DependencyGraph, modId: string): number[] {
  return graph.nodes.filter((node) => node.modId === modId).map((node) => node.index);
}

/** Plugins that belong together in a list: those of one mod, or one plugin of the game. */
export interface Group {
  key: string;
  /** The mod, if the plugins come from one with a page. */
  modId: string | null;
  /** What to call the group: the mod's name, or the plugin's name without extension. */
  label: string;
  /** The plugins, by place. */
  plugins: number[];
  /** Whether the group is one plugin of no mod, named by the plugin alone. */
  solo: boolean;
}

/** What a set of plugins needs, and what needs them. */
export interface Neighbours {
  /** The plugins looked at, by place. */
  focus: number[];
  /** The loaded plugins they need, outside the set, by mod. */
  needs: Group[];
  /** The plugins outside the set that need one of them, by mod. */
  neededBy: Group[];
  /** Plugins they need that are not loaded: which plugin needs which. */
  missing: { plugin: string; master: string }[];
  /** How many plugins outside the set need one of them. */
  neededByPlugins: number;
  /** How many mods those plugins come from; a plugin of no known mod counts alone. */
  neededByMods: number;
}

/** A plugin's name without its extension, as people call it. */
export function stem(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(0, dot) : name;
}

function groupsOf(graph: DependencyGraph, places: number[]): Group[] {
  const groups = new Map<string, Group>();
  for (const place of [...places].sort((a, b) => a - b)) {
    const node = graph.nodes[place];
    if (node === undefined) {
      continue;
    }
    const key = node.modId === null ? `plugin:${node.name.toLowerCase()}` : `mod:${node.modId}`;
    let group = groups.get(key);
    if (group === undefined) {
      group = {
        key,
        modId: node.hasPage ? node.modId : null,
        label: node.modName ?? stem(node.name),
        plugins: [],
        solo: node.modId === null,
      };
      groups.set(key, group);
    }
    group.plugins.push(place);
  }
  return [...groups.values()];
}

/** What the plugins at `focus` need, and what needs them. */
export function neighbours(graph: DependencyGraph, focus: number[]): Neighbours {
  const inFocus = new Set(focus);
  const needs = new Set<number>();
  const neededBy = new Set<number>();
  const missing: { plugin: string; master: string }[] = [];
  for (const place of focus) {
    const node = graph.nodes[place];
    if (node === undefined) {
      continue;
    }
    for (const master of node.masters) {
      if (!inFocus.has(master)) {
        needs.add(master);
      }
    }
    for (const dependent of node.dependents) {
      if (!inFocus.has(dependent)) {
        neededBy.add(dependent);
      }
    }
    for (const master of node.missing) {
      missing.push({ plugin: node.name, master });
    }
  }
  const neededByGroups = groupsOf(graph, [...neededBy]);
  return {
    focus,
    needs: groupsOf(graph, [...needs]),
    neededBy: neededByGroups,
    missing,
    neededByPlugins: neededBy.size,
    neededByMods: neededByGroups.length,
  };
}

/** The plugins that need others most, by how many need them, the most first. */
export function mostNeeded(graph: DependencyGraph, count: number): PluginNode[] {
  return [...graph.nodes]
    .filter((node) => node.origin === "mod" && node.dependents.length > 0)
    .sort((a, b) => b.dependents.length - a.dependents.length || a.index - b.index)
    .slice(0, count);
}

/** The plugins whose name or mod contains `needle`, in load order. */
export function search(graph: DependencyGraph, needle: string): PluginNode[] {
  const wanted = needle.trim().toLowerCase();
  if (wanted === "") {
    return [];
  }
  return graph.nodes.filter(
    (node) =>
      node.name.toLowerCase().includes(wanted) ||
      (node.modName ?? "").toLowerCase().includes(wanted),
  );
}

/** Where the Mods page is to open: a mod's page, by its identity, or a plugin in the diagram, by file name. */
export interface DependencyTarget {
  mod?: string;
  plugin?: string;
}

/**
 * The plugins that would lose a master if those at `gone` were no longer
 * loaded: those that need one of them, those that need one of those, and
 * so on. In load order, without `gone` itself.
 */
export function strandedBy(graph: DependencyGraph, gone: number[]): number[] {
  const lost = new Set(gone);
  const pending = [...gone];
  const stranded: number[] = [];
  for (let next = pending.shift(); next !== undefined; next = pending.shift()) {
    for (const dependent of graph.nodes[next]?.dependents ?? []) {
      if (!lost.has(dependent)) {
        lost.add(dependent);
        stranded.push(dependent);
        pending.push(dependent);
      }
    }
  }
  return stranded.sort((a, b) => a - b);
}

/**
 * How a plugin that lost its master is best taken out, the way the engine
 * recommends it for a missing master: its mod's installer leaves it out
 * when run again; its mod is only patches for what goes, so the mod goes;
 * or only the plugin is switched off.
 */
export type WayOut = "reinstall" | "patch-mod" | "plugin";

/** What would be left behind with one mod, and the way out for it. */
export interface ChainEntry {
  /** The mod the plugins come from, by identity, if it has a page. */
  modId: string | null;
  /** What to call the mod, or the plugin where it comes from none. */
  label: string;
  /** The plugins that would lose a master, by place. */
  plugins: number[];
  /** The way out recommended for them. */
  way: WayOut;
  /** The installer options that put them in, where the way is a reinstall. */
  options: string[];
}

/**
 * What switching off the plugins at `gone` would leave behind, by mod,
 * each with its way out: the chain to preview before a mod goes.
 */
export function chainOf(graph: DependencyGraph, gone: number[]): ChainEntry[] {
  const stranded = strandedBy(graph, gone);
  const lost = new Set([...gone, ...stranded]);
  const order: Record<WayOut, number> = { reinstall: 0, "patch-mod": 1, plugin: 2 };
  return groupsOf(graph, stranded)
    .map((group): ChainEntry => {
      const nodes = group.plugins.flatMap((place) => graph.nodes[place] ?? []);
      const options = nodes.flatMap((node) => (node.option === null ? [] : [node.option]));
      const own =
        group.solo || group.key.startsWith("plugin:")
          ? group.plugins
          : graph.nodes
              .filter((node) => `mod:${node.modId}` === group.key)
              .map((node) => node.index);
      const way: WayOut =
        options.length === nodes.length && !group.solo
          ? "reinstall"
          : !group.solo && own.every((place) => lost.has(place))
            ? "patch-mod"
            : "plugin";
      return {
        modId: group.modId,
        label: group.label,
        plugins: group.plugins,
        way,
        options: [...new Set(options)],
      };
    })
    .sort((a, b) => order[a.way] - order[b.way]);
}

/** One level of a focused view: plugins by mod, each with what they lead to. */
export interface FocusLevel {
  /** The plugins of this level, by mod. */
  groups: Group[];
  /** The next level from each group, by the group's key. */
  next: Map<string, Group[]>;
}

/**
 * What the plugins at `focus` need and are needed by, two levels deep: the
 * plugins they name as masters and the masters of those, and the plugins
 * that name them and those that name these. Plugins in `focus` are left
 * out; a plugin is listed once, at the nearer level. The second level
 * lists mods' plugins only: the game's own are needed by nearly all.
 */
export function focusOf(
  graph: DependencyGraph,
  focus: number[],
): { needs: FocusLevel; neededBy: FocusLevel } {
  const level = (step: (node: PluginNode) => number[]): FocusLevel => {
    const seen = new Set(focus);
    const first = new Set<number>();
    for (const place of focus) {
      for (const other of step(graph.nodes[place] ?? emptyNode)) {
        if (!seen.has(other)) {
          first.add(other);
        }
      }
    }
    for (const place of first) {
      seen.add(place);
    }
    const groups = groupsOf(graph, [...first]);
    const next = new Map<string, Group[]>();
    for (const group of groups) {
      const further = new Set<number>();
      for (const place of group.plugins) {
        for (const other of step(graph.nodes[place] ?? emptyNode)) {
          if (!seen.has(other) && graph.nodes[other]?.origin === "mod") {
            further.add(other);
          }
        }
      }
      if (further.size > 0) {
        next.set(group.key, groupsOf(graph, [...further]));
      }
    }
    return { groups, next };
  };
  return {
    needs: level((node) => node.masters),
    neededBy: level((node) => node.dependents),
  };
}

const emptyNode: PluginNode = {
  index: -1,
  name: "",
  origin: "mod",
  modId: null,
  modName: null,
  hasPage: false,
  option: null,
  masters: [],
  missing: [],
  dependents: [],
};

/** The mods whose plugins are in the load order, by name, each with its plugins. */
export function modsInGraph(graph: DependencyGraph): Group[] {
  return groupsOf(
    graph,
    graph.nodes.filter((node) => node.origin === "mod").map((node) => node.index),
  ).sort((a, b) => a.label.localeCompare(b.label));
}

/**
 * The plugins at `places` as one level, by mod, each with the plugins
 * that need it as the next: what a plugin that is not loaded leaves
 * behind, from the plugins that name it.
 */
export function dependentsLevel(graph: DependencyGraph, places: number[]): FocusLevel {
  const seen = new Set(places);
  const groups = groupsOf(graph, places);
  const next = new Map<string, Group[]>();
  for (const group of groups) {
    const further = new Set<number>();
    for (const place of group.plugins) {
      for (const other of graph.nodes[place]?.dependents ?? []) {
        if (!seen.has(other)) {
          further.add(other);
        }
      }
    }
    if (further.size > 0) {
      next.set(group.key, groupsOf(graph, [...further]));
    }
  }
  return { groups, next };
}
