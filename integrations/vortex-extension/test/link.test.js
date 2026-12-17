// Tests of the extension without Vortex: the state is a made-up object in
// the shape of Vortex's, and the API records what it was asked to do.

const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { test } = require("node:test");

const link = require("../index.js");

const NOW = 1_800_000_000_000;

function state() {
  return {
    settings: { profiles: { activeProfileId: "p1" }, downloads: { path: "D:\\Downloads" } },
    persistent: {
      profiles: { p1: { gameId: "skyrimse", modState: { "patch-hub": { enabled: true } } } },
      mods: {
        skyrimse: {
          "patch-hub": {
            archiveId: "a1",
            installationPath: "Patch Hub 1.0",
            attributes: {
              logicalFileName: "Patch Hub",
              version: "1.0",
              author: "Someone",
              modId: 1234,
              installerChoices: { type: "fomod", options: [{ name: "Patches", groups: [] }] },
            },
          },
          "No Archive": { installationPath: "No Archive", attributes: {} },
          "Archive Gone": { archiveId: "deleted", installationPath: "Archive Gone" },
          Plain: { archiveId: "a2", installationPath: "Plain", attributes: { name: "Plain" } },
        },
      },
      downloads: { files: { a1: { localPath: "hub.7z" }, a2: { localPath: "plain.zip" } } },
    },
  };
}

function request(overrides = {}) {
  return {
    protocol: 1,
    id: "abc-123",
    action: "reinstall-mod",
    game: "skyrimse",
    modId: "Patch Hub 1.0",
    createdAt: NOW - 1000,
    ...overrides,
  };
}

/** An API that records the events and notifications it receives. */
function fakeApi(current = state()) {
  const api = {
    emitted: [],
    notifications: [],
    getState: () => current,
    events: { emit: (...args) => api.emitted.push(args) },
    sendNotification: (notification) => api.notifications.push(notification),
  };
  return api;
}

test("a mod is found by its staging folder and reinstalled with its previous choices", () => {
  const planned = link.plan(state(), request(), NOW);
  assert.equal(planned.code, "started");
  assert.equal(planned.modName, "Patch Hub");
  assert.equal(planned.install.archiveId, "a1");
  assert.equal(planned.install.options.allowAutoEnable, false);
  assert.deepEqual(planned.install.options.choices.options[0].name, "Patches");
});

test("a mod is also found by Vortex's own id", () => {
  const planned = link.plan(state(), request({ modId: "patch-hub" }), NOW);
  assert.equal(planned.code, "started");
});

test("a mod without saved choices is reinstalled without any", () => {
  const planned = link.plan(state(), request({ modId: "Plain" }), NOW);
  assert.deepEqual(planned.install.options, { allowAutoEnable: false });
});

test("requests that cannot be carried out say why", () => {
  const cases = [
    [request({ protocol: 2 }), "unsupported"],
    [request({ action: "delete-everything" }), "unsupported"],
    [request({ createdAt: NOW - 120_000 }), "expired"],
    [request({ createdAt: undefined }), "expired"],
    [request({ game: "fallout4" }), "wrong-game"],
    [request({ modId: "Not Installed" }), "unknown-mod"],
    [request({ modId: "__proto__" }), "unknown-mod"],
    [request({ modId: "No Archive" }), "archive-missing"],
    [request({ modId: "Archive Gone" }), "archive-missing"],
    [undefined, "unsupported"],
  ];
  for (const [input, code] of cases) {
    const planned = link.plan(state(), input, NOW);
    assert.equal(planned.code, code, JSON.stringify(input));
    assert.equal(planned.install, undefined);
  }
});

test("handling a request emits Vortex's install event and tells the user", () => {
  const api = fakeApi();
  const result = link.handle(api, request(), NOW);

  assert.deepEqual(result, { id: "abc-123", ok: true, code: "started", detail: undefined });
  assert.equal(api.emitted.length, 1);
  const [event, archiveId, options, callback] = api.emitted[0];
  assert.equal(event, "start-install-download");
  assert.equal(archiveId, "a1");
  assert.equal(options.allowAutoEnable, false);
  assert.equal(typeof callback, "function");
  assert.match(api.notifications[0].message, /Patch Hub/);
});

test("after the installer finishes, Vortex is told to put an enabled mod back into the game", () => {
  const api = fakeApi();
  link.handle(api, request(), NOW);
  const finished = api.emitted[0][3];

  finished(null, "patch-hub");

  assert.equal(api.emitted.length, 2);
  assert.deepEqual(api.emitted[1], ["mods-enabled", ["patch-hub"], true, "skyrimse"]);
});

test("a mod that was disabled stays out of the game after its reinstall", () => {
  const api = fakeApi();
  link.handle(api, request({ modId: "Plain" }), NOW);
  const finished = api.emitted[0][3];

  finished(null, "Plain");

  assert.equal(api.emitted.length, 1);
});

test("a cancelled or failed installer changes nothing further", () => {
  const api = fakeApi();
  const errors = [];
  api.showErrorNotification = (title, error) => errors.push([title, error.message]);
  link.handle(api, request(), NOW);
  const finished = api.emitted[0][3];

  const cancelled = new Error("cancelled by the user");
  cancelled.name = "UserCanceled";
  finished(cancelled);
  assert.equal(api.emitted.length, 1);
  assert.deepEqual(errors, []);

  finished(new Error("archive is damaged"));
  assert.equal(api.emitted.length, 1);
  assert.equal(errors.length, 1);
  assert.match(errors[0][1], /damaged/);
});

