# Mod managers and actions

<!-- Feature book. Describes the app as it is; see docs/src/features/README.md. -->

Scope: Vortex first: the link, the state it hands over, actions requested from the mod manager, file overrides, Vortex's tools and Mod Mallet among them, switched-off mods taken out; Mod Organizer 2 as the second manager.

Decisions this book replaces as the place to read: [0009](../adr/0009-mod-managers.md), [0020](../adr/0020-actions-through-the-mod-manager.md), [0021](../adr/0021-state-from-the-link.md), [0026](../adr/0026-toolbox-log-and-restarting-vortex.md), [0061](../adr/0061-switched-off-mods-and-mods-to-remove.md), [0063](../adr/0063-the-tools-vortex-knows.md), [0064](../adr/0064-mod-organizer-2-as-the-second-manager.md), [0073](../adr/0073-switched-off-mods-taken-out-through-vortex.md), [0113](../adr/0113-what-a-removed-mod-leaves-behind.md).

Two reference pages describe the same link in more detail and still match the code: [The link to Vortex](../reference/vortex-link.md) (file formats) and [Logs](../reference/logs.md).

## What it is for

The mod manager knows which mod a file belongs to, which mods are on, and what was chosen in their installers. Mod Mallet needs that to name the mod in every finding. It also needs the mod manager to *change* things: reinstall a mod, switch a mod or a plugin off, let one plugin load after another, give a file of one mod precedence over another. Mod Mallet does none of this behind the manager's back: it reads the manager's records, and asks the manager, on the user's click, to act. Vortex does it through a small extension. Mod Organizer 2 cannot be asked, so Mod Mallet words the step for the user to take there.

## How it works now

### One question at a time: `ModSource` (`crates/mallet-core/src/mods.rs`)

Analyses see a mod manager only through the `ModSource` trait. It has four questions; only the first is required, the others answer "does not say" by default:

| Method | Answers |
| --- | --- |
| `provider_of(path)` | the mod that put the file at that path into the game |
| `staged_files(mod)` | every file the manager keeps for a mod, deployed or not ([0049](../adr/0049-the-files-every-mod-brings.md)) |
| `switched_off_with(path)` | switched-off mods that bring a file at that path |
| `switched_off_files()` | every file of the switched-off mods (added by [0061](../adr/0061-switched-off-mods-and-mods-to-remove.md)) |

`ModRef { source, id, name }` names a mod; `source` is `"vortex"` or `"mo2"`. `NoModSource` is the answer when no manager is known: the scan still runs and findings carry no mod name. The report says which manager it used (`manager`) and lists the mods (`ModInfo`: name, version, newer version, page, whether on). ADR 0064 speaks of three questions; the fourth came with 0061.

### Vortex: read from files, written through the link

**Reading** (`crates/mallet-source-vortex`). Vortex is never opened while it runs and never edited.

- The **deployment manifest** `vortex.deployment.json` in the game's `Data` folder (for Oblivion Remastered `vortex.deployment.oblivionremastered-data-folder.json`) lists every deployed file and its mod. Its `targetPath` must lie inside the game directory. *Without a manifest there is no mod list at all*, even if Vortex's state exists.
- The **state** (`state.rs`): downloads path, the profile in use, each profile's `modState`, the installed mods with their attributes (names, version, newest version, author, homepage, source, installer choices), the downloads that belong to them, and the tools Vortex lists for the game. Mod name = the first non-empty of `customFileName`, `logicalFileName`, `modName`, `name`, else the folder. A Nexus page is built only for `downloadGame == "skyrimse"`; other games use an `https` homepage.
- The **staging folder** (from the manifest or the places): only folder listings are read, cached per mod under the folder's modification time (`staged-files-1`). Switched-off mods' folders are listed too.
- Which state file: `<link folder>\state\<game>.json` if it exists and is **strictly newer** than Vortex's hourly backup `%APPDATA%\Vortex\temp\state_backups_full\hourly.json`; on equal times the backup wins; if the link's file cannot be parsed, the backup is read (`crates/mallet-engine/src/installers.rs`). A state file named on the command line (`--manager-state`) is read as it is. The report names the file it read. A scan never asks the link for anything.

