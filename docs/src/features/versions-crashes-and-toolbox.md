# Versions, crashes, dependencies and the toolbox

Scope: What a game or mod update did to the setup, crash reports pointing at suspects, which plugin needs which, and the toolbox of what the setup needs besides its mods.

Decisions this book replaces as the place to read: [0026](../adr/0026-toolbox-log-and-restarting-vortex.md), [0044](../adr/0044-crash-reports-point-at-suspects.md), [0068](../adr/0068-which-plugin-needs-which.md), [0079](../adr/0079-version-changes.md).

All four parts answer the same kind of question: *why does the game not work today when it worked yesterday?* The causes are mostly not in the mods but beside them: a Steam update moved the game to a version the script extender or a plugin does not cover yet, a master was removed, a crash logger points at a file, Vortex is closed. How findings, kinds and the scan work is in [scan, findings and knowledge](scan-and-findings.md); which game each part works for is in [games](games.md) and the [matrix](../product/games.md).

## What it is for

- **Versions.** Steam keeps the game up to date. After an update the script extender may switch plugins off, and a game start later the user finds RaceMenu gone. Mod Mallet says before the game is started: the game moved from X to Y, these plugins no longer fit, and this is what usually happens next.
- **Crashes.** When the game crashes, people want to know which mod did it. Crash loggers write a report; reading it is guesswork even for experts. Mod Mallet points at suspects with an honest confidence and never names a verdict.
- **Dependencies.** Before removing a mod, someone who installs mods wants to know what would break; before removing a patch, what it needs. The load order as a diagram answers it.
- **The toolbox.** A user who has never opened a modding tool does not know that the script extender, the Address Library, the Visual C++ runtime, a 7-Zip and Mod Mallet's link into Vortex exist, let alone whether they fit. The toolbox lists them with how much the setup depends on each and one thing to do.

## How it works now

### 1. Versions, read from the files

A scan reads the versions of what is installed *as the files say now*, not as a log said at the last game start (a log is always one start behind and blind to plugins already removed).

**What is read** (`crates/mallet-game-bethesda/src/versions.rs`, with `pe.rs`, a small reader of Windows programs that seeks to the headers, the export table, the exported data and the version resource and never reads a whole file; programs over 512 MB are not opened):

