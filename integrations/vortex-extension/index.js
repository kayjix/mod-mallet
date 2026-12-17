// Mod Mallet link: lets Mod Mallet ask Vortex to do things.
//
// Mod Mallet never changes a setup behind the mod manager's back
// (ADR 0005). When a finding can be fixed by Vortex, Mod Mallet writes a
// request into a folder, and this extension, running inside Vortex, carries
// it out with the same calls Vortex's own menus make.
//
// The folder is %LOCALAPPDATA%\mod-mallet\vortex-bridge:
//
//   status.json            written here every few seconds: "I am running"
//   state\<game>.json      written here when it changes: the installed mods
//   requests\<id>.json     written by Mod Mallet
//   ..\patches\*.zip       written by Mod Mallet: patches to install
//   results\<id>.json      written here: what happened to a request
//
// The format of these files is described in docs/src/reference/vortex-link.md.
// It is versioned by PROTOCOL; a request of another version is refused.
//
// The file is plain CommonJS and needs nothing but Node's own modules, so
// that it can be copied into Vortex's plugin folder as it is. Everything
// that decides something is a pure function (see `plan`) and is tested in
// test/link.test.js without Vortex.

const fs = require("node:fs");
const path = require("node:path");

const PROTOCOL = 1;
const VERSION = "0.13.1";

/** How often status.json is refreshed. */
const HEARTBEAT_MS = 5000;
/** How often the request folder is looked at. */
const POLL_MS = 1000;
/** A request older than this was given up on by Mod Mallet long ago. */
const MAX_REQUEST_AGE_MS = 60000;
/** Request files are named by Mod Mallet; anything else is left alone. */
const REQUEST_FILE = /^[0-9a-f-]{1,64}\.json$/;
/** A game's identifier becomes a file name only if it looks like this. */
const GAME_ID = /^[A-Za-z0-9_-]{1,64}$/;

/** The folder shared with Mod Mallet, or undefined if it cannot be known. */
function bridgeDir(env) {
  const base = env.LOCALAPPDATA;
  return base ? path.join(base, "mod-mallet", "vortex-bridge") : undefined;
}

/** The folder in which Mod Mallet puts the patches it writes. */
function patchesDir(env) {
  const base = env.LOCALAPPDATA;
  return base ? path.join(base, "mod-mallet", "patches") : undefined;
}