test("an archive is installed only from Mod Mallet's patches folder", (t) => {
  const local = fs.mkdtempSync(path.join(os.tmpdir(), "mallet-local-"));
  t.after(() => fs.rmSync(local, { recursive: true, force: true }));
  const env = { LOCALAPPDATA: local };
  const patches = link.patchesDir(env);
  fs.mkdirSync(patches, { recursive: true });
  const patch = path.join(patches, "Mod Mallet Patch.zip");
  fs.writeFileSync(patch, "zip");
  const elsewhere = path.join(local, "Other.zip");
  fs.writeFileSync(elsewhere, "zip");
  const ask = (file) =>
    link.plan(state(), request({ action: "install-archive", path: file }), NOW, env);

  const planned = ask(patch);
  assert.equal(planned.code, "installing");
  assert.equal(planned.archive, path.resolve(patch));
  assert.equal(planned.modName, "Mod Mallet Patch");

  assert.equal(ask(elsewhere).code, "not-allowed");
  assert.equal(ask(path.join(patches, "..", "Other.zip")).code, "not-allowed");
  assert.equal(ask(path.join(patches, "Missing.zip")).code, "not-allowed");
  assert.equal(ask(42).code, "not-allowed");
  // However the folder is spelled, only the file name decides.
  assert.equal(ask(patch.split(path.sep).join("/")).code, "installing");
  assert.equal(ask(path.join("X:", "elsewhere", "Mod Mallet Patch.zip")).code, "installing");
  assert.equal(ask(path.join(patches, "notes.txt")).code, "not-allowed");
  assert.match(ask(path.join(patches, "Missing.zip")).detail, /missing/);
});

test("what became of a request is written to Vortex's log", () => {
  const api = fakeApi();
  const lines = [];
  api.log = (level, message, detail) => lines.push([level, message, detail]);
  link.handle(api, request({ modId: "Not Installed" }), NOW);
  assert.deepEqual(lines, [
    [
      "info",
      "Mod Mallet link: request",
      { id: "abc-123", action: "reinstall-mod", code: "unknown-mod", detail: undefined },
    ],
  ]);
});

test("the extension keeps its own log in the shared folder", (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "mallet-log-"));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  link.appendLog(dir, "info", "request", { code: "installing" }, NOW);
  link.appendLog(dir, "warn", "install failed", undefined, NOW);
  const lines = fs.readFileSync(path.join(dir, "extension.log"), "utf8").split("\n");
  assert.equal(lines[0], `${new Date(NOW).toISOString()} info request {"code":"installing"}`);
  assert.equal(lines[1], `${new Date(NOW).toISOString()} warn install failed`);
});

test("a log that cannot be written does not throw", () => {
  assert.doesNotThrow(() =>
    link.appendLog(path.join(os.tmpdir(), "mallet-no-such-folder", "deeper"), "info", "x"),
  );
});

test("starting creates the patches folder from inside Vortex", (t) => {
  const local = fs.mkdtempSync(path.join(os.tmpdir(), "mallet-local-"));
  const before = process.env.LOCALAPPDATA;
  process.env.LOCALAPPDATA = local;
  t.after(() => {
    process.env.LOCALAPPDATA = before;
    fs.rmSync(local, { recursive: true, force: true });
  });
  const dir = link.bridgeDir(process.env);
  const stop = link.start(fakeApi(), dir, () => {});
  stop();
  assert.ok(fs.statSync(link.patchesDir(process.env)).isDirectory());
});

test("installing an archive is handed to Vortex as a dropped file", (t) => {
  const local = fs.mkdtempSync(path.join(os.tmpdir(), "mallet-local-"));
  const before = process.env.LOCALAPPDATA;
  process.env.LOCALAPPDATA = local;
  t.after(() => {
    process.env.LOCALAPPDATA = before;
    fs.rmSync(local, { recursive: true, force: true });
  });
  const patches = link.patchesDir(process.env);
  fs.mkdirSync(patches, { recursive: true });
  const patch = path.join(patches, "Mod Mallet Patch.zip");
  fs.writeFileSync(patch, "zip");

  const api = fakeApi();
  const result = link.handle(api, request({ action: "install-archive", path: patch }), NOW);

  assert.equal(result.ok, true);
  assert.equal(result.code, "installing");
  assert.equal(api.emitted[0][0], "start-install");
  assert.equal(api.emitted[0][1], path.resolve(patch));
});

test("a refused request changes nothing in Vortex", () => {
  const api = fakeApi();
  const result = link.handle(api, request({ modId: "Not Installed" }), NOW);
  assert.equal(result.ok, false);
  assert.equal(result.code, "unknown-mod");
  assert.deepEqual(api.emitted, []);
  assert.deepEqual(api.notifications, []);
});