- the game's version, from the version information of its program (`SkyrimSE.exe` 1.7.104.0);
- the script extender, if its loader is there: its version (SKSE's loader calls itself `0.2.3.1`, which is SKSE 2.3.1) and the game versions it ships a library for (`skse64_1_7_104.dll` is for 1.7.104; only where the extender names its libraries that way, `ScriptExtender::versioned_library`);
- the Address Library: the game versions it has a file for (`versionlib-1-7-104-0.bin`; `version-…` before 1.6; a file may carry a further number after the version);
- every DLL in the extender's plugin folder, in the folders a mod manager lays over the data directory first and then in the data directory: its file version and, for Skyrim Special Edition, what it says to SKSE. The plugin's export `SKSEPlugin_Version` points at an 848-byte structure (`SKSEPluginVersionData`, structure version 1): name, author, the game versions it was built for (up to 16, packed as `major << 24 | minor << 16 | build << 4`), flags for how it finds the game's code (Address Library, signatures), whether it depends on the layout of the game's structures (built for 1.6.629 or later, or none used), and the oldest script extender it accepts. A DLL that only exports `SKSEPlugin_Query` is older (before 1.6); one that exports neither is a library. `PluginDeclaration` is `VersionData`, `QueryOnly`, `Library`, `Unreadable` or `NotRead`.

**Only SKSE's version data is interpreted so far**, and only for `Game::SkyrimSe` (`exports`). For every other game, including Enderal Special Edition on the same program, the DLLs are listed with their file versions and judged by nothing (`NotRead`); the game and extender versions are still read where the files allow.

**The rule** (`mallet_analysis::versions::verdict`). A plugin runs in any game version if it finds the code without fixed addresses (Address Library *or* signatures) **and** uses the structures since 1.6.629 or none; every other plugin runs only in the versions it lists. The rule was read from the extender and matches every line of a real `skse64.log` on the reference setup (46 plugins, including ones that list stray versions next to their flags). A plugin with a way of independence the extender does not know is taken to fit: Mod Mallet does not guess about the extender's own reasons. A `QueryOnly` plugin does not load in game 1.6.317 (`ANNIVERSARY`) or later. A plugin that needs a newer script extender than the loader's version does not load.

**The findings** (`VersionChecks`):

| Kind | Sev. / conf. | Says | Way out named |
|---|---|---|---|
| `versions.plugin-wrong-game` | error / certain | Built for other game versions only, some of them older. Usually needs only the author's rebuild, within days. | wait; install the newer version the mod manager already knows (`updateKnown`); switch the mod off; roll the game back |
| `versions.plugin-needs-newer-game` | error / certain | Built for newer versions only, usually after a mod update for a game update this setup does not have yet. | same |
| `versions.plugin-before-anniversary` | error / certain | Made for the game before 1.6; needs a real change by the author. | same |
| `versions.plugin-needs-newer-extender` | error / certain | The user can update the extender. | update SKSE |
| `versions.extender-lacks-game` | error / certain | The extender has no library for this game version, so the game cannot start with it and no plugin loads. Counts the plugins. | wait for the extender |
| `versions.address-library-lacks-game` / `-missing` | error / certain | The Address Library has no file for this version (or is not installed) while plugins find the game's code through it; counted. | wait / install it |
| `versions.master-updated` | warning / hint | A plugin builds on a plugin whose mod was updated since the last scan while its own mod was not. | check the patch |
| `versions.loot-warning` | warning / hint | LOOT's general warnings whose conditions are about versions (`version(…)`, `product_version(…)`, naming no plugin), quoted in English. | LOOT's text |

Each finding about a plugin carries the game version, the versions the plugin was built for, whether the script extender's log of the last start *confirms* it (`confirmed`: the log is of the same game version and says that plugin was switched off for the game version), the update the mod manager knows (`update`), and, if the mod is known, the action to switch the mod off (`DisableMod`, on the user's click). `extender.plugin-incompatible` from the log is not repeated for a file the version checks have read (`covers`). What Mod Mallet does *not* know is whether a version-independent plugin really works in a new game version (Address Library entries may be missing, the game's code may have changed): it reports what the extender will refuse, and which Address Library file the plugins will look for.

**What changed since the last scan.** `ScanReport::versions` keeps the versions this scan saw (game, version of the last start, extender, every plugin's file version). The engine reads the previous report from the store (`Store::load_scan_without_findings`) *before* it saves the new one, and `changes` compares: the game, the extender, the plugins and the mods that changed (`ScanReport::version_changes`). A mod is matched by identifier or, because Vortex gives an updated mod a new one, by page and name. Without an earlier scan, a game updated since its last start (by the extender's log) still counts as a change (`since: 0`). Without the store (`--no-cache`), there are no changes at all.

**A change is kept** from scan to scan while something it broke is still broken (`unfit` plugin file names, `foundation_unfit` for the extender or Address Library), and for a week after it was noticed (`VersionChanges::KEPT_FOR`, seven days), so that the automatic re-checks and rescans of the desktop app do not hide it at once. Changes in a row are joined from the first version to the last, and dropped when a thing is back where it started (`merge`).

**The toolbox's version lines** come from the same reading: see below.

### 2. Crash reports

Many setups run a crash logger that writes a report on every crash. Three shapes are read (`crates/mallet-game-bethesda/src/crash_logs.rs`; the parser accepts any text and never panics):

| Logger | Where | File |
|---|---|---|
| Crash Logger SSE AE VR (and Buffout 4 for Fallout 4, same shape) | `<My Games>/<game>/SKSE/` (or the extender's folder) | `crash-YYYY-MM-DD-HH-MM-SS.log` |
| Trainwreck | `<My Games>/<game>/SKSE/Crashlogs/` | `crash-…log` |
| .NET Script Framework | `<game>/Data/NetScriptFramework/Crash/` | `Crash_YYYY_M_D_H-M-S.txt` |

Crash Logger and Trainwreck write next to the script extender's log, so their folders are taken from wherever that log was found, given or standard. **Only the reports of the last 30 days, at most the 20 newest, up to 16 MB each** are read (`WINDOW_DAYS`, `MAX_LOGS`, `MAX_LOG_SIZE`): older crashes say little about the setup as it is now, and 20 reports are more than anyone reads by hand.

**From a report** the parser takes: the exception, the crash address (`module+offset`), the program files of the probable call stack (at most 12 frames; frames Crash Logger marks `[S]`, found by scanning the stack, are left out), and the relevant objects with name, type, form ID as written, plugin and mesh. Where a report has no list of relevant objects, they are taken from the registers and the stack, without the `Modified by` lines (which list every plugin that ever touched a record). Form IDs are kept for showing, never compared.

**What is reported** (`mallet_analysis::crashes`), mapped to mods through the mod manager by plugin file, DLL path and mesh path:

| Kind | Sev. / conf. | Says |
|---|---|---|
| `crashes.recent` | note / certain | How many crashes in the window, the last one, example addresses. One for the setup. |
| `crashes.in-dll` | warning / likely | The game crashed inside a DLL a mod brings; that file's code was running when the game failed. One per DLL; its mod is named. |
| `crashes.mod-involved` | warning / hint | A mod whose records or meshes are relevant objects, or whose DLL is among the first six probable frames (`STACK_DEPTH`), may be involved; it may also just have been close by. One per mod, with the number of reports pointing at it and up to five clues. |

Files of Windows, graphics drivers (NVIDIA, AMD, Intel), Steam, the game and the script extender's own libraries (`skse64_…`, `sksevr_…`, `f4se_…`, `f4sevr_…`, `obse64_…`, and the prefix of the game's own extender, `nvse_…` and so on) are never suspects (`NOT_SUSPECTS`, `EXTENDER_LIBRARIES`, `is_suspect`). A crashed DLL is looked up in the game's extender plugin folder, which the engine puts into the facts (`CrashFacts::plugin_dir`, from `Game::script_extender`; Skyrim's folder if the facts say none). A crash in the game itself with nothing of a mod nearby is counted, not blamed. A DLL's identity is its path, a mod finding's is the mod, the summary's is the setup, so setting one aside survives new crashes.