**Writing** goes through the extension `mod-mallet-link` (`integrations/vortex-extension`: `index.js`, `info.json`, `package.json`, tests under `test/`). It is plain JavaScript without a build step, version **0.10.0**, and uses Vortex's own actions and events, so Vortex stays the one that changes the setup.

### The link (`crates/mallet-source-vortex/src/link.rs`, `index.js`)

Mod Mallet and the extension talk through a folder, `%LOCALAPPDATA%\mod-mallet\vortex-bridge`. A folder needs no permission, cannot be reached from another machine and can be inspected in a file manager.

| File | Written by | What |
| --- | --- | --- |
| `status.json` | extension | `{protocol: 1, extensionVersion, startedAt, heartbeatAt}`; every 5 s (`HEARTBEAT_MS`); removed when Vortex closes cleanly |
| `state\<game>.json` | extension | the parts of Vortex's state a scan reads, for the game of the active profile, with `writtenAt`; written at start and within a second of a change of the profile, the mods, the mod states, the download path or the tools (`snapshotSources`) |
| `requests\<id>.json` | Mod Mallet | one request, written through a `.tmp` and renamed; id is hex and the extension accepts only `^[0-9a-f-]{1,64}\.json$` |
| `results\<id>.json` | extension | `{id, ok, code, detail?}`; Mod Mallet reads `code` and `detail` |
| `app.json`, `app-icon.png` | Mod Mallet, at start | where Mod Mallet runs from; written only if the folder exists (`crates/mallet-engine/src/dashboard.rs`); the extension trusts it only if it names an absolute `.exe` that exists |
| `dashboard-tool.json` | extension | the games for which the user added Mod Mallet to Vortex's tools |
| `extension.log`, `extension.previous.log` | extension | one line per event, set aside above 1 MB |

The extension also creates `%LOCALAPPDATA%\mod-mallet\patches`, the folder from which it installs patches, so that it is the folder Vortex sees whatever environment Mod Mallet was started from.

Timing: the extension polls `requests` every 1 s (`POLL_MS`) and discards a request older than 60 s (`expired`). Mod Mallet counts the link as running if the heartbeat is at most 15 s old and waits 10 s for a result (`DEFAULT_TIMEOUT`), polling every 100 ms; on timeout it withdraws its request and says there was no answer.

**Installing the extension** is the user's click (`install_manager_link` in the Tauri shell, or `mallet vortex install-extension`). `link::install_extension` writes exactly two files, `index.js` and `info.json`, both compiled into Mod Mallet, into `<Vortex data>\plugins\mod-mallet-link\`. It fails if `%APPDATA%\Vortex` does not exist. The link counts as *installed* only if both files are byte-identical to the bundled ones; **there is no version comparison and no minimum version in Rust**. An older or newer file simply counts as not installed. A *restart is needed* when the running extension's version string differs from the bundled one. Vortex has to be restarted once after an installation.

**Requests the extension handles** (`ACTIONS`, `handle` in `index.js`). Every request first needs protocol 1 and a known action (`unsupported`), `createdAt` less than 60 s old (`expired`), and the game Vortex manages to equal the request's game (`wrong-game`).