test("request files are answered once and removed", (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "mod-mallet-link-"));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  fs.mkdirSync(path.join(dir, "requests"));
  fs.mkdirSync(path.join(dir, "results"));
  const write = (name, content) => fs.writeFileSync(path.join(dir, "requests", name), content);

  write("abc-123.json", JSON.stringify(request()));
  write("0f.json", JSON.stringify(request({ id: "something-else" })));
  write("dead-beef.json", "{ not json");
  write("notes.txt", "not a request");

  const api = fakeApi();
  link.processRequests(api, dir, NOW);

  const result = (name) => JSON.parse(fs.readFileSync(path.join(dir, "results", name), "utf8"));
  assert.equal(result("abc-123.json").code, "started");
  assert.equal(result("0f.json").code, "unsupported");
  assert.equal(result("dead-beef.json").code, "failed");
  assert.equal(api.emitted.length, 1);

  // Only the file that is not a request is left, and nothing runs twice.
  assert.deepEqual(fs.readdirSync(path.join(dir, "requests")), ["notes.txt"]);
  link.processRequests(api, dir, NOW);
  assert.equal(api.emitted.length, 1);
});

test("the status file says which protocol is spoken and when", (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "mod-mallet-link-"));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));

  link.writeStatus(dir, NOW - 5000, NOW);
  const status = JSON.parse(fs.readFileSync(path.join(dir, "status.json"), "utf8"));
  assert.deepEqual(status, {
    protocol: link.PROTOCOL,
    extensionVersion: link.VERSION,
    startedAt: NOW - 5000,
    heartbeatAt: NOW,
    deploying: false,
  });
  link.writeStatus(dir, NOW - 5000, NOW, true);
  assert.equal(JSON.parse(fs.readFileSync(path.join(dir, "status.json"), "utf8")).deploying, true);
});

test("a deployment is followed from Vortex's events and not believed forever", () => {
  const handlers = {};
  const api = { onAsync: (name, handler) => (handlers[name] = handler) };
  let changes = 0;
  const deployments = link.trackDeployments(api, () => changes++);
  assert.equal(deployments.active(), false);
  handlers["will-deploy"]();
  handlers["will-deploy"]();
  assert.equal(deployments.active(), true);
  assert.equal(changes, 1);
  // A deployment that never reported its end is given up on.
  assert.equal(deployments.active(Date.now() + 16 * 60 * 1000), false);
  handlers["did-deploy"]();
  assert.equal(deployments.active(), false);
  assert.equal(changes, 2);
  // An API without the events is not a problem.
  assert.equal(link.trackDeployments({}, () => {}).active(), false);
});

test("starting creates the folders and stopping removes the status", (t) => {
  const dir = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "mod-mallet-link-")), "bridge");
  t.after(() => fs.rmSync(path.dirname(dir), { recursive: true, force: true }));

  const stop = link.start(fakeApi(), dir, () => {});
  assert.ok(fs.existsSync(path.join(dir, "requests")));
  assert.ok(fs.existsSync(path.join(dir, "results")));
  assert.ok(fs.existsSync(path.join(dir, "status.json")));
  stop();
  assert.ok(!fs.existsSync(path.join(dir, "status.json")));
});

test("a snapshot holds what Mod Mallet reads, in the shape of Vortex's state", () => {
  const value = link.snapshot(state());

  assert.equal(value.protocol, 1);
  assert.equal(value.game, "skyrimse");
  assert.equal(value.settings.downloads.path, "D:\\Downloads");
  assert.deepEqual(value.settings.profiles.lastActiveProfile, { skyrimse: "p1" });
  assert.deepEqual(value.persistent.profiles.p1.modState, { "patch-hub": { enabled: true } });
  const hub = value.persistent.mods.skyrimse["patch-hub"];
  assert.equal(hub.installationPath, "Patch Hub 1.0");
  assert.equal(hub.attributes.logicalFileName, "Patch Hub");
  assert.equal(hub.attributes.installerChoices.options[0].name, "Patches");
  assert.equal(hub.attributes.version, "1.0");
  assert.equal(hub.attributes.author, "Someone");
  assert.equal(hub.attributes.modId, 1234);
  // Only archives a mod came from are named, and only by their file.
  assert.deepEqual(value.persistent.downloads.files, {
    a1: { localPath: "hub.7z" },
    a2: { localPath: "plain.zip" },
  });
});

test("a snapshot leaves out everything else Vortex knows", () => {
  const current = state();
  current.confidential = { account: "someone" };
  current.persistent.mods.othergame = { Elsewhere: {} };
  current.persistent.mods.skyrimse["patch-hub"].attributes.notes = "private";
  current.persistent.profiles.p2 = { gameId: "othergame" };

  const text = JSON.stringify(link.snapshot(current));

  for (const absent of ["someone", "othergame", "Elsewhere", "private", "p2"]) {
    assert.equal(text.includes(absent), false, absent);
  }
});

test("without a game in use there is no snapshot", () => {
  assert.equal(link.snapshot({}), undefined);
  assert.equal(link.snapshot(undefined), undefined);
  const odd = state();
  odd.persistent.profiles.p1.gameId = "..\\elsewhere";
  assert.equal(link.snapshot(odd), undefined);
});