The honesty is the point. A mod near busy places is named more often than it deserves; the number of reports pointing at it is shown so a single mention reads as what it is. There is no single culprit per crash and no finding per crash address.

### 3. Which plugin needs which

A plugin names the plugins it builds on, its masters, and the game closes while starting when one is not loaded. On the reference setup there are 397 active plugins (5 of the game, 75 Creation Club including `_ResourcePack.esl`, 317 mods) and 2,026 master links, of them 1,400 to the game's five masters; Lux.esp is needed by 94 plugins.

- **The report carries the load order** (`ScanReport::load_order`, `LoadedPlugin`): every active plugin in the order the game loads it, with its masters as it names them, where it comes from (`WorldOrigin`: the game, the Creation Club, or a mod) and the mod. A master that is not in the load order is not loaded; the analysis `masters` reports the one whose file is gone, and the views show any master that is not loaded beside the plugin that needs it.
- **The report also says** which installer option put each plugin in (`LoadedPlugin::option`, as `step › group › option`) and lists the masters active plugins need that are not loaded (`missingMasters`: the plugin, whether its file is there, the switched-off mod that has it, the page to get it, the plugins that need it) ([0113](../adr/0113-what-a-removed-mod-leaves-behind.md)).
- **What would have to go with a mod** is computed in `mallet-analysis` (`dependencies::stranded_by`, `stranded_positions`): every active plugin that would lose a master if the mod's plugins went, directly or because a plugin it needs would have to go too, in load order. The suggestion about a mod that collides widely (`mods.collides-widely`) names these plugins, with the mod of each, in its question. `plugins.switched-off-but-loaded` still counts its direct dependents only. The window works out the direct links itself from the report; only what would go with a mod, transitively, stays in the engine.

### 4. The toolbox

The engine looks at what a setup needs besides its mods and returns a list of `Tool`s (`mallet-core::toolbox`, `mallet-engine::toolbox::toolbox`, `mallet-game-bethesda::tools`). Like findings, tools carry no prose: an identifier, and `mallet-messages` puts it into words.

A `Tool` has:

- **need**: `required` (without it, mods that rely on it do not work), `recommended` (most setups use it; some of Mod Mallet's checks or fixes need it), `optional`;
- **state**: `ready`, `missing`, `outdated` (present, but not in the version the game or Mod Mallet needs), `stopped` (installed, not running);
- **group**: `mod-manager`, `manager-link`, `game`, `helper`, `mod-tool` (a program the mod manager lists for the game);
- version, path, the page to get it from, `provided_by` (the LOOT that Vortex has built in), and a `label` for a tool Mod Mallet has no words for.

`wants_attention` is a required or recommended tool that is not ready; the number is the badge on the toolbox in the sidebar and a line in *Next up* on the overview.

**What is on the list** (all only read):

| Tool | Need | How its state is told |
|---|---|---|
| the game's script extender (`skse`, `skse-vr`, `f4se`, `nvse`, `obse`, `obse64`, …) | required | loader missing → `missing`; where the extender ships one library per game version, the library for the game version (`skse64_1_7_104.dll`) missing → `outdated` |
| Address Library (Skyrim SE, Skyrim VR, Fallout 4) | recommended | no file → `missing`; no file for the game version → `outdated`; looked for in the extender's plugin folder of every folder Mod Organizer lays over the data directory too |
| Visual C++ runtime | required | 64-bit for the newer games, 32-bit for the older: version from the registry |
| Base Object Swapper (games where patches work) | optional | its plugin in the data folder, or in a mod's folder under Mod Organizer |
| UE4SS (Oblivion Remastered) | optional | its library beside the Unreal program |
| the editor Bethesda released (Creation Kit, GECK, Construction Set) | optional | its program in the installation |
| LOOT | optional (recommended when Vortex has it built in) | on its own: LOOT's folder or program; "built into Vortex" when Vortex keeps LOOT's masterlist for the game, with its date |
| 7-Zip | recommended | the program found as for installers |
| `extender-plugins` | required | "46/46 → 1.7.104": how many of the extender's plugins fit the game version by the rule above; `outdated` unless all do |
| PapyrusUtil, powerofthree's Papyrus Extender, JContainers (Skyrim SE) | recommended | shown only when installed; `outdated` if the plugin does not fit the game version by the same rule |
| Vortex | recommended | not installed → `missing`; installed and not running → `stopped` (from `tasklist`) |
| Mod Mallet's link (`mallet-link`) | recommended | extension folder absent → `missing`; the files in it are not the ones this Mod Mallet brings (an older or newer version, or the same version with other content) → `outdated` with the reason `files-older`, `files-newer` or `files-differ`; the files are right but Vortex still runs older code → `outdated` with the reason `restart-needed`; not answering → `stopped`. The version shown is the one in the **installed** `info.json` (`link::installed_extension`), not the bundled one; the running one is added as `runningVersion` where it is another. Vortex runs older code when its version string differs, or, with the same string, when it started (`startedAt` of `status.json`) before the folder's `index.js` was written (3 s leeway), so an update that kept its version string still asks for a restart (`link::runs_other_code`). The window shows the reason in the tooltip of the state (`RenderedTool.reasonLabel`, texts `tool-reason-*` in both languages) and, beside the version, "running X" where Vortex runs another one |
| Mod Mallet in Vortex's tool list (`mod-mallet-tool`) | optional | shown once the link can carry the request out, or when already listed |
| the tools Vortex lists for the game on its dashboard (xEdit, xEdit's quick clean, Wrye Bash, FNIS, BodySlide, Creation Kit; others as `vortex-tool-<id>`) | optional | ready if the program Vortex noted is still there; hidden tools, the game, its script extender and what the toolbox already has are left out |

The game version for these lines is taken from the game's program first, else from the extender's log. Under Mod Organizer, Vortex's tools and Mod Mallet's place among them do not apply and there is no link to install or restart (ADR 0064); the Address Library, Base Object Swapper, the line of extender plugins that fit and the libraries are looked for in the mods' folders first, as the game finds them (`tools::requirements_in`, `locate::extender_plugin_dirs`; the folders come from `ModOrganizer.ini` and `modlist.txt` alone, so the look every 15 s lists no mod folder).

**Actions of the toolbox**, all on a click:

- **Restart Vortex** (`restart_manager`, `mallet-source-vortex::app::restart`): closes Vortex the way its window's close button does (`taskkill` without `/F`, so Vortex saves its state), waits up to 30 seconds (`CLOSE_TIMEOUT`) for it to be gone and starts it again. It never kills Vortex. The button reads "Start Vortex" when Vortex is stopped, and asks for attention after the link was put into Vortex's folder, since Vortex loads an extension only after a restart.
- **Install or update the link**, **add or remove Mod Mallet in Vortex's tools**: described in [mod managers and actions](mod-managers-and-actions.md).
- **Get it**: opens the page of a tool that is not ready.

**Logs** (ADR 0026): the desktop app writes the engine's events to `%LOCALAPPDATA%\mod-mallet\logs\mod-mallet.log`, one plain line per event, and sets the file aside as `mod-mallet.previous.log` when it passes 2 MB; the extension has its own log in the shared folder. They exist so that the user, someone helping them and coding assistants can read what happened, and are never sent anywhere. See [logs](../reference/logs.md).

## What the user sees

- **Since your last scan** — at the top of the overview, a panel "Since your last scan (date): the game updated from X to Y, 1 script extender plugin, 3 mods". Its (i) says how many things no longer fit and what usually happens next; the names (each plugin by its mod, the extender or Address Library by its headline, and the fold-out list of updated plugins and mods, "name: from → to") are in the overview's drawer *Everything that is open* under *After the update*. It says what usually happens next (usually an author's rebuild within days), offers the button *To what is open* (only where something no longer fits), and a fold-out list of updated plugins and mods ("name: from → to"). Where the extender or Address Library does not fit, its headline is shown first. Putting it away is remembered in the viewer's browser only, under one key per game (`version-changes.tsx`); the panel comes back when something new is noticed (the key is made of the time, the game's new version and the unfit files). The command line prints the same as one sentence under its header.
- **Overview.** The version findings come as ordinary errors in *Next up* and in the list of everything open under it ([overview and next up](overview-and-tasks.md); the Tasks page is gone). Crash findings count as crash risks and come first.
- **The Mods page, "Dependencies" tab** opens on **one mod at a time** (`DependencyFocus.tsx`, `focusOf` in `dependencies.ts`): a search field for a mod, a plugin or a missing master (12 hits), the number of mods, and the button **Whole load order**. With nothing picked: a sentence on what the view does, **Needed, but not loaded** (each missing master with a tag *removed* where a switched-off mod has it, else *missing*, "switched off with ‹mod›" or "not installed", and how many plugins need it) and the plugins needed most, each mod once. Picking a mod shows its plugins and two sides, **Needs** and **Needed by**, each by mod, two levels deep: the plugins they name and, indented under each, what those name in turn (the second level lists mods' plugins only, since the game's own are needed by nearly all; a plugin appears once, at the nearer level). Masters that are not loaded lead the *Needs* side with their tag. Picking a missing master shows the plugins that need it and, under each, what needs those: what its removal left behind. Every name leads further; the mod's name opens its page. A plugin asked for from another page is picked here.
- **The whole load order**, behind **Whole load order** (and back with **One mod at a time**): the arc diagram on a canvas (`DependencyView.tsx`, `DependencyArcs.tsx`): every active plugin on one line, from left to right in the order the game loads it, in three stretches (the game, the Creation Club, mods). Hovering shows the plugin's name and its mod; clicking picks it; the left and right arrow keys step through the load order and Escape clears the pick. What the picked plugin needs is drawn above the line with solid arcs and triangles, what needs it below with dashed arcs and dots, so that the difference does not rest on colour alone. A search field finds a plugin or mod by name (12 hits are listed); with nothing picked the eight plugins most needed are offered. A master that is not loaded is listed as "not loaded" with the note that the game does not start while a plugin needs one.
- **A strip of the same diagram on each mod's page** with one sentence of what its plugins need and one of how many plugins of how many mods need them, each plugin named and linked (plugin → the tab with it picked, mod → its page). A canvas is used because 400 plugins and 1,500 arcs are too many for page elements.
- **Crash findings** appear in the same lists with their texts: how many crashes, the last, and the clues.
- **The toolbox page** (sidebar, with the number of tools needing attention on it; the overview's *Next up* says "N tools in the toolbox need a look"): the tools needed first, each with a dot (error tone for a required tool that is not ready, warning tone for a recommended one, muted for a stopped or optional one), its need, a sentence of what it is for, version and path, its state and the one action; the tools Vortex lists in their own section, and the optional ones folded under "optional". It is looked at again every 15 seconds while the window is visible (`tasklist` is started each time) and after every action.

## Rules and limits

- **Reads only.** Versions, crash reports, the load order and the toolbox only read files, run `tasklist` and read the registry for the Visual C++ runtime. The only things that change anything — restarting Vortex, installing the link, listing Mod Mallet in Vortex's tools, switching a mod off — happen on a click.
- **Vortex is never killed.** A close request, up to 30 seconds, then an error if it is still running (for example because it asks a question).
- **The extender's log is not a source of truth for the future.** It describes the last start. A log entry for a plugin that is no longer in the game is dropped. Whether it is still there is decided on the names in every plugin folder the game reads (below the installation and, under Mod Organizer, in each mod's folder; every spelling of each, `locate::extender_plugin_dirs`), matched whatever their case, so a DLL in a mod's `SKSE/Plugins` on Linux is not taken for gone.
- **Base Object Swapper is found by one lookup** (`locate::object_swapper`) for the toolbox line and for the report's `objectSwapper`, which the patch page reads, so the two can no longer disagree; its folders and file name are matched whatever their case.
- **A crash report shows what was nearby, not what was guilty.** Hence `hint` for a mod involved and `likely` only for a crash inside a DLL. Old reports are not read: they would keep removed mods under suspicion.
- **Not every DLL is a suspect** (`NOT_SUSPECTS`), and a mod is not blamed for a crash in the game itself.
- **Version data is SKSE's only**, for Skyrim Special Edition only. Other games' script extenders (F4SE, SKSEVR, …) describe their plugins differently; their DLLs are read for versions, not judged.
- **A change is kept a week**, unless something it broke is still broken.
- **Nothing is sent anywhere.** Logs hold paths on the user's machine and names of mods; the user reads before passing one on.
- **The Address Library and the script extender's libraries are looked for beside the loader and in the plugin folder only**, and under Mod Organizer in the plugin folder of each switched-on mod and the overwrite folder.