/** The name of an archive Mod Mallet may ask to install. */
const PATCH_FILE = /^[^\\/:*?"<>|]{1,120}\.zip$/i;

/** The actions this version of the extension carries out. */
const ACTIONS = [
  "reinstall-mod",
  "install-archive",
  "load-after",
  "set-mod-enabled",
  "file-overrides",
  "add-to-tools",
  "remove-from-tools",
  "set-plugins-enabled",
  "deploy",
  "load-last",
  "stop-load-last",
  "remove-load-after",
  "sort-plugins",
];

/**
 * How many files one request for file overrides may name. A decided duel
 * can leave out every file a loose mod has over another mod's archive
 * (ADR 0115); Mod Mallet sends more in several requests.
 */
const MAX_OVERRIDE_FILES = 2000;

/** A plugin's file name, as a rule in the plugin list may name it. */
const PLUGIN_FILE = /^[^\\/:*?"<>|]{1,200}\.(esp|esm|esl)$/i;

/** How many plugins one request to switch plugins on or off may name. */
const MAX_PLUGINS = 50;

/**
 * A plugin Mod Mallet wrote: a patch's plugin of moves or of paths
 * (`is_own_plugin` in `crates/mallet-core/src/patch.rs`). Only such
 * plugins are switched on after an install, kept last, or freed again:
 * no request may move anybody else's plugin to the end (ADR 0116).
 */
const OWN_PLUGIN = /^[^\\/:*?"<>|]{1,200} - Mod Mallet (Moves|Paths)\.esp$/i;

/** How many plugins one request may name as staying after Mod Mallet's own. */
const MAX_EXCEPT = 200;

/** How many rules one request to keep plugins last may add. */
const MAX_LAST_RULES = 2000;

/** The profile Vortex is currently using. */
function activeProfile(state) {
  const profileId = state?.settings?.profiles?.activeProfileId;
  return state?.persistent?.profiles?.[profileId];
}

/** The game Vortex is currently managing. */
function activeGame(state) {
  return activeProfile(state)?.gameId;
}

/**
 * Finds Vortex's id of a mod, given that id or the mod's folder in the
 * staging directory. Mod Mallet knows mods by their folder, because that is
 * what Vortex's deployment manifest names.
 */
function findModId(state, game, modId) {
  const mods = state?.persistent?.mods?.[game] ?? {};
  if (Object.hasOwn(mods, modId)) {
    return modId;
  }
  return Object.keys(mods).find((id) => mods[id]?.installationPath === modId);
}

/**
 * Decides what to do with a request, without doing it.
 *
 * Returns `{ code, detail }`, `deploy: true` if Vortex is to deploy
 * afterwards, and, if something is to be installed,
 * `modName` and either `install: { archiveId, options, modId, game,
 * wasEnabled }` to reinstall a mod or `archive` to install a file.
 */
function plan(state, request, now, env = process.env) {
  if (request?.protocol !== PROTOCOL || !ACTIONS.includes(request?.action)) {
    return { code: "unsupported", detail: `protocol ${PROTOCOL}, actions ${ACTIONS.join(", ")}` };
  }
  if (typeof request.createdAt !== "number" || now - request.createdAt > MAX_REQUEST_AGE_MS) {
    return { code: "expired" };
  }
  const game = activeGame(state);
  if (game !== request.game) {
    return { code: "wrong-game", detail: game ?? "no game" };
  }
  if (request.action === "add-to-tools" || request.action === "remove-from-tools") {
    return planMalletTool(state, request, env);
  }
  if (request.action === "install-archive") {
    return planInstall(request, env);
  }
  if (request.action === "load-last") {
    return planLoadLast(state, request);
  }
  if (request.action === "stop-load-last") {
    return planStopLoadLast(state, request);
  }
  if (request.action === "remove-load-after") {
    return planRemoveLoadAfter(state, request);
  }
  if (request.action === "sort-plugins") {
    // What Vortex's own "Sort now" in the plugin list does: LOOT sorts.
    return { code: "applied", sort: true };
  }
  if (request.action === "load-after") {
    return planLoadAfter(state, request);
  }
  if (request.action === "file-overrides") {
    return planFileOverrides(state, request, game);
  }
  if (request.action === "set-plugins-enabled") {
    return planPluginsEnabled(request);
  }
  if (request.action === "deploy") {
    // What Vortex's own "Deploy" button does (ADR 0115).
    return { code: "deploying", deploy: true };
  }
  const modId = findModId(state, game, request.modId);
  if (modId === undefined) {
    return { code: "unknown-mod" };
  }
  if (request.action === "set-mod-enabled") {
    const profileId = state?.settings?.profiles?.activeProfileId;
    if (typeof request.enabled !== "boolean" || profileId === undefined) {
      return { code: "failed", detail: "no profile, or enabled is not true or false" };
    }
    return {
      code: "applied",
      enable: { profileId, modId, game, enabled: request.enabled },
    };
  }
  const mod = state.persistent.mods[game][modId];
  const archiveId = mod.archiveId;
  if (!archiveId || state?.persistent?.downloads?.files?.[archiveId] === undefined) {
    return { code: "archive-missing" };
  }

  // Exactly what Vortex's own "Reinstall" does: install the mod's archive
  // again, with the choices made last time as the starting point of the
  // installer dialog, and without changing whether the mod is enabled.
  // The options Mod Mallet names are added to those choices, and those it
  // names to leave out (a patch for a mod that is gone) are taken out of
  // them. Vortex starts
  // the dialog of a reinstall from the choices saved with the mod, so they
  // are saved there just before (see `handle`).
  const previous = mod.attributes?.installerChoices;
  const choices = withTicked(previous, request.tick, request.untick);
  const preset = choices === previous ? undefined : choices;
  const options =
    choices === undefined ? { allowAutoEnable: false } : { choices, allowAutoEnable: false };
  const attributes = mod.attributes ?? {};
  const modName =
    attributes.customFileName || attributes.logicalFileName || attributes.name || request.modId;
  const wasEnabled = activeProfile(state)?.modState?.[modId]?.enabled === true;
  return {
    code: "started",
    install: { archiveId, options, modId, game, wasEnabled, preset, previous },
    modName,
  };
}

/** A field of an option to tick, as Mod Mallet sends it. */
function isTitle(value) {
  return typeof value === "string" && value.length > 0 && value.length <= 500;
}

/** The well-formed options of a list Mod Mallet sent. */
function optionsIn(list) {
  return (Array.isArray(list) ? list : []).filter(
    (item) =>
      isTitle(item?.step) &&
      isTitle(item?.group) &&
      isTitle(item?.option) &&
      Number.isInteger(item?.index) &&
      item.index >= 0 &&
      item.index < 10000,
  );
}

/**
 * The choices a FOMOD installer saved last time, with the options in
 * `tick` added, each with its title and its position in its group, and
 * those in `untick` taken out. Without saved FOMOD choices nothing is
 * changed: the installer then starts from its own defaults, which a list
 * of a few options must not replace. Returns `choices` itself if nothing
 * was changed.
 */
function withTicked(choices, tick, untick) {
  const wanted = optionsIn(tick);
  const unwanted = optionsIn(untick);
  if (
    (wanted.length === 0 && unwanted.length === 0) ||
    choices?.type !== "fomod" ||
    !Array.isArray(choices.options)
  ) {
    return choices;
  }
  const options = structuredClone(choices.options);
  let added = 0;
  for (const { step, group, option } of unwanted) {
    const stepChoice = options.find((entry) => entry?.name === step);
    const groupChoice = Array.isArray(stepChoice?.groups)
      ? stepChoice.groups.find((entry) => entry?.name === group)
      : undefined;
    if (!Array.isArray(groupChoice?.choices)) {
      continue;
    }
    const kept = groupChoice.choices.filter((entry) => entry?.name !== option);
    if (kept.length !== groupChoice.choices.length) {
      groupChoice.choices = kept;
      added += 1;
    }
  }
  for (const { step, group, option, index } of wanted) {
    let stepChoice = options.find((entry) => entry?.name === step);
    if (stepChoice === undefined) {
      stepChoice = { name: step, groups: [] };
      options.push(stepChoice);
    }
    if (!Array.isArray(stepChoice.groups)) {
      stepChoice.groups = [];
    }
    let groupChoice = stepChoice.groups.find((entry) => entry?.name === group);
    if (groupChoice === undefined) {
      groupChoice = { name: group, choices: [] };
      stepChoice.groups.push(groupChoice);
    }
    if (!Array.isArray(groupChoice.choices)) {
      groupChoice.choices = [];
    }
    if (!groupChoice.choices.some((entry) => entry?.name === option)) {
      groupChoice.choices.push({ name: option, idx: index });
      added += 1;
    }
  }
  return added === 0 ? choices : { ...choices, options };
}

/**
 * A rule for the plugin list: `plugin` loads after `after`. Only plugin
 * file names are accepted; a rule that exists already is not added again.
 */
function planLoadAfter(state, request) {
  const { plugin, after } = request;
  if (typeof plugin !== "string" || typeof after !== "string") {
    return { code: "failed", detail: "plugin or after missing" };
  }
  if (!PLUGIN_FILE.test(plugin) || !PLUGIN_FILE.test(after)) {
    return { code: "failed", detail: `not plugin names: ${plugin}, ${after}` };
  }
  const pluginId = plugin.toLowerCase();
  const reference = after.toLowerCase();
  const existing = (state?.userlist?.plugins ?? []).find((entry) => entry?.name === pluginId);
  const known = (existing?.after ?? []).some(
    (entry) => (typeof entry === "string" ? entry : entry?.name)?.toLowerCase() === reference,
  );
  return { code: "applied", rule: known ? undefined : { pluginId, reference }, sort: true };
}

/** The names of the `after` rules of a plugin in the plugin list, lower case. */
function rulesAfter(state, pluginId) {
  const entry = (state?.userlist?.plugins ?? []).find((each) => each?.name === pluginId);
  return (Array.isArray(entry?.after) ? entry.after : [])
    .map((each) => (typeof each === "string" ? each : each?.name))
    .filter((each) => typeof each === "string")
    .map((each) => each.toLowerCase());
}

/** Whether a list names Mod Mallet's own plugins only, at least one and not too many. */
function ownPlugins(plugins) {
  return (
    Array.isArray(plugins) &&
    plugins.length > 0 &&
    plugins.length <= MAX_PLUGINS &&
    plugins.every((plugin) => typeof plugin === "string" && OWN_PLUGIN.test(plugin))
  );
}

/**
 * Keeps Mod Mallet's own plugins after every other plugin that is switched
 * on (ADR 0116): for each, a rule "load after" every plugin that the
 * plugin list loads after it now, but for those in `except` (plugins a
 * tool such as DynDOLOD made from the whole load order, which stay later)
 * and Mod Mallet's other plugins. LOOT then sorts. Vortex keeps the load
 * order in `loadOrder`, by plugin in lower case, with a number each.
 */
function planLoadLast(state, request) {
  const { plugins } = request;
  const except = request.except ?? [];
  if (
    !ownPlugins(plugins) ||
    !Array.isArray(except) ||
    except.length > MAX_EXCEPT ||
    !except.every((plugin) => typeof plugin === "string" && PLUGIN_FILE.test(plugin))
  ) {
    return {
      code: "failed",
      detail: "plugins are not Mod Mallet's own, or except is not a list of plugin names",
    };
  }
  const named = new Set(plugins.map((plugin) => plugin.toLowerCase()));
  const staying = new Set(except.map((plugin) => plugin.toLowerCase()));
  const order = Object.entries(state?.loadOrder ?? {})
    .filter(([, entry]) => entry?.enabled === true && typeof entry?.loadOrder === "number")
    .map(([id, entry]) => ({ id: id.toLowerCase(), at: entry.loadOrder }));
  const rules = [];
  let found = 0;
  for (const pluginId of named) {
    const own = order.find((entry) => entry.id === pluginId);
    if (own === undefined) {
      continue;
    }
    found += 1;
    const known = new Set(rulesAfter(state, pluginId));
    for (const other of order) {
      if (
        other.at > own.at &&
        !named.has(other.id) &&
        !staying.has(other.id) &&
        !OWN_PLUGIN.test(other.id) &&
        !known.has(other.id)
      ) {
        rules.push({ pluginId, reference: other.id });
      }
    }
  }
  if (found === 0) {
    return { code: "failed", detail: "none of the plugins is switched on in the plugin list" };
  }
  if (rules.length > MAX_LAST_RULES) {
    return { code: "failed", detail: `${rules.length} rules would be needed` };
  }
  return { code: "applied", rules, sort: true, detail: `${rules.length} rules` };
}

/**
 * Takes back what keeping Mod Mallet's own plugins last added: every
 * "load after" rule of those plugins in the plugin list. LOOT then sorts.
 */
function planStopLoadLast(state, request) {
  if (!ownPlugins(request.plugins)) {
    return { code: "failed", detail: "plugins are not Mod Mallet's own" };
  }
  const removeRules = request.plugins.flatMap((plugin) => {
    const pluginId = plugin.toLowerCase();
    return rulesAfter(state, pluginId).map((reference) => ({ pluginId, reference }));
  });
  return { code: "applied", removeRules, sort: true, detail: `${removeRules.length} rules` };
}

/** Takes back one rule of `load-after`, and LOOT sorts again. */
function planRemoveLoadAfter(state, request) {
  const { plugin, after } = request;
  if (
    typeof plugin !== "string" ||
    typeof after !== "string" ||
    !PLUGIN_FILE.test(plugin) ||
    !PLUGIN_FILE.test(after)
  ) {
    return { code: "failed", detail: "plugin or after missing, or not plugin names" };
  }
  const pluginId = plugin.toLowerCase();
  const reference = after.toLowerCase();
  const known = rulesAfter(state, pluginId).includes(reference);
  return { code: "applied", removeRules: known ? [{ pluginId, reference }] : [], sort: true };
}

/**
 * Installs a patch (see `planArchive`) and, if the request says `enable`,
 * switches it on once Vortex installed it: the mod in the profile in use,
 * a deployment, then its `plugins` in the plugin list (ADR 0116). Only
 * Mod Mallet's own plugins may be named.
 */
function planInstall(request, env) {
  const planned = planArchive(request.path, env);
  if (planned.code !== "installing" || request.enable === undefined) {
    return planned;
  }
  const plugins = request.plugins ?? [];
  if (
    request.enable !== true ||
    !Array.isArray(plugins) ||
    (plugins.length > 0 && !ownPlugins(plugins))
  ) {
    return { code: "failed", detail: "enable is not true, or plugins are not Mod Mallet's own" };
  }
  return { ...planned, switchOn: { plugins } };
}

/**
 * Plugins to switch on or off in the plugin list (ADR 0073). Vortex's list
 * holds every plugin in the game's Data folder, also those it did not
 * install, and writes the game's `plugins.txt` from it: a plugin switched
 * off there is no longer loaded, nor the archives of its name. Only plugin
 * file names are accepted.
 */
function planPluginsEnabled(request) {
  const { plugins, enabled } = request;
  if (
    !Array.isArray(plugins) ||
    plugins.length === 0 ||
    plugins.length > MAX_PLUGINS ||
    !plugins.every((plugin) => typeof plugin === "string" && PLUGIN_FILE.test(plugin)) ||
    typeof enabled !== "boolean"
  ) {
    return {
      code: "failed",
      detail: "plugins are not plugin names, or enabled is not true or false",
    };
  }
  return { code: "applied", plugins: { names: plugins, enabled } };
}

/** A file below the data directory, as Mod Mallet names it: relative, without `..`. */
function isDataFile(value) {
  return (
    typeof value === "string" &&
    value.length > 0 &&
    value.length <= 260 &&
    !path.win32.isAbsolute(value) &&
    !/[:*?"<>|]/.test(value) &&
    !value.split(/[\\/]/).includes("..")
  );
}

/**
 * Which files the mods are to leave out (ADR 0054): `files` (below the data
 * directory) are added to the file overrides of the mods in `leaveOut`, so
 * that Vortex does not deploy their copies, and taken out of those of the
 * mods in `provide`, so that it deploys theirs again. Vortex keeps the
 * overrides as full paths into the folder it deploys to, as its own editor
 * of file conflicts does. Vortex deploys afterwards unless the request says
 * `deploy: false`, which Mod Mallet sends for all but the last of several
 * requests in a row (ADR 0115).
 */
function planFileOverrides(state, request, game) {
  const { files } = request;
  const leaveOut = request.leaveOut ?? [];
  const provide = request.provide ?? [];
  if (
    !Array.isArray(files) ||
    files.length === 0 ||
    files.length > MAX_OVERRIDE_FILES ||
    !files.every(isDataFile) ||
    !Array.isArray(leaveOut) ||
    !Array.isArray(provide) ||
    (request.deploy !== undefined && typeof request.deploy !== "boolean")
  ) {
    return {
      code: "failed",
      detail: "files, leaveOut or provide are not lists of names, or deploy is not true or false",
    };
  }
  const discovered = state?.settings?.gameMode?.discovered?.[game]?.path;
  if (typeof discovered !== "string" || discovered.length === 0) {
    return { code: "failed", detail: "Vortex does not know where the game is" };
  }
  const full = files.map((file) => path.win32.join(discovered, "Data", file));
  const named = (entry) =>
    typeof entry === "string" && full.some((file) => file.toLowerCase() === entry.toLowerCase());
  const overrides = [];
  for (const [ids, leave] of [
    [leaveOut, true],
    [provide, false],
  ]) {
    for (const id of ids) {
      const modId = typeof id === "string" ? findModId(state, game, id) : undefined;
      if (modId === undefined) {
        return { code: "unknown-mod", detail: String(id) };
      }
      const existing = state.persistent.mods[game][modId].fileOverrides ?? [];
      const kept = (Array.isArray(existing) ? existing : []).filter(
        (entry) => typeof entry === "string" && !named(entry),
      );
      overrides.push({ modId, files: leave ? [...kept, ...full] : kept });
    }
  }
  return { code: "applied", overrides, deploy: request.deploy !== false };
}

/**
 * Whether an archive may be installed: only a zip file that Mod Mallet put
 * into its own patches folder, so that a request cannot make Vortex
 * install anything else.
 */
function planArchive(file, env) {
  const allowed = patchesDir(env);
  if (allowed === undefined || typeof file !== "string") {
    return { code: "not-allowed", detail: "no patches folder, or no file named" };
  }
  // Only the file name counts. The folder is always Mod Mallet's own, so
  // no request can point anywhere else, however its path is spelled.
  const name = file.split(/[\\/]/).pop() ?? "";
  if (!PATCH_FILE.test(name)) {
    return { code: "not-allowed", detail: `not a patch archive: ${name}` };
  }
  const archive = path.join(allowed, name);
  let isFile = false;
  try {
    isFile = fs.statSync(archive).isFile();
  } catch {
    // Missing; said below.
  }
  if (!isFile) {
    return { code: "not-allowed", detail: `missing: ${archive}` };
  }
  return { code: "installing", archive, modName: name.slice(0, -".zip".length) };
}

/** The name of the extension's own log file in the shared folder. */
const LOG_FILE = "extension.log";

/** From this size on, the log file is set aside before writing more. */
const LOG_MAX_BYTES = 1024 * 1024;

/**
 * Appends one line to the extension's log in the shared folder, where Mod
 * Mallet, its user or a supporter can read it. Vortex's own log is not
 * enough: it is rotated on every start and not every build writes an
 * extension's messages into it. Never throws.
 */
function appendLog(dir, level, message, detail, now = Date.now()) {
  try {
    const file = path.join(dir, LOG_FILE);
    let size = 0;
    try {
      size = fs.statSync(file).size;
    } catch {
      // No log yet.
    }
    if (size > LOG_MAX_BYTES) {
      fs.renameSync(file, path.join(dir, "extension.previous.log"));
    }
    const rest = detail === undefined ? "" : ` ${JSON.stringify(detail)}`;
    fs.appendFileSync(file, `${new Date(now).toISOString()} ${level} ${message}${rest}\n`);
  } catch {
    // A log that cannot be written must not stop the link.
  }
}

/**
 * Switches a patch on that Vortex has just installed as `modId` (ADR
 * 0116): the mod in the profile in use, as the switch in the mod list
 * does, then a deployment, after which its plugins are in the game's
 * folder and are switched on in the plugin list. Vortex keeps that list
 * by plugin name in lower case. Never throws.
 */
function switchOnInstalled(api, game, modId, plugins, log) {
  try {
    const profileId = api.getState()?.settings?.profiles?.activeProfileId;
    if (typeof modId !== "string" || profileId === undefined) {
      log("warn", "installed patch not switched on", { modId, profile: profileId });
      return;
    }
    api.store?.dispatch({
      type: "SET_MOD_ENABLED",
      payload: { profileId, modId, enable: true },
    });
    api.events.emit("mods-enabled", [modId], true, game);
    api.events.emit("deploy-mods", (error) => {
      if (error) {
        endDeployment(api);
        log("warn", "deployment after the install failed", {
          modId,
          error: String(error?.message ?? error),
        });
        return;
      }
      for (const plugin of plugins) {
        api.store?.dispatch({
          type: "SET_PLUGIN_ENABLED",
          payload: { pluginName: plugin.toLowerCase(), enabled: true },
        });
      }
      log("info", "patch switched on", { modId, plugins: plugins.length });
    });
  } catch (error) {
    log("warn", "switching the patch on failed", { error: String(error?.message ?? error) });
  }
}

/** Carries out a request and returns the result to write. */
function handle(
  api,
  request,
  now,
  log = (level, message, detail) => api.log?.(level, `Mod Mallet link: ${message}`, detail),
) {
  const planned = plan(api.getState(), request, now);
  log("info", "request", {
    id: request?.id,
    action: request?.action,
    code: planned.code,
    detail: planned.detail,
  });
  if (planned.archive !== undefined) {
    // What Vortex does when a file is dropped on it: install it as a mod.
    api.events.emit("start-install", planned.archive, (error, modId) => {
      if (error && error.name !== "UserCanceled") {
        log("warn", "install failed", {
          archive: planned.archive,
          error: String(error?.message ?? error),
        });
        api.showErrorNotification?.("Mod Mallet: the patch could not be installed", error, {
          allowReport: false,
        });
      } else {
        log("info", error ? "install cancelled" : "installed", { archive: planned.archive });
        if (!error && planned.switchOn !== undefined) {
          switchOnInstalled(api, request?.game, modId, planned.switchOn.plugins, log);
        }
      }
    });
    api.sendNotification?.({
      type: "info",
      message: `Mod Mallet asked to install "${planned.modName}".`,
      displayMS: 5000,
    });
  }
  if (planned.rule !== undefined) {
    // What Vortex's plugin list does when the user adds a rule there.
    api.store?.dispatch({
      type: "ADD_USERLIST_RULE",
      payload: {
        pluginId: planned.rule.pluginId,
        reference: planned.rule.reference,
        type: "after",
      },
    });
  }
  for (const { pluginId, reference } of planned.rules ?? []) {
    api.store?.dispatch({
      type: "ADD_USERLIST_RULE",
      payload: { pluginId, reference, type: "after" },
    });
  }
  for (const { pluginId, reference } of planned.removeRules ?? []) {
    // What Vortex's plugin list does when the user removes a rule there.
    api.store?.dispatch({
      type: "REMOVE_USERLIST_RULE",
      payload: { pluginId, reference, type: "after" },
    });
  }
  if (planned.sort === true && planned.code === "applied") {
    // What "Sort now" in Vortex's plugin list does: LOOT sorts, keeping the rules.
    api.events.emit("autosort-plugins", true);
    if (request?.action !== "load-after") {
      api.sendNotification?.({
        type: "info",
        message:
          request?.action === "load-last"
            ? "Mod Mallet asked to load its patch's plugins last."
            : request?.action === "sort-plugins"
              ? "Mod Mallet asked to sort the plugins."
              : "Mod Mallet asked to take back plugin rules it had added.",
        displayMS: 5000,
      });
    }
  }
  if (planned.plugins !== undefined) {
    const { names, enabled } = planned.plugins;
    // What the switch beside a plugin in Vortex's plugin list does.
    for (const pluginName of names) {
      api.store?.dispatch({ type: "SET_PLUGIN_ENABLED", payload: { pluginName, enabled } });
    }
    // What Vortex does to show a plugin: its plugin list, narrowed to it.
    api.events.emit("show-main-page", "gamebryo-plugins");
    api.store?.dispatch({
      type: "SET_ATTRIBUTE_FILTER",
      payload: { tableId: "gamebryo-plugins", attributeId: "name", filter: names[0] },
    });
    api.sendNotification?.({
      type: "info",
      message: `Mod Mallet asked to switch ${enabled ? "on" : "off"}: ${names.join(", ")}.`,
      displayMS: 8000,
    });
  }
  if (planned.overrides !== undefined) {
    // What Vortex's editor of file conflicts does when it saves.
    for (const { modId, files } of planned.overrides) {
      api.store?.dispatch({
        type: "SET_FILE_OVERRIDE",
        payload: { gameId: request.game, modId, files },
      });
    }
  }
  if (planned.deploy === true) {
    // What Vortex's own "Deploy" button does. Vortex runs one deployment
    // at a time and queues the next.
    api.events.emit("deploy-mods", (error) => {
      if (error) {
        endDeployment(api);
        log("warn", "deployment failed", {
          action: request?.action,
          error: String(error?.message ?? error),
        });
      } else {
        log("info", "deployed", { action: request?.action });
      }
    });
    if (request?.action === "deploy") {
      api.sendNotification?.({
        type: "info",
        message: "Mod Mallet asked Vortex to deploy.",
        displayMS: 5000,
      });
    }
  }
  if (planned.tool !== undefined) {
    // Only on the user's request: Mod Mallet's place among Vortex's tools.
    try {
      applyMalletTool(api, bridgeDir(process.env), planned.tool);
    } catch (error) {
      log("warn", "changing Mod Mallet's place among the tools failed", {
        error: String(error?.message ?? error),
      });
      return {
        id: request?.id,
        ok: false,
        code: "failed",
        detail: String(error?.message ?? error),
      };
    }
  }
  if (planned.enable !== undefined) {
    const { profileId, modId, game, enabled } = planned.enable;
    // What Vortex's own switch in the mod list does.
    api.store?.dispatch({
      type: "SET_MOD_ENABLED",
      payload: { profileId, modId, enable: enabled },
    });
    api.events.emit("mods-enabled", [modId], enabled, game);
  }
  if (planned.install !== undefined) {
    const { game, modId, preset, previous } = planned.install;
    // What Vortex does when it saves a mod's installer choices.
    const saveChoices = (value) =>
      api.store?.dispatch({
        type: "SET_MOD_ATTRIBUTE",
        payload: { gameId: game, modId, attribute: "installerChoices", value },
      });
    if (preset !== undefined) {
      saveChoices(preset);
      log("info", "options ticked in advance", {
        modId,
        ticked: request.tick?.length,
        leftOut: request.untick?.length,
      });
    }
    api.events.emit(
      "start-install-download",
      planned.install.archiveId,
      planned.install.options,
      (error) => {
        if (error) {
          log("info", "reinstall ended", {
            modId: planned.install.modId,
            error: String(error?.message ?? error),
          });
          // The installer did not run to its end, so the choices saved
          // with the mod are put back, if the mod is still there.
          if (preset !== undefined && api.getState()?.persistent?.mods?.[game]?.[modId]) {
            saveChoices(previous);
          }
          // The user closing the installer is not an error.
          if (error.name !== "UserCanceled") {
            api.showErrorNotification?.("Mod Mallet: the mod could not be reinstalled", error, {
              allowReport: false,
            });
          }
          return;
        }
        // Vortex's own "Reinstall" ends with this as well. Without it the
        // mod's new files stay out of the game: Vortex took the old ones
        // out before installing, and only this event makes it put the new
        // ones in (or tell the user that a deployment is due).
        if (planned.install.wasEnabled) {
          api.events.emit("mods-enabled", [planned.install.modId], true, planned.install.game);
        }
      },
    );
    api.sendNotification?.({
      type: "info",
      message: `Mod Mallet asked to reinstall "${planned.modName}".`,
      displayMS: 5000,
    });
  }
  return {
    id: request?.id,
    ok:
      planned.code === "started" ||
      planned.code === "installing" ||
      planned.code === "applied" ||
      planned.code === "deploying",
    code: planned.code,
    detail: planned.detail,
  };
}

/**
 * The parts of Vortex's state that Mod Mallet reads, for the game in use:
 * the installed mods, which of them are enabled, the archives they came
 * from and what was chosen in their installers.
 *
 * The result has the shape of Vortex's own state, so that Mod Mallet reads
 * it the same way as the backup Vortex writes once an hour. Returns
 * undefined while Vortex manages no game.
 */
function snapshot(state) {
  const profileId = state?.settings?.profiles?.activeProfileId;
  const profile = activeProfile(state);
  const game = profile?.gameId;
  if (typeof game !== "string" || !GAME_ID.test(game)) {
    return undefined;
  }

  const mods = {};
  const downloads = {};
  for (const [id, mod] of Object.entries(state?.persistent?.mods?.[game] ?? {})) {
    const attributes = mod?.attributes ?? {};
    mods[id] = {
      archiveId: mod?.archiveId,
      installationPath: mod?.installationPath,
      attributes: {
        customFileName: attributes.customFileName,
        logicalFileName: attributes.logicalFileName,
        modName: attributes.modName,
        name: attributes.name,
        installerChoices: attributes.installerChoices,
        version: attributes.version,
        newestVersion: attributes.newestVersion,
        author: attributes.author,
        homepage: attributes.homepage,
        source: attributes.source,
        downloadGame: attributes.downloadGame,
        modId: attributes.modId,
      },
    };
    const localPath = state?.persistent?.downloads?.files?.[mod?.archiveId]?.localPath;
    if (localPath !== undefined) {
      downloads[mod.archiveId] = { localPath };
    }
  }

  const modState = {};
  for (const [id, entry] of Object.entries(profile.modState ?? {})) {
    modState[id] = { enabled: entry?.enabled === true };
  }

  return {
    protocol: PROTOCOL,
    game,
    settings: {
      downloads: { path: state?.settings?.downloads?.path },
      profiles: { activeProfileId: profileId, lastActiveProfile: { [game]: profileId } },
      gameMode: { discovered: { [game]: { tools: snapshotTools(state, game) } } },
    },
    persistent: {
      profiles: { [profileId]: { gameId: game, modState } },
      mods: { [game]: mods },
      downloads: { files: downloads },
    },
  };
}

/**
 * The tools Vortex lists for a game on its dashboard, reduced to what Mod
 * Mallet shows: the name, the program and whether Vortex hides the tool.
 * Their start parameters and environment stay behind.
 */
function snapshotTools(state, game) {
  const tools = {};
  for (const [id, tool] of Object.entries(
    state?.settings?.gameMode?.discovered?.[game]?.tools ?? {},
  )) {
    if (typeof tool?.path === "string" && typeof tool?.name === "string") {
      tools[id] = {
        id,
        name: tool.name,
        path: tool.path,
        custom: tool.custom === true,
        hidden: tool.hidden === true,
      };
    }
  }
  return tools;
}

/**
 * What a snapshot is made from. Vortex replaces these objects when
 * something in them changes and keeps them otherwise, so comparing them is
 * a cheap way to see that there is something new to write.
 */
function snapshotSources(state) {
  const profile = activeProfile(state);
  return [
    state?.settings?.profiles?.activeProfileId,
    profile?.gameId,
    profile?.modState,
    state?.persistent?.mods?.[profile?.gameId],
    state?.settings?.downloads?.path,
    state?.settings?.gameMode?.discovered?.[profile?.gameId]?.tools,
  ];
}

/**
 * Writes the snapshot if its sources differ from `previous`, the sources
 * of the last one written. Returns the sources to compare with next time.
 */
function writeStateIfChanged(dir, state, previous, now) {
  const sources = snapshotSources(state);
  if (previous !== undefined && sources.every((source, index) => source === previous[index])) {
    return previous;
  }
  const value = snapshot(state);
  if (value !== undefined) {
    const folder = path.join(dir, "state");
    fs.mkdirSync(folder, { recursive: true });
    writeJson(path.join(folder, `${value.game}.json`), { ...value, writtenAt: now });
  }
  return sources;
}

/**
 * Mod Mallet among Vortex's tools (ADR 0063).
 *
 * Vortex has no call for an extension to register a tool. Its own "add
 * tool" dialog and the tools a collection brings store a tool in the
 * state, under settings.gameMode.discovered.<game>.tools, with the action
 * ADD_DISCOVERED_TOOL; so does this. It happens only when the user asks
 * for it in Mod Mallet (the requests add-to-tools and remove-from-tools).
 * Mod Mallet leaves a note (app.json) and its icon (app-icon.png) in the
 * shared folder when it starts; the request reads them from there.
 */
const DASHBOARD_TOOL_ID = "mod-mallet";
/** The games Mod Mallet understands, by Vortex's identifier. */
const MALLET_GAMES = new Set([
  "skyrim",
  "skyrimse",
  "skyrimvr",
  "fallout3",
  "falloutnv",
  "fallout4",
  "fallout4vr",
  "oblivion",
  "oblivionremastered",
  "enderalspecialedition",
]);
/** The games the user added the tool to, with the program it was given. */
const DASHBOARD_MARKER = "dashboard-tool.json";

/**
 * Where Mod Mallet runs from, as it noted it: `{ exe, version }`, or
 * undefined when there is no note, it is unreadable, or the program it
 * names is gone.
 */
function readAppNote(dir, exists = fs.existsSync) {
  try {
    const note = JSON.parse(fs.readFileSync(path.join(dir, "app.json"), "utf8"));
    const exe = note?.exe;
    if (typeof exe !== "string" || !path.win32.isAbsolute(exe) || !/\.exe$/i.test(exe)) {
      return undefined;
    }
    if (!exists(exe)) {
      return undefined;
    }
    return { exe, version: typeof note.version === "string" ? note.version : "" };
  } catch {
    return undefined;
  }
}

/** The tool as Vortex stores it. */
function toolEntry(note) {
  return {
    id: DASHBOARD_TOOL_ID,
    name: "Mod Mallet",
    shortName: "Mod Mallet",
    path: note.exe,
    requiredFiles: [],
    executable: null,
    parameters: [],
    environment: {},
    workingDirectory: path.win32.dirname(note.exe),
    shell: false,
    detach: true,
    onStart: "ignore",
    custom: true,
    hidden: false,
  };
}

/** The tool Vortex has for the game, if any. */
function presentTool(state, game) {
  return state?.settings?.gameMode?.discovered?.[game]?.tools?.[DASHBOARD_TOOL_ID];
}

/**
 * Decides what a request to add or remove the tool comes to, without doing
 * it. Returns `{ code, detail }` and, for `applied`, `tool: { op, game,
 * result }`.
 */
function planMalletTool(state, request, env = process.env, exists = fs.existsSync) {
  const game = activeGame(state);
  if (typeof game !== "string" || !MALLET_GAMES.has(game)) {
    return { code: "failed", detail: "Mod Mallet does not know this game" };
  }
  // Vortex ignores a tool for a game it has not found.
  if (state?.settings?.gameMode?.discovered?.[game] === undefined) {
    return { code: "failed", detail: "Vortex has not found the game" };
  }
  if (request.action === "remove-from-tools") {
    if (presentTool(state, game) === undefined) {
      return { code: "applied", tool: { op: "forget", game } };
    }
    return { code: "applied", tool: { op: "remove", game } };
  }
  const dir = bridgeDir(env);
  const note = dir === undefined ? undefined : readAppNote(dir, exists);
  if (note === undefined) {
    return { code: "failed", detail: "Mod Mallet has not said where it runs from" };
  }
  return { code: "applied", tool: { op: "add", game, result: toolEntry(note), exe: note.exe } };
}

/**
 * Where Vortex looks for the picture of a tool of a game, given the
 * folder Vortex keeps its data in.
 */
function toolIconPath(userData, game) {
  return path.join(userData, game, "icons", `${DASHBOARD_TOOL_ID}.png`);
}

/** Copies Mod Mallet's icon to where Vortex looks for it, if it differs. */
function placeIcon(dir, userData, game) {
  const source = path.join(dir, "app-icon.png");
  const target = toolIconPath(userData, game);
  const wanted = fs.readFileSync(source);
  try {
    if (fs.readFileSync(target).equals(wanted)) {
      return;
    }
  } catch {
    // Not there yet.
  }
  fs.mkdirSync(path.dirname(target), { recursive: true });
  fs.writeFileSync(target, wanted);
}

/** Vortex's data folder, as Vortex itself names it. */
function vortexUserData(env) {
  try {
    // Provided by Vortex to its extensions; not a file of ours.
    return require("vortex-api").util.getVortexPath("userData");
  } catch {
    return env.APPDATA === undefined ? undefined : path.join(env.APPDATA, "Vortex");
  }
}

/** What was added before, by game; empty if nothing is remembered. */
function readMarker(dir) {
  try {
    const marker = JSON.parse(fs.readFileSync(path.join(dir, DASHBOARD_MARKER), "utf8"));
    return marker !== null && typeof marker === "object" ? marker : {};
  } catch {
    return {};
  }
}

/**
 * Carries out a planned add or remove: the state, the icon and the note of
 * what was added. Only called for a request of the user.
 */
function applyMalletTool(api, dir, tool, userData = vortexUserData(process.env)) {
  const marker = readMarker(dir);
  if (tool.op === "add") {
    if (userData !== undefined) {
      // Before the tool, so that the dashboard finds the picture at once.
      placeIcon(dir, userData, tool.game);
    }
    api.store.dispatch({
      type: "ADD_DISCOVERED_TOOL",
      payload: { gameId: tool.game, toolId: DASHBOARD_TOOL_ID, result: tool.result, manual: true },
    });
    marker[tool.game] = tool.exe;
  } else {
    if (tool.op === "remove") {
      // Removes a tool the user added entirely, as Vortex's own dialog does.
      api.store.dispatch({
        type: "SET_TOOL_VISIBLE",
        payload: { gameId: tool.game, toolId: DASHBOARD_TOOL_ID, visible: false },
      });
    }
    delete marker[tool.game];
  }
  writeJson(path.join(dir, DASHBOARD_MARKER), marker);
}

/**
 * Keeps the program of the tool current when Mod Mallet moved, but only
 * for a tool the user added before (the marker names the game). Never adds
 * a tool, never touches one the user did not add.
 */
function keepToolCurrent(api, dir, userData = vortexUserData(process.env)) {
  const state = api.getState();
  const game = activeGame(state);
  if (typeof game !== "string" || !Object.hasOwn(readMarker(dir), game)) {
    return false;
  }
  const existing = presentTool(state, game);
  const note = readAppNote(dir);
  if (existing === undefined || note === undefined || existing.path === note.exe) {
    return false;
  }
  applyMalletTool(api, dir, { op: "add", game, result: toolEntry(note), exe: note.exe }, userData);
  return true;
}

/** Writes JSON so that a reader never sees half a file. */
function writeJson(file, value) {
  const temporary = `${file}.tmp`;
  fs.writeFileSync(temporary, JSON.stringify(value));
  fs.renameSync(temporary, file);
}

/** Looks at the request folder once and answers what is there. */
function processRequests(api, dir, now, log) {
  const requests = path.join(dir, "requests");
  const results = path.join(dir, "results");
  for (const name of fs.readdirSync(requests)) {
    if (!REQUEST_FILE.test(name)) {
      continue;
    }
    const file = path.join(requests, name);
    const id = name.slice(0, -".json".length);
    let result;
    try {
      const request = JSON.parse(fs.readFileSync(file, "utf8"));
      result =
        request?.id === id
          ? handle(api, request, now, log)
          : { id, ok: false, code: "unsupported", detail: "id does not match file name" };
    } catch (error) {
      result = { id, ok: false, code: "failed", detail: String(error?.message ?? error) };
    }
    // The request is removed first: whatever happens next, it is not run
    // a second time.
    fs.rmSync(file, { force: true });
    writeJson(path.join(results, name), result);
  }
}

/**
 * Says "I am running" for Mod Mallet to read. `deploying` is true while
 * Vortex deploys (since 0.13.0): Mod Mallet does not read the setup again
 * until it is over.
 */
function writeStatus(dir, startedAt, now, deploying = false) {
  writeJson(path.join(dir, "status.json"), {
    protocol: PROTOCOL,
    extensionVersion: VERSION,
    startedAt,
    heartbeatAt: now,
    deploying: deploying === true,
  });
}

/** A deployment that was never reported as over is not believed after this. */
const DEPLOY_STALE_MS = 15 * 60 * 1000;

const deploymentEnds = new WeakMap();

/**
 * Says that the deployment `api` asked for failed: Vortex may not report
 * the end of one that failed, and the status must not claim it still runs.
 */
function endDeployment(api) {
  deploymentEnds.get(api)?.();
}

/**
 * Follows Vortex's deployments through its `will-deploy` and `did-deploy`
 * events. `onChange` is called when one starts or ends.
 */
function trackDeployments(api, onChange) {
  let since;
  const set = (value) => {
    const was = since !== undefined;
    since = value ? Date.now() : undefined;
    if (was !== value) {
      onChange();
    }
  };
  if (api !== null && typeof api === "object") {
    deploymentEnds.set(api, () => set(false));
  }
  if (typeof api.onAsync === "function") {
    api.onAsync("will-deploy", async () => set(true));
    api.onAsync("did-deploy", async () => set(false));
  }
  return {
    active: (now = Date.now()) => since !== undefined && now - since < DEPLOY_STALE_MS,
    set,
  };
}

/**
 * Starts answering requests. Returns a function that stops it.
 *
 * Nothing here may throw into Vortex: a problem with the shared folder is
 * logged and tried again on the next tick.
 */
function start(api, dir, log) {
  const startedAt = Date.now();
  let written;
  const guarded = (what, work) => {
    try {
      work();
    } catch (error) {
      log("warn", `Mod Mallet link: ${what} failed`, String(error?.message ?? error));
    }
  };

  guarded("creating the shared folder", () => {
    fs.mkdirSync(path.join(dir, "requests"), { recursive: true });
    fs.mkdirSync(path.join(dir, "results"), { recursive: true });
    // Created from here, by Vortex, so that it is certainly the folder
    // Vortex looks into. A folder created by Mod Mallet can end up
    // somewhere else when Mod Mallet runs inside a packaged app, which
    // Windows gives a private copy of AppData.
    const patches = patchesDir(process.env);
    if (patches !== undefined) {
      fs.mkdirSync(patches, { recursive: true });
    }
    writeStatus(dir, startedAt, startedAt, false);
  });
  const deployments = trackDeployments(api, () =>
    guarded("writing the status", () =>
      writeStatus(dir, startedAt, Date.now(), deployments.active()),
    ),
  );
  log("info", "started", { version: VERSION });
  const writeState = () =>
    guarded("writing the state", () => {
      written = writeStateIfChanged(dir, api.getState(), written, Date.now());
    });
  writeState();
  // Only for a tool the user added before: its program follows Mod Mallet.
  const listTool = () =>
    guarded("keeping Mod Mallet's tool current", () => {
      if (keepToolCurrent(api, dir)) {
        log("info", "updated the program of Mod Mallet's tool");
      }
    });
  listTool();

  const heartbeat = setInterval(() => {
    guarded("writing the status", () =>
      writeStatus(dir, startedAt, Date.now(), deployments.active()),
    );
    // Mod Mallet may have started, or moved, since.
    listTool();
  }, HEARTBEAT_MS);
  const poll = setInterval(() => {
    guarded("reading requests", () => processRequests(api, dir, Date.now(), log));
    writeState();
  }, POLL_MS);
  return () => {
    clearInterval(heartbeat);
    clearInterval(poll);
    // Whatever changed in the last second is still written.
    writeState();
    guarded("removing the status", () => fs.rmSync(path.join(dir, "status.json"), { force: true }));
  };
}

/** Entry point called by Vortex. */
function main(context) {
  context.once(() => {
    const dir = bridgeDir(process.env);
    if (dir === undefined) {
      return;
    }
    const log = (level, message, detail) => {
      context.api.log?.(level, `Mod Mallet link: ${message}`, detail);
      appendLog(dir, level, message, detail);
    };
    const stop = start(context.api, dir, log);
    // Without this, status.json would claim for a few seconds that Vortex
    // is still running after it was closed.
    globalThis.addEventListener?.("beforeunload", stop);
  });
  return true;
}

module.exports = {
  default: main,
  // For the tests.
  PROTOCOL,
  VERSION,
  MALLET_GAMES,
  appendLog,
  bridgeDir,
  plan,
  withTicked,
  patchesDir,
  snapshot,
  readAppNote,
  planMalletTool,
  applyMalletTool,
  keepToolCurrent,
  toolIconPath,
  writeStateIfChanged,
  handle,
  processRequests,
  writeStatus,
  trackDeployments,
  endDeployment,
  start,
};