test("the state is written once and again only after it changed", (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "mallet-link-"));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const file = path.join(dir, "state", "skyrimse.json");
  const current = state();

  const first = link.writeStateIfChanged(dir, current, undefined, NOW);
  assert.equal(JSON.parse(fs.readFileSync(file, "utf8")).writtenAt, NOW);

  // Nothing changed: the file is left alone.
  const second = link.writeStateIfChanged(dir, current, first, NOW + 1000);
  assert.equal(second, first);
  assert.equal(JSON.parse(fs.readFileSync(file, "utf8")).writtenAt, NOW);

  // Vortex replaces the object that holds the mods when one changes.
  const changed = { ...current, persistent: { ...current.persistent } };
  changed.persistent.mods = { skyrimse: { ...current.persistent.mods.skyrimse, New: {} } };
  const third = link.writeStateIfChanged(dir, changed, second, NOW + 2000);
  assert.notEqual(third, second);
  const written = JSON.parse(fs.readFileSync(file, "utf8"));
  assert.equal(written.writtenAt, NOW + 2000);
  assert.ok(written.persistent.mods.skyrimse.New);
});

test("the shared folder lies below the local application data", () => {
  assert.equal(
    link.bridgeDir({ LOCALAPPDATA: path.join("C:", "Users", "x", "AppData", "Local") }),
    path.join("C:", "Users", "x", "AppData", "Local", "mod-mallet", "vortex-bridge"),
  );
  assert.equal(link.bridgeDir({}), undefined);
});

test("the version matches info.json and package.json", () => {
  const read = (name) => JSON.parse(fs.readFileSync(path.join(__dirname, "..", name), "utf8"));
  assert.equal(read("info.json").version, link.VERSION);
  assert.equal(read("package.json").version, link.VERSION);
});

test("a plugin rule is planned for plugin names only, and not twice", () => {
  const ask = (current, plugin, after) =>
    link.plan(current, { ...request(), action: "load-after", plugin, after }, NOW);
  const planned = ask(state(), "Faces.esp", "College.esp");
  assert.equal(planned.code, "applied");
  assert.deepEqual(planned.rule, { pluginId: "faces.esp", reference: "college.esp" });

  assert.equal(ask(state(), "Faces.esp", "..evil.dll").code, "failed");
  assert.equal(ask(state(), "Faces.esp", undefined).code, "failed");

  const withRule = {
    ...state(),
    userlist: { plugins: [{ name: "faces.esp", after: ["College.esp"] }] },
  };
  const again = ask(withRule, "Faces.esp", "College.esp");
  assert.equal(again.code, "applied");
  assert.equal(again.rule, undefined);
});

test("a plugin rule is dispatched as Vortex's own and the plugins are sorted", () => {
  const api = fakeApi();
  const dispatched = [];
  api.store = { dispatch: (action) => dispatched.push(action) };
  const result = link.handle(
    api,
    { ...request(), action: "load-after", plugin: "Faces.esp", after: "College.esp" },
    NOW,
  );
  assert.equal(result.ok, true);
  assert.deepEqual(dispatched, [
    {
      type: "ADD_USERLIST_RULE",
      payload: { pluginId: "faces.esp", reference: "college.esp", type: "after" },
    },
  ]);
  assert.deepEqual(api.emitted, [["autosort-plugins", true]]);
});

test("a mod is switched off in the active profile as Vortex's mod list does it", () => {
  const api = fakeApi();
  const dispatched = [];
  api.store = { dispatch: (action) => dispatched.push(action) };
  const result = link.handle(
    api,
    { ...request(), action: "set-mod-enabled", modId: "Patch Hub 1.0", enabled: false },
    NOW,
  );
  assert.equal(result.code, "applied");
  assert.deepEqual(dispatched, [
    { type: "SET_MOD_ENABLED", payload: { profileId: "p1", modId: "patch-hub", enable: false } },
  ]);
  assert.deepEqual(api.emitted, [["mods-enabled", ["patch-hub"], false, "skyrimse"]]);
  const unclear = link.plan(
    state(),
    { ...request(), action: "set-mod-enabled", modId: "Patch Hub 1.0" },
    NOW,
  );
  assert.equal(unclear.code, "failed");
});

test("plugins are switched off in the plugin list, which is then shown narrowed to them", () => {
  const api = fakeApi();
  const dispatched = [];
  api.store = { dispatch: (action) => dispatched.push(action) };
  const result = link.handle(
    api,
    {
      ...request(),
      action: "set-plugins-enabled",
      plugins: ["Citizens.esp", "Lights - Citizens patch.esp"],
      enabled: false,
    },
    NOW,
  );
  assert.equal(result.code, "applied");
  assert.equal(result.ok, true);
  assert.deepEqual(dispatched, [
    { type: "SET_PLUGIN_ENABLED", payload: { pluginName: "Citizens.esp", enabled: false } },
    {
      type: "SET_PLUGIN_ENABLED",
      payload: { pluginName: "Lights - Citizens patch.esp", enabled: false },
    },
    {
      type: "SET_ATTRIBUTE_FILTER",
      payload: { tableId: "gamebryo-plugins", attributeId: "name", filter: "Citizens.esp" },
    },
  ]);
  assert.deepEqual(api.emitted, [["show-main-page", "gamebryo-plugins"]]);

  const ask = (fields) =>
    link.plan(state(), { ...request(), action: "set-plugins-enabled", ...fields }, NOW).code;
  assert.equal(ask({ plugins: ["Citizens.esp"] }), "failed");
  assert.equal(ask({ plugins: [], enabled: false }), "failed");
  assert.equal(ask({ plugins: ["..\\evil.dll"], enabled: false }), "failed");
  assert.equal(ask({ plugins: "Citizens.esp", enabled: false }), "failed");
});