| Request | What the extension does in Vortex | Needs | Codes |
| --- | --- | --- | --- |
| `reinstall-mod` (`modId`, optional `tick`, `untick`) | takes the `untick` options out of the saved choices and adds the `tick` options (only FOMOD choices), then the event `start-install-download`; afterwards, if the mod was on, `mods-enabled`. On a failed install it puts the old choices back | first version; `tick` 0.6.0; `untick` 0.10.0 | `started`, `unknown-mod`, `archive-missing` |
| `install-archive` (`path`) | event `start-install`; only a `.zip` from the `patches` folder, by its file name | first version | `installing`, `not-allowed` |
| `load-after` (`plugin`, `after`) | `ADD_USERLIST_RULE` (type `after`, lower-cased names, unless an equal rule exists), then `autosort-plugins` | 0.5.0 | `applied`, `failed` |
| `set-mod-enabled` (`modId`, `enabled`) | `SET_MOD_ENABLED` and `mods-enabled` | 0.5.0 | `applied`, `unknown-mod`, `failed` |
| `set-plugins-enabled` (1 to 50 plugins) | `SET_PLUGIN_ENABLED` for each, then shows Vortex's plugin list narrowed to the first (`SET_ATTRIBUTE_FILTER`) | 0.9.0 | `applied`, `failed` |
| `file-overrides` (1 to 200 files, `leaveOut`, `provide`) | `SET_FILE_OVERRIDE` per mod with full paths into the game's `Data`, then `deploy-mods` | 0.7.0 | `applied`, `failed`, `unknown-mod` |
| `add-to-tools`, `remove-from-tools` | `ADD_DISCOVERED_TOOL` (with the icon copied to where Vortex looks) or `SET_TOOL_VISIBLE`, and `dashboard-tool.json` | 0.8.0 | `applied`, `failed` |

The "needs" column comes from the extension's history; the Rust side does not gate on it, an older extension answers `unsupported`.

**File overrides** follow Vortex's own editor of file conflicts, which keeps overrides as the files a mod leaves out. For each mod in `leaveOut` the extension adds the files to its overrides; for each mod in `provide` it removes them; other overrides stay; then Vortex deploys. A mod named in both lists would get two dispatches, the later wins (not tested). The extension assumes the game's `Data` folder.

### Actions (`crates/mallet-core/src/action.rs`, `crates/mallet-engine/src/actions.rs`)

A finding names the *actions* that would address it; an action says what to do to which mod and carries no instructions for a manager. Seven exist:

| Action | Offered by | In Vortex |
| --- | --- | --- |
| `ReinstallMod {mod, tick, untick}` | `installer.options-now-recommended` (tick), `installer.options-no-longer-fit` and missing masters from an installer option (untick, and tick where a group needs another option) | `reinstall-mod` |
| `HideObjects {patch}` | the patch page | writes the patch archive into `patches\`, then `install-archive` (needs the game's Base Object Swapper) |
| `LoadAfter {plugin, after}` | face mismatches only (`faces.rs`; the face plugin must be an `.esp` of a managed mod that the winner does not name as master); a duel about faces carries it, duels about textures, meshes and other files carry none | `load-after` |
| `DisableMod {mod}` | missing masters (first for a mod that is only patches for what went, else last), incompatibilities, extender, mostly overridden, collides widely, versions | `set-mod-enabled` false |
| `EnableMod {mod}` | a texture only a switched-off mod brings, mods whose masters are off after the game rewrote the load order, a missing master a switched-off mod has | `set-mod-enabled` true |
| `DisablePlugins {plugins}` | switched-off mod still loaded, same rewrite, a missing master's plugin and what builds on it | `set-plugins-enabled` false |
| `FileOverrides {files, leave_out, provide}` | the catalogue's version choice and its reset | `file-overrides` |

The statuses (`ActionStatus`): `started`, `installing`, `applied`, `link-missing`, `manager-not-running`, `no-answer`, `wrong-game`, `unknown-mod`, `archive-missing`, `unsupported`, `failed`, `by-hand`. `outcome_of` maps the extension's codes one to one for the first and the error cases it knows; `expired` becomes `no-answer`; everything else, including `not-allowed`, becomes `failed` with the detail. If the installed link is not current the answer is `link-missing` before anything is sent. **A reinstall with options is not sent to an extension too old for them** (`link::reinstall_understood`: `tick` needs 0.6.0, `untick` 0.10.0, an unreadable version counts as too old). An older one takes the request and ignores the options without saying so, so a reinstall meant to leave a patch out would open the installer with that patch still ticked and count as handed on. The answer is then `unsupported`, with the running version as detail, whether or not the current link is installed. The window offers, only on the click, **Update the Vortex extension** where the installed one is not current, else **Restart Vortex** where Vortex still runs the old one (`linkRepair` in `action-outcomes.ts`, `LinkRepairButton` in `Actions.tsx`, on a finding and in the group *After removing ‹mod›*).

**An action runs only because the user pressed its button** (or typed its command). A scan never runs one; every call of `run_action`, `install_manager_link`, `restart_manager` and `set_mallet_tool` sits behind a Tauri command or a CLI branch that a button or a typed command reaches. The command line can only reinstall a mod (`mallet vortex reinstall <mod-id>`). Two bulk paths exist. "Take all steps" of a group *After removing ‹mod›* on the task page runs its steps in a row after one question, the plugins to switch off merged into requests of at most 50, and stops at the first answer that says the manager cannot be reached ([Overview, health and tasks](overview-and-tasks.md)). And picking a side of a duel (and the ranking's "decide all", see [Asset collisions and the catalogue](assets-and-catalogue.md)) runs the side's `LoadAfter` actions in a row and stops after the first answer that says the manager cannot be reached (`link-missing`, `manager-not-running`, `no-answer`, `wrong-game`).

**An action is started, not completed.** `started` means Vortex has opened an installer, which the user finishes or cancels there. `applied` means Vortex has made the change; Vortex may still ask to deploy. The window offers **Scan again** after `started`; after `applied` and `installing` the live scan notices the change within 5 s if it is on. **Undo is always done in Vortex**: untick the rule, tick the mod or plugin, remove the overrides (the catalogue's "take the choice back" resets them), remove the patch mod.

Findings carry no prose; the button's label and description come from `mallet-messages` (`locales/*/ui.ftl`).

### Switched-off mods taken out

The engine lists, in the report's `switchedOffPlugins`, every plugin directly in `Data` that a switched-off mod brings, unless another mod that is on deploys that path or the plugin is the game's own or Creation Club (`crates/mallet-engine/src/switched_off.rs`). Each has `loaded` (it is among the active plugins) and `left_behind` (the files in `Data` named like the plugin, and archives of the same stem, that no manager put there). Two findings follow (`crates/mallet-analysis/src/switched_off.rs`):

- `plugins.switched-off-but-loaded` (warning, certain): the game loads a plugin of a mod that is off. Arguments include whether Vortex still lists the mod as provider of the path (`deployed`: it has not deployed since), the files, and the plugins of other mods that would lose a master (`stranded_positions`, [0068](../adr/0068-which-plugin-needs-which.md)). **Only when the mod is not `deployed`** it carries the action `DisablePlugins` for the plugin and every stranded dependent. When it is deployed the text says to deploy in Vortex and scan again, and offers nothing. (ADR 0073 says the button is offered where a copy was left behind; the code offers it whenever the mod is not deployed.)
- `plugins.switched-off-left-behind` (info): the plugin is no longer loaded but files remain; they do no harm, but if the mod is switched on again Vortex sets them aside once more, and ticking the plugin loads the old copy.

The window (`still-loaded.tsx`) shows the files, the plugins that build on it, a button that asks first when others build on the plugin ("… the game would not start with them. Nothing is deleted; you can tick them again in Vortex's list of plugins. Go ahead?") and **Show in the Data folder**, which opens the file explorer with the plugin selected (`show_data_file`; accepts only a plain plugin or archive name that exists). **Mod Mallet never moves or deletes the files**: it names them and says to move them out by hand.

**Decisions wait.** `splitWaiting` (`switched-off.ts`) keeps decisions about a plugin the game no longer loads out of the pages: they do not count, do not go into the patch and are not open work, and are merged back before saving. The patch page says how many wait and that the next patch leaves out objects of such plugins; when the mod is on again and loaded they count again. A decision waits only for a plugin whose entry in `switchedOffPlugins` has `loaded == false`.

Under Mod Organizer 2 the same plugins are named: `Mo2Setup::switched_off_files` lists every file of the switched-off mods. A plugin of a switched-off mod is loaded there only if a copy lies in the real `Data` folder or the overwrite folder, so it is never `deployed`, and its button is worded as a step in Mod Organizer. The texts still speak of deploying and of a mod manager setting copies aside, which Mod Organizer does not do.

### Vortex's tools and the toolbox

The toolbox (`crates/mallet-engine/src/toolbox.rs`, `Toolbox.tsx`) shows what a setup needs besides its mods; the other half of it is in [Versions, crashes, dependencies and the toolbox](versions-crashes-and-toolbox.md). The parts that belong to the mod manager:

- **Vortex** (recommended): missing if `Vortex.exe` is not found, stopped if not running (`tasklist`), ready if running. The button **Restart Vortex** (or **Start Vortex**) closes it the way its window's close button does (`taskkill` without `/F`), waits up to 30 s (`CLOSE_TIMEOUT`) for it to be gone, then starts it again. It never kills it; it happens only on the click.
- **Mod Mallet link in Vortex** (recommended): missing if `info.json` is absent, outdated if the files are not the bundled ones or a restart is needed, stopped if current but not answering, ready otherwise. Buttons: **Install the extension** or **Update the Vortex extension**; afterwards "Extension placed" and the restart button becomes primary. The sidebar's small card says "Link not installed", "Restart needed for the new link", "Link update available" or "Link ‹version›".
- **Tools in Vortex**: the tools Vortex lists for the game, read from the link's state if newer and it has tools, else the backup, never from Vortex's database. Each is *ready* if its program still exists, else *missing*; always optional, so never an attention badge. Kinds are told apart by the program's file name (`classify_listed_tool` in `mallet-game-bethesda/src/tools.rs`): `xedit-clean`, `xedit`, `wrye-bash`, `fnis`, `bodyslide`, `creation-kit`; the game, its loader and launchers, Mod Mallet's own entry and a kind the toolbox already shows are not repeated; of two entries of one kind the first in the order of Vortex's tool ids wins; an unknown program is listed under Vortex's name. A tool Vortex could discover but has not is not shown at all, since "not known to Vortex yet" cannot be told from "not installed".
- **Mod Mallet among Vortex's tools**: a button **Add Mod Mallet to Vortex's tools** / **Remove Mod Mallet from Vortex's tools** (offered when the link is ready or the tool is already there) sends `add-to-tools` or `remove-from-tools`. The extension accepts it for the games in its own list (`MALLET_GAMES`), which names all ten games Mod Mallet knows by Vortex's identifiers (Enderal Special Edition and Oblivion Remastered since 0.9.1); an engine test (`the_vortex_extension_knows_every_game_mod_mallet_knows`) fails when a game is added to Mod Mallet and not to the extension. The extension never does it by itself; its one unprompted act is keeping the program path current (`keepToolCurrent`, on start and each heartbeat) for a tool the user added: it never adds a tool that is not there, so one the user removed stays removed.
- **Mod Mallet launches no tool.** Vortex starts a tool with the setup the tool expects (mods deployed, its own start hooks); one started from outside would see another game folder. A finding about plugins that need cleaning names the Vortex tool that helps ("Quick Auto Clean is among your tools in Vortex: start it from the dashboard"); the line is built by the window (`tool-hint-text.ts`) from the toolbox. Under Mod Organizer, whose list of programs is not read, the line says to start SSEEdit's Quick Auto Clean from Mod Organizer's list of programs above the Run button, so that it sees the mods; the window tells the two apart by the toolbox, which always has a row for Vortex under Vortex and none under Mod Organizer.
- The toolbox is re-read every 15 s while the window is visible (reads only; `tasklist` runs each time).

### Mod Organizer 2 (`crates/mallet-source-mo2`)

Mod Organizer never puts mod files into the game. Each mod stays in its folder and a virtual file system shows the game the files of every switched-on mod, merged by priority, with the `overwrite` folder on top. A scan that read the data directory would see a game without mods. So:

- **Reading an instance.** An instance is portable (`ModOrganizer.ini` and `portable.txt` beside `ModOrganizer.exe`, anywhere) or global (a folder with `ModOrganizer.ini` under `%LOCALAPPDATA%\ModOrganizer\`). From `ModOrganizer.ini`: `gameName`, `gamePath`, `selected_profile` and the folders (`%BASE_DIR%` resolved). From the profile: `modlist.txt` (`+` on, `-` off, `*` not managed; names ending `_separator` are headings), `plugins.txt`, `loadorder.txt`, `settings.ini`. From each mod: `meta.ini` (version, modid, url, installation file) and the names of its files; `.mohidden` files and the top-level `meta.ini` are not mod files. The `overwrite` folder is the mod `Overwrite`, the highest winner. Mods are named by their folder. Files appear as `data/<path>`.
- **The data directory as the game sees it.** `Mo2Setup::data_folders()` gives the folders in winning order, the engine passes them to the game adapter as `VirtualData` (`mallet-game-bethesda/src/ingest.rs`): plugins and archives come from the first folder that has them, loose files from the first that has the path, and the load-order library gets the same folders. The profile's folder is where `plugins.txt` is read. For Vortex the list is empty.
- **What reads a few files outside a scan** sees the same folders through `GameView` (`crates/mallet-engine/src/managers.rs`), which reads only `ModOrganizer.ini` and the profile's `modlist.txt` (`Mo2Layout`, no mod folder is listed) and gives the folders and the profile's folder for `plugins.txt`: the patch already in the game (swap files in a mod's folder, the first folder that has one wins), the moves plugin (plugins found in the mods' folders), the toolbox (Address Library, Base Object Swapper and the script extender's plugins in a mod's folder), the versions of a file on the duel page (each copy named after the mod whose folder holds it or its archive; a copy in the real `Data` folder is nobody's) and the comparison of other files. `Mo2Setup` answers all four `ModSource` questions.
- **Which manager.** Each game's settings keep `manager` (`vortex` or `mo2`). Until the user chose, `suggested()` proposes Vortex if a deployment manifest exists, `%APPDATA%\Vortex` exists or there is no global Mod Organizer instance, else Mod Organizer; it opens no file. First run and the places in Settings show the managers, each instance as its own choice; which global instance manages which game is read only after the user agreed; an instance of another game is not used (the scan goes on without attribution). Command line: `--manager mo2`, `--mo2-instance`, `--mo2-profile` (the default is `vortex`, not the app's suggestion).
- **Places.** `manager-instance` and `manager-mods` are places like the others, found as "named in Mod Organizer's settings". The places of Vortex are not read for a game managed by Mod Organizer. A change of `ModOrganizer.ini`, `modlist.txt`, `plugins.txt` or the overwrite folder changes the setup fingerprint, so the live scan notices it.
- **Actions become instructions.** `ManagerOptions.by_hand` is true for Mod Organizer; `run_action` then returns `by-hand` for every action and nothing is written into Mod Organizer's files or a mod's folder. The wording is chosen by `render_action_for`: messages with the suffix `-mo2`, such as "Untick ‹mod› in Mod Organizer", "Reinstall in Mod Organizer: right-click the mod and choose Reinstall Mod", "drag ‹plugin› below ‹after› in the list of plugins on the right". Only `HideObjects` still writes: the patch goes into `patches\` and the status `by-hand` carries the archive's path ("Install it in Mod Organizer with 'Install a new mod from an archive', tick the new mod, then scan again"). A `by-hand` answer is neither a failure nor "handed on" (`action-outcomes.ts`): a task row opens with the step to take; picking a side of a duel, and the ranking's "decide all", show the step for each rule (the face finding's Mod Organizer wording, since the answer only says "as described") and do not count it among the changes that did not work. The toolbox leaves out the Vortex rows, the Vortex tools and the restart.
- **Other managers** (the Nexus Mods app, Wabbajack, Kortex) are notes in ADR 0064 only; nothing is built for them. Wabbajack lists install into a portable Mod Organizer instance and so work once the user names its folder, but the game folder of their "Stock Game" copy is not taken from `gamePath`.

## What the user sees

- **First run and Settings → places**: the manager, with Vortex and each Mod Organizer instance as choices; the places each would read; nothing is read or kept until the user confirms ([The app around it](app-shell.md)).
- **The sidebar's manager card** with the link state (see above) and the **Toolbox** page with its rows, buttons and the section "Tools in Vortex".
- **Buttons on findings** (`Actions.tsx`): the action's label; after pressing, the answer in words ("Vortex has opened the installer. Continue there, and scan again when you are done." / "Vortex has made the change. Deploy if Vortex asks for it; Mod Mallet scans again afterwards." / "Vortex is installing the patch…"); for `link-missing` an **Install the extension** button; under Mod Organizer the instruction and "Mod Organizer cannot be asked from outside. Make the change there as described, then scan again."
- **Where a mod is switched off but still loaded**: the task row, the mod's page and the note on a collision spot all lead with it and carry the same buttons ([Overview, health and tasks](overview-and-tasks.md)).

## Rules and limits

- **Mod Mallet never edits a mod manager's data or a mod's files.** The one exception is installing the extension into its own folder, on a click. Nothing is moved or deleted in the game's `Data` folder.
- **No action without a click**, none from a scan, and none that Mod Mallet then calls done: it says "started" or "applied", and the user finishes or undoes it in the manager.
- **The extension accepts a short, fixed list of requests**, only for the game Vortex has open, only fresh ones, patches only as `.zip` from the `patches` folder, at most 200 files and 50 plugins per request. Any program running as the same user could write a request. The requests that change Vortex without a dialog (`set-mod-enabled`, `set-plugins-enabled`, `load-after`, `file-overrides`, `add-to-tools`) do exactly what Vortex's own switches do; only `reinstall-mod` opens a dialog the user must complete.
- **A mod others build on can be switched off only after a question** that names what would no longer start.
- **No tool is launched** except Vortex itself, on the restart button.
- **Under Mod Organizer 2**, still not read through the virtual folders: the 3D views, the map's level of detail, the catalogue (which therefore offers no version choice there: it finds mods' loose copies only in Vortex's staging folder), models read for collisions, paths near hidden objects, the plugin of paths a patch carries, and LOOT's conditions. The installer re-check does not run (Mod Organizer keeps no usable record of installer choices). `loadorder.txt` and a profile's `LocalSettings` are read and not used, `gamePath` is read and not used, the mod author is empty, and the mods' folder listings are not cached.
- **Games whose load order is the files' dates** (Oblivion, Fallout 3, New Vegas) take the dates of the files in the mods' folders under Mod Organizer, which may differ from how it presents them.

## Not tried yet, and open

- **Mod Organizer 2 has never run on a real installation.** The maintainers have none. It was tried only with synthetic instances and with a made-up instance built from Vortex's staging folder on the reference setup (162 mods): 444 findings, the same ones as under Vortex, 231 s against 186 s for the scan (not measured on a real instance). Wabbajack lists were never tried.
- **Unticking installer options in advance** (`untick`, extension 0.10.0, [0113](../adr/0113-what-a-removed-mod-leaves-behind.md)) is tested on the extension's side only. Several reinstalls in a row from "take all steps" rely on Vortex queueing its installers; not tried. The extension does not say how many options it left out, so a `started` from 0.10.0 or later is trusted; an echo of that count would let the window check it, and needs a change of the extension.
- **Vortex**: the reinstall was tried on a real setup (and found to need the "enable" step Vortex's own entry does). Not found in the repository as tried in a real Vortex: ticking installer options in advance ([0034](../adr/0034-installer-options-ticked-in-advance.md): how Vortex matches a preset, by title or position, is undocumented), file overrides (0.7.0), adding and removing Mod Mallet among the tools (0.8.0), switching plugins off (0.9.0). `ADD_DISCOVERED_TOOL`, `SET_TOOL_VISIBLE`, `SET_FILE_OVERRIDE`, `SET_PLUGIN_ENABLED`, `ADD_USERLIST_RULE` and the events are not a documented extension API; a future Vortex may change them. The extension logs and goes on when a dispatch fails; the tests pin the shapes.
- A Mod Organizer plugin as the link (to take requests and switch mods) is left open: it needs installing code into the user's Mod Organizer and nobody here can try it.
- **Suspected bugs** (from reading, not run):
  - The text of `link-missing` says "not installed yet" also when another version is installed.
  - `link.rs`'s doc of the reply codes is stale.
  - With a state that exists but no deployment manifest, a Vortex user gets no mod names.

## How it came to be

- **2026-11-15**: the manager sits behind one trait; Vortex is read from its manifest and backup, writing back "will go through an extension"; Mod Organizer promised as the second adapter early enough to keep the trait honest ([0009](../adr/0009-mod-managers.md)). Actions go to the manager through a link folder and an extension that does what Vortex's own menu entry does ([0020](../adr/0020-actions-through-the-mod-manager.md)); a real reinstall showed the extension must also re-enable the mod. The extension also hands over Vortex's current state, because the hourly backup made a scan say "still broken" after the fix ([0021](../adr/0021-state-from-the-link.md)). A toolbox, a log, a restart of Vortex and the patches folder created by the extension ([0026](../adr/0026-toolbox-log-and-restarting-vortex.md)).
- **2026-11-16**: two more actions, `LoadAfter` and `DisableMod` (request `set-mod-enabled`), extension 0.5.0 ([0027](../adr/0027-findings-offer-decisions.md)).
- **2026-11-19**: a catalogue's version choice goes to Vortex as a file override (0.7.0) ([0054](../adr/0054-a-catalogue-of-the-games-things.md)).
- **2026-11-21**: switched-off mods and mods to remove: the engine names plugins the game still loads from a switched-off mod, the fourth `ModSource` question ([0061](../adr/0061-switched-off-mods-and-mods-to-remove.md)); the tools Vortex lists, and Mod Mallet among them (0.8.0) ([0063](../adr/0063-the-tools-vortex-knows.md)); Mod Organizer 2 as the second manager, read through its virtual folders, actions as instructions ([0064](../adr/0064-mod-organizer-2-as-the-second-manager.md)).
- **2026-11-22**: `DisablePlugins` and the request `set-plugins-enabled` (0.9.0) take a switched-off mod's plugin out through Vortex's plugin list; the files left behind are shown, never moved ([0073](../adr/0073-switched-off-mods-taken-out-through-vortex.md)).
- **2026-11-28**: Mod Organizer 2 read through its folders outside the scan too (the patch in the game, moves, the toolbox's libraries, versions of a file, other files compared) and its switched-off mods named; a `by-hand` answer no longer counts as failed; the cleaning hint speaks of Mod Organizer there; extension 0.9.1 knows Enderal Special Edition and Oblivion Remastered.
- **2026-11-28**: a reinstall can untick installer options that no longer fit (extension 0.10.0); missing masters offer the reinstall, switching off a patch mod or only the plugin, and switching the missing mod back on ([0113](../adr/0113-what-a-removed-mod-leaves-behind.md)).
- **2026-11-28**: the actions `MoveObjects` and `RepairPaths` are removed; moves and repairs reach the mod manager only inside a patch (`HideObjects`).
- **2026-11-29**: a reinstall with options is no longer sent to an extension too old for them (Vortex still running 0.9 after the new link was installed would have ticked the removed mod's patch again and the step counted as handed on); `unsupported` offers the update or the restart of Vortex.

Where the decision records and the code differ, this book follows the code: ADR 0020's "one kind of request" and "the first action" (now eight requests and seven actions) and its "ticking in advance is left for later" (done, [0034](../adr/0034-installer-options-ticked-in-advance.md)); ADR 0026's crate name (the tools live in `mallet-game-bethesda`) and its game-version source (the game's own program version comes first since [0079](../adr/0079-version-changes.md)); ADR 0054's "the window offers to update the link" (it is `link-missing` plus an install button, decided by byte equality); ADR 0063's "the first entry of a kind wins" (in the order of tool ids); ADR 0064's three `ModSource` questions; ADR 0073's condition for the button.