## Not tried yet, and open

- **The restart check by time** needs the running extension to write `startedAt` (0.13 does); an older one has no start time, and then only a different version string asks for a restart.

- **Never seen on a real game update.** The rule matches every line of a real `skse64.log` and a made-up Steam update is walked through a scan, a Steam update, a scan, a RaceMenu update and a scan in an engine test (`tests/version_changes.rs`). On the reference setup everything fits (46 plugins, 43 version-independent, 41 through the Address Library; three bound to 1.7.104 only: Fuz Ro D'oh, JContainers64, PapyrusUtil), so no version finding has ever appeared on a real machine. RaceMenu's `skee64.dll`, the reference problem, was no longer in the game. At a hypothetical 1.7.105 those three would be switched off.
- **The version kinds have weights and steps** (`health.ts`, `arrange.ts`) as the hand-over of ADR 0079 suggested: the plugin kinds weigh 12 like `extender.plugin-incompatible`, `versions.extender-lacks-game` and `versions.address-library-*` 20, the two guesses stay recommendations (quality 3 and 2); the steps are *update* (*install* for a missing Address Library), or one click where the finding offers a button. The numbers are judgement; no real game update has shown them.
- **Crashes outside Skyrim Special Edition.** The crashed DLL is looked up in each game's own extender folder and the extender's libraries are not blamed, tested with made-up facts (Fallout 4's `data/f4se/plugins`). Buffout 4's report is read like Crash Logger's (tested with a made-up report); Skyrim (2011) and the older games' loggers write other shapes or are unchecked; Oblivion Remastered writes Unreal dumps, not read. The ADR says "Crash Logger SSE AE VR" only.
- **In the health score** the crash findings count by what the engine says: `crashes.in-dll` (a warning, likely) is a crash risk, `crashes.mod-involved` (a hint) a guess, `crashes.recent` (a note) a note; see [Overview and next up](overview-and-tasks.md).
- **Nothing of this was tried in the game since 0.4.0.** Versions, crashes and the toolbox were not touched by 0.5.0 to 0.7.0 except in how the overview shows them.
- **Oblivion Remastered's game version** is not read (the program's fixed numbers are Unreal Engine's 5.3.2), so an OBSE64 built for an older game version is not noticed; see [games](games.md).
- **Other games' script extender plugins** are not judged by version data; F4SE's equivalent is not read.
- **MO2 has no link.** The toolbox's Vortex rows are absent under Mod Organizer, which has never run on a real instance.

## How it came to be

- **2026-11-15** — Many problems are next to the mods: a Steam update, a missing runtime, Vortex closed. The app gets a toolbox (versions compared, not only presence), a log file (an action through the link had failed on a real machine and nothing said why; the cause was a packaged app's private copy of `AppData`), and a way to restart Vortex on the user's click ([0026](../adr/0026-toolbox-log-and-restarting-vortex.md)). Later the toolbox became a page of its own and the sidebar lost its pill ([0048](../adr/0048-one-job-per-page.md)), keeping a badge.
- **2026-11-18** — Crash reports point at suspects, with honest confidence ([0044](../adr/0044-crash-reports-point-at-suspects.md)): three loggers, 30 days, 20 reports, three kinds from certain to hint.
- **2026-11-21** — Which plugin needs which: the load order in the report, a transitive "what goes with this mod", and an arc diagram ([0068](../adr/0068-which-plugin-needs-which.md)). Wired into the suggestions about mods to remove ([0061](../adr/0061-switched-off-mods-and-mods-to-remove.md)).
- **2026-11-28** — Crashes of other games' extender plugins are traced to their mods, and the version and crash kinds count in the score as the task list shows them.
- **2026-11-22** — After Steam updated the game to 1.7.104 and the extender switched RaceMenu off, versions are read from the files, the extender's rule applied before the game starts, and each scan compared with the one before ([0079](../adr/0079-version-changes.md)). The toolbox got the game version from the program and a line for the plugins that fit.
- **2026-11-28** — The Dependencies tab opens on one mod at a time, two levels each way, with removed mods marked; the arcs of the whole load order are one click away. The report names the installer option behind each plugin and the masters that are missing ([0113](../adr/0113-what-a-removed-mod-leaves-behind.md)).
- **2026-11-28** — Under Mod Organizer the toolbox finds the Address Library, Base Object Swapper and the extender's plugins in the mods' folders; before, it read only the game's own folder and called them missing.
- **2026-11-29** — On Linux the versions and the extender's log read the extender's plugins in Mod Organizer's mods whatever the case of `SKSE/Plugins`, and the toolbox and the patch page ask the same lookup whether Base Object Swapper is there; before, the toolbox could say ready while the patch page said missing.
- **2026-12-16** — the dismissal of the "since your last scan" panel is kept per game.
- **2026-12-17** — Brought up to date with 0.7.x: the Tasks page is gone (the version and crash findings are in *Next up*, the toolbox's attention count is a line there), the "since your last scan" panel is kept per game and says *To what is open*.
- **2026-12-17** — the Toolbox fits the window (R4): one line per tool, its purpose in a tooltip, the list scrolls inside; Settings, the place file and the pinned list scroll inside their tab or sections instead of the page.
- **2026-12-17** — The link's line shows what lies in Vortex's plugin folder, not the bundled version, with the reason it needs an update (older, newer or other files, or a restart because Vortex runs older code, also when an update kept the version string), and the running version where it differs (`Tool::reason`, `Tool::running_version`), worded in the tooltip of the state.
- **2026-12-17** — the names behind the "since your last scan" line moved from its (i) into the drawer *Everything that is open*; the line keeps counts (`version-change-lines.ts`, tested).
- **2026-12-20**: the toolbox's line for the Address Library reads the file names as the version facts do, so a file with a further number after the version (`versionlib-1-6-1170-0-1.bin`) counts as present for 1.6.1170 and the line no longer says *outdated* where the facts say the file is there.

### Where the decision records no longer hold

- ADR 0026 says the desktop app "shows the list as a view and only the overall state in its sidebar"; after ADR 0048 the toolbox has a page of its own with a badge on its sidebar entry and a tile on the overview. "What a game needs lives in its crate (`mallet_game_skyrimse::tools`)": it is `mallet_game_bethesda::tools`, with Vortex's rows in the engine. The "tasklist every fifteen seconds while the window is visible" holds, and runs whichever page is open.
- ADR 0026 also says the extension creates the patches folder so that it is the folder Vortex sees whatever environment Mod Mallet was started from; that belongs to [mod managers and actions](mod-managers-and-actions.md).
- ADR 0044 names Crash Logger SSE AE VR; the same reader is also used for Buffout 4's reports of Fallout 4. Its mapping of a DLL to a mod by the path `Data/SKSE/Plugins/…` follows the game's extender folder now.
- ADR 0068 says the diagram is on "each mod's page"; so it is, as a strip with the lists, and the "Mods page" has the two tabs "Mods" and "Dependencies". A mod's dependencies are also reachable from the question in a mod suggestion (`showDependency`).
- ADR 0079 gives the toolbox lines for the libraries (PapyrusUtil, Papyrus Extender, JContainers) without a game; they exist for Skyrim Special Edition only. The line about how many plugins fit is shown for every game whose plugins were read, which in practice is Skyrim Special Edition too.
- ADR 0079 says the report's `game.version` is now the program's version where it can be read: it is, where the program's version fits the packing; New Vegas's `1.4.0.525` does not fit it (the log's version is used then), and Oblivion Remastered shows Unreal Engine's number, 5.3.2.