const VIGIL = { step: "Patches", group: "Guilds", option: "Vigil", index: 3 };

test("options to tick are added to the choices saved last time", () => {
  const saved = {
    type: "fomod",
    options: [
      { name: "Patches", groups: [{ name: "Guilds", choices: [{ name: "Thieves", idx: 1 }] }] },
    ],
  };
  const ticked = link.withTicked(saved, [
    VIGIL,
    { step: "Patches", group: "Towns", option: "Riverwood", index: 0 },
    { step: "Extras", group: "Maps", option: "Paper Map", index: 2 },
  ]);

  assert.deepEqual(ticked.options, [
    {
      name: "Patches",
      groups: [
        {
          name: "Guilds",
          choices: [
            { name: "Thieves", idx: 1 },
            { name: "Vigil", idx: 3 },
          ],
        },
        { name: "Towns", choices: [{ name: "Riverwood", idx: 0 }] },
      ],
    },
    { name: "Extras", groups: [{ name: "Maps", choices: [{ name: "Paper Map", idx: 2 }] }] },
  ]);
  // The saved choices themselves are not changed.
  assert.equal(saved.options[0].groups[0].choices.length, 1);
});

test("nothing is ticked without saved FOMOD choices, twice, or from a malformed list", () => {
  assert.equal(link.withTicked(undefined, [VIGIL]), undefined);
  const other = { type: "something-else", options: [] };
  assert.equal(link.withTicked(other, [VIGIL]), other);

  const saved = {
    type: "fomod",
    options: [
      { name: "Patches", groups: [{ name: "Guilds", choices: [{ name: "Vigil", idx: 3 }] }] },
    ],
  };
  assert.equal(link.withTicked(saved, [VIGIL]), saved);
  for (const tick of [
    undefined,
    "Vigil",
    [{ ...VIGIL, index: -1 }],
    [{ ...VIGIL, option: "" }],
    [null],
  ]) {
    assert.equal(link.withTicked(saved, tick), saved, JSON.stringify(tick));
  }
});

test("options to leave out are taken out of the choices saved last time", () => {
  const saved = {
    type: "fomod",
    options: [
      {
        name: "Patches",
        groups: [
          {
            name: "Guilds",
            choices: [
              { name: "Thieves", idx: 1 },
              { name: "Vigil", idx: 3 },
            ],
          },
        ],
      },
      { name: "Version", groups: [{ name: "Cities", choices: [{ name: "Open", idx: 0 }] }] },
    ],
  };
  const changed = link.withTicked(
    saved,
    [{ step: "Version", group: "Cities", option: "Closed", index: 1 }],
    [VIGIL, { step: "Version", group: "Cities", option: "Open", index: 0 }],
  );

  assert.deepEqual(changed.options, [
    { name: "Patches", groups: [{ name: "Guilds", choices: [{ name: "Thieves", idx: 1 }] }] },
    { name: "Version", groups: [{ name: "Cities", choices: [{ name: "Closed", idx: 1 }] }] },
  ]);
  // The saved choices themselves are not changed.
  assert.equal(saved.options[0].groups[0].choices.length, 2);
  // An option that was not chosen leaves them as they are.
  const unknown = { step: "Patches", group: "Guilds", option: "Mages", index: 0 };
  assert.equal(link.withTicked(saved, undefined, [unknown]), saved);
  assert.equal(link.withTicked(undefined, undefined, [VIGIL]), undefined);
});

test("a reinstall with options to leave out plans the choices without them", () => {
  const saved = {
    type: "fomod",
    options: [
      { name: "Patches", groups: [{ name: "Guilds", choices: [{ name: "Vigil", idx: 3 }] }] },
    ],
  };
  const withChoices = state();
  const [modId] = Object.keys(withChoices.persistent.mods.skyrimse);
  withChoices.persistent.mods.skyrimse[modId].attributes.installerChoices = saved;
  const planned = link.plan(withChoices, request({ untick: [VIGIL] }), NOW);

  assert.equal(planned.code, "started");
  assert.deepEqual(planned.install.preset.options[0].groups[0].choices, []);
  assert.equal(planned.install.previous, saved);
});

test("a reinstall with options to tick plans them as the installer's starting point", () => {
  const planned = link.plan(state(), request({ tick: [VIGIL] }), NOW);

  assert.equal(planned.code, "started");
  const groups = planned.install.preset.options[0].groups;
  assert.deepEqual(groups, [{ name: "Guilds", choices: [{ name: "Vigil", idx: 3 }] }]);
  assert.equal(planned.install.options.choices, planned.install.preset);
  assert.deepEqual(planned.install.previous.options[0].groups, []);
});

/** An API with a store that records what is dispatched to it. */
function apiWithStore(current = state()) {
  const api = fakeApi(current);
  api.dispatched = [];
  api.store = { dispatch: (action) => api.dispatched.push(action) };
  return api;
}

test("the choices are saved with the mod before its installer starts", () => {
  const api = apiWithStore();
  link.handle(api, request({ tick: [VIGIL] }), NOW);

  assert.equal(api.dispatched.length, 1);
  const [saved] = api.dispatched;
  assert.equal(saved.type, "SET_MOD_ATTRIBUTE");
  assert.equal(saved.payload.gameId, "skyrimse");
  assert.equal(saved.payload.modId, "patch-hub");
  assert.equal(saved.payload.attribute, "installerChoices");
  assert.equal(saved.payload.value.options[0].groups[0].choices[0].name, "Vigil");
  assert.equal(api.emitted[0][0], "start-install-download");
});

test("a cancelled installer gets the mod's previous choices back", () => {
  const api = apiWithStore();
  link.handle(api, request({ tick: [VIGIL] }), NOW);
  const finished = api.emitted[0][3];

  const cancelled = new Error("cancelled by the user");
  cancelled.name = "UserCanceled";
  finished(cancelled);

  assert.equal(api.dispatched.length, 2);
  assert.deepEqual(api.dispatched[1].payload.value.options, [{ name: "Patches", groups: [] }]);
});

test("choices are not put back on a mod that is gone, nor after a finished install", () => {
  const current = state();
  const api = apiWithStore(current);
  link.handle(api, request({ tick: [VIGIL] }), NOW);
  delete current.persistent.mods.skyrimse["patch-hub"];
  api.emitted[0][3](new Error("archive is damaged"));
  assert.equal(api.dispatched.length, 1);

  const other = apiWithStore();
  link.handle(other, request({ tick: [VIGIL] }), NOW);
  other.emitted[0][3](null, "patch-hub");
  assert.equal(other.dispatched.length, 1);
});

test("a reinstall without options to tick saves nothing with the mod", () => {
  const api = apiWithStore();
  link.handle(api, request(), NOW);
  assert.deepEqual(api.dispatched, []);
});

/** A file in the game's data folder, as Vortex keeps it in an override. */
const inData = (file) => path.win32.join("C:/Games/Skyrim/Data", file);

/** A state in which Vortex knows the game and two mods bring the same sword. */
function swordState() {
  const current = state();
  current.settings.gameMode = { discovered: { skyrimse: { path: "C:/Games/Skyrim" } } };
  current.persistent.mods.skyrimse.Plain.fileOverrides = [
    inData("meshes/weapons/sword.nif"),
    inData("meshes/other.nif"),
  ];
  return current;
}

function overrides(extra = {}) {
  return {
    ...request(),
    action: "file-overrides",
    files: ["meshes/weapons/sword.nif", "textures/weapons/sword.dds"],
    leaveOut: ["Patch Hub 1.0"],
    provide: ["Plain"],
    ...extra,
  };
}

test("file overrides leave the files out of some mods and give them back to others", () => {
  const planned = link.plan(swordState(), overrides(), NOW);
  assert.equal(planned.code, "applied");
  assert.deepEqual(planned.overrides, [
    {
      modId: "patch-hub",
      files: [inData("meshes/weapons/sword.nif"), inData("textures/weapons/sword.dds")],
    },
    // Only the files asked about are taken out; other overrides stay.
    { modId: "Plain", files: [inData("meshes/other.nif")] },
  ]);
});

test("file overrides are dispatched as Vortex's editor does and the mods deployed", () => {
  const api = fakeApi(swordState());
  const dispatched = [];
  api.store = { dispatch: (action) => dispatched.push(action) };
  const result = link.handle(api, overrides(), NOW);
  assert.equal(result.ok, true);
  assert.deepEqual(
    dispatched.map((action) => [action.type, action.payload.modId]),
    [
      ["SET_FILE_OVERRIDE", "patch-hub"],
      ["SET_FILE_OVERRIDE", "Plain"],
    ],
  );
  assert.equal(api.emitted.length, 1);
  assert.equal(api.emitted[0][0], "deploy-mods");
  assert.equal(typeof api.emitted[0][1], "function");
});

test("file overrides are refused for paths out of the data folder, unknown mods and unknown games", () => {
  for (const files of [[], ["../Skyrim.ini"], ["C:/Windows/x.dll"], "meshes/x.nif"]) {
    assert.equal(link.plan(swordState(), overrides({ files }), NOW).code, "failed");
  }
  assert.equal(
    link.plan(swordState(), overrides({ leaveOut: ["Nobody"] }), NOW).code,
    "unknown-mod",
  );
  assert.equal(link.plan(state(), overrides(), NOW).code, "failed");
});

test("file overrides can leave the deployment to a later request", () => {
  const api = fakeApi(swordState());
  api.store = { dispatch: () => {} };
  assert.equal(link.plan(swordState(), overrides(), NOW).deploy, true);
  const planned = link.plan(swordState(), overrides({ deploy: false }), NOW);
  assert.equal(planned.code, "applied");
  assert.equal(planned.deploy, false);
  link.handle(api, overrides({ deploy: false }), NOW);
  assert.deepEqual(api.emitted, []);
  assert.equal(link.plan(swordState(), overrides({ deploy: "no" }), NOW).code, "failed");
});

test("a request for file overrides names at most 2000 files", () => {
  const many = (count) => Array.from({ length: count }, (_, at) => `textures/x/${at}.dds`);
  assert.equal(link.plan(swordState(), overrides({ files: many(2000) }), NOW).code, "applied");
  assert.equal(link.plan(swordState(), overrides({ files: many(2001) }), NOW).code, "failed");
});

test("a deployment is asked of Vortex as its own Deploy button does", () => {
  const api = fakeApi();
  const result = link.handle(api, request({ action: "deploy", modId: undefined }), NOW);
  assert.deepEqual(result, { id: "abc-123", ok: true, code: "deploying", detail: undefined });
  assert.equal(api.emitted.length, 1);
  assert.equal(api.emitted[0][0], "deploy-mods");
  assert.equal(typeof api.emitted[0][1], "function");
  assert.equal(api.notifications.length, 1);
});

test("a deployment is refused for another game, and when it is too old", () => {
  assert.equal(
    link.plan(state(), request({ action: "deploy", game: "fallout4" }), NOW).code,
    "wrong-game",
  );
  assert.equal(
    link.plan(state(), request({ action: "deploy", createdAt: NOW - 120000 }), NOW).code,
    "expired",
  );
  const api = fakeApi();
  link.handle(api, request({ action: "deploy", createdAt: NOW - 120000 }), NOW);
  assert.deepEqual(api.emitted, []);
});

test("a failed deployment is logged, a finished one too", () => {
  const api = fakeApi();
  const lines = [];
  link.handle(api, request({ action: "deploy" }), NOW, (level, message) =>
    lines.push(`${level} ${message}`),
  );
  const done = api.emitted[0][1];
  done(new Error("locked"));
  done(undefined);
  assert.deepEqual(lines.slice(1), ["warn deployment failed", "info deployed"]);
});

/** A state whose plugin list loads the patch's plugins before others, with rules. */
function orderState(userlist = []) {
  return {
    ...state(),
    loadOrder: {
      "skyrim.esm": { enabled: true, loadOrder: 0 },
      "lux via.esp": { enabled: true, loadOrder: 1 },
      "my patch - mod mallet moves.esp": { enabled: true, loadOrder: 2 },
      "jk's whiterun.esp": { enabled: true, loadOrder: 3 },
      "switched off.esp": { enabled: false, loadOrder: 4 },
      "other - mod mallet paths.esp": { enabled: true, loadOrder: 5 },
      "my patch - mod mallet paths.esp": { enabled: true, loadOrder: 6 },
      "citizens.esp": { enabled: true, loadOrder: 7 },
      "dyndolod.esp": { enabled: true, loadOrder: 8 },
    },
    userlist: { plugins: userlist },
  };
}

const MOVES = "My Patch - Mod Mallet Moves.esp";
const PATHS = "My Patch - Mod Mallet Paths.esp";

test("a patch's plugins are kept after every plugin switched on but generated ones", () => {
  const ask = (current, fields) =>
    link.plan(current, { ...request(), action: "load-last", ...fields }, NOW);
  const planned = ask(orderState(), { plugins: [MOVES, PATHS], except: ["DynDOLOD.esp"] });
  assert.equal(planned.code, "applied");
  assert.equal(planned.sort, true);
  assert.deepEqual(planned.rules, [
    { pluginId: "my patch - mod mallet moves.esp", reference: "jk's whiterun.esp" },
    { pluginId: "my patch - mod mallet moves.esp", reference: "citizens.esp" },
    { pluginId: "my patch - mod mallet paths.esp", reference: "citizens.esp" },
  ]);

  // A rule that is there already is not added again.
  const known = orderState([{ name: "my patch - mod mallet paths.esp", after: ["Citizens.esp"] }]);
  assert.equal(ask(known, { plugins: [PATHS], except: ["DynDOLOD.esp"] }).rules.length, 0);
  // Without `except`, a generated plugin is passed too.
  assert.equal(ask(orderState(), { plugins: [PATHS] }).rules.length, 2);
});

test("only Mod Mallet's own plugins can be kept last or freed", () => {
  const ask = (action, fields) =>
    link.plan(orderState(), { ...request(), action, ...fields }, NOW).code;
  assert.equal(ask("load-last", { plugins: ["Citizens.esp"] }), "failed");
  assert.equal(ask("load-last", { plugins: [] }), "failed");
  assert.equal(ask("load-last", { plugins: [MOVES], except: ["..evil.dll"] }), "failed");
  assert.equal(ask("load-last", { plugins: ["Missing - Mod Mallet Moves.esp"] }), "failed");
  assert.equal(ask("stop-load-last", { plugins: ["Citizens.esp"] }), "failed");
});

test("keeping plugins last adds Vortex's own rules and sorts once", () => {
  const api = fakeApi(orderState());
  const dispatched = [];
  api.store = { dispatch: (action) => dispatched.push(action) };
  const result = link.handle(
    api,
    { ...request(), action: "load-last", plugins: [PATHS], except: ["DynDOLOD.esp"] },
    NOW,
  );
  assert.equal(result.ok, true);
  assert.equal(result.code, "applied");
  assert.deepEqual(dispatched, [
    {
      type: "ADD_USERLIST_RULE",
      payload: {
        pluginId: "my patch - mod mallet paths.esp",
        reference: "citizens.esp",
        type: "after",
      },
    },
  ]);
  assert.deepEqual(api.emitted, [["autosort-plugins", true]]);
  assert.equal(api.notifications.length, 1);
});

test("keeping plugins last is taken back by removing their rules", () => {
  const api = fakeApi(
    orderState([
      { name: "my patch - mod mallet paths.esp", after: ["citizens.esp", { name: "JK.esp" }] },
      { name: "citizens.esp", after: ["lux via.esp"] },
    ]),
  );
  const dispatched = [];
  api.store = { dispatch: (action) => dispatched.push(action) };
  const result = link.handle(
    api,
    { ...request(), action: "stop-load-last", plugins: [PATHS] },
    NOW,
  );
  assert.equal(result.code, "applied");
  assert.deepEqual(
    dispatched.map((action) => [action.type, action.payload.pluginId, action.payload.reference]),
    [
      ["REMOVE_USERLIST_RULE", "my patch - mod mallet paths.esp", "citizens.esp"],
      ["REMOVE_USERLIST_RULE", "my patch - mod mallet paths.esp", "jk.esp"],
    ],
  );
  assert.deepEqual(api.emitted, [["autosort-plugins", true]]);
});

test("a rule of load-after can be taken back, and only one that is there", () => {
  const current = orderState([{ name: "faces.esp", after: ["College.esp"] }]);
  const ask = (plugin, after) =>
    link.plan(current, { ...request(), action: "remove-load-after", plugin, after }, NOW);
  assert.deepEqual(ask("Faces.esp", "College.esp").removeRules, [
    { pluginId: "faces.esp", reference: "college.esp" },
  ]);
  assert.deepEqual(ask("Faces.esp", "Other.esp").removeRules, []);
  assert.equal(ask("Faces.esp", "evil.dll").code, "failed");
});

test("sorting the plugins is what Vortex's Sort now does", () => {
  const api = fakeApi();
  const result = link.handle(api, request({ action: "sort-plugins", modId: undefined }), NOW);
  assert.equal(result.ok, true);
  assert.deepEqual(api.emitted, [["autosort-plugins", true]]);
});

test("a patch installed with enable is switched on, deployed, then its plugins", (t) => {
  const local = fs.mkdtempSync(path.join(os.tmpdir(), "mallet-local-"));
  const before = process.env.LOCALAPPDATA;
  process.env.LOCALAPPDATA = local;
  t.after(() => {
    process.env.LOCALAPPDATA = before;
    fs.rmSync(local, { recursive: true, force: true });
  });
  const patches = link.patchesDir(process.env);
  fs.mkdirSync(patches, { recursive: true });
  const patch = path.join(patches, "My Patch.zip");
  fs.writeFileSync(patch, "zip");

  const api = fakeApi();
  const dispatched = [];
  api.store = { dispatch: (action) => dispatched.push(action) };
  const ask = { action: "install-archive", path: patch, enable: true, plugins: [MOVES, PATHS] };
  const result = link.handle(api, request(ask), NOW, () => {});
  assert.equal(result.code, "installing");
  assert.deepEqual(dispatched, []);

  const installed = api.emitted[0][2];
  installed(undefined, "my-patch-id");
  assert.deepEqual(dispatched, [
    { type: "SET_MOD_ENABLED", payload: { profileId: "p1", modId: "my-patch-id", enable: true } },
  ]);
  assert.deepEqual(api.emitted[1], ["mods-enabled", ["my-patch-id"], true, "skyrimse"]);
  assert.equal(api.emitted[2][0], "deploy-mods");
  api.emitted[2][1](undefined);
  assert.deepEqual(dispatched.slice(1), [
    { type: "SET_PLUGIN_ENABLED", payload: { pluginName: MOVES.toLowerCase(), enabled: true } },
    { type: "SET_PLUGIN_ENABLED", payload: { pluginName: PATHS.toLowerCase(), enabled: true } },
  ]);

  // A cancelled install switches nothing on; without `enable` nothing is either.
  const other = fakeApi();
  other.store = { dispatch: (action) => dispatched.push(action) };
  link.handle(other, request(ask), NOW, () => {});
  other.emitted[0][2]({ name: "UserCanceled" });
  const plain = fakeApi();
  plain.store = { dispatch: (action) => dispatched.push(action) };
  link.handle(plain, request({ action: "install-archive", path: patch }), NOW, () => {});
  plain.emitted[0][2](undefined, "my-patch-id");
  assert.equal(dispatched.length, 3);

  // Only Mod Mallet's own plugins are switched on.
  const refused = link.plan(state(), request({ ...ask, plugins: ["Citizens.esp"] }), NOW);
  assert.equal(refused.code, "failed");
});

test("a deployment that failed is not said to run on", () => {
  const handlers = {};
  const api = { onAsync: (name, handler) => (handlers[name] = handler) };
  let changes = 0;
  const deployments = link.trackDeployments(api, () => changes++);
  handlers["will-deploy"]();
  assert.equal(deployments.active(), true);
  link.endDeployment(api);
  assert.equal(deployments.active(), false);
  assert.equal(changes, 2);
  // Ending what is not running, or on an API nobody tracks, does nothing.
  link.endDeployment(api);
  link.endDeployment({});
  assert.equal(changes, 2);
});
