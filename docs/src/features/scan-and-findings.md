# Scan, findings and knowledge

Scope: What a scan reads and in which order, what a finding is (kinds, confidence, identity), where knowledge comes from (LOOT, installers, the mod manager), and the checks that are not about places: masters, installers, meshes and textures, faces, generated plugins, the game rewriting the load order.

Decisions this book replaces as the place to read: [0004](../adr/0004-pipeline.md), [0005](../adr/0005-read-only-and-reversible.md), [0006](../adr/0006-store-is-a-cache.md), [0007](../adr/0007-findings.md), [0008](../adr/0008-knowledge-sources.md), [0013](../adr/0013-untrusted-input.md), [0019](../adr/0019-archives-through-7zip.md), [0021](../adr/0021-state-from-the-link.md), [0028](../adr/0028-pictures-of-textures.md), [0030](../adr/0030-rules-from-the-loot-masterlist.md), [0034](../adr/0034-installer-options-ticked-in-advance.md), [0035](../adr/0035-loots-messages-are-quoted.md), [0049](../adr/0049-the-files-every-mod-brings.md), [0056](../adr/0056-missing-textures-found-in-switched-off-mods.md), [0089](../adr/0089-when-the-game-rewrites-the-load-order.md), [0113](../adr/0113-what-a-removed-mod-leaves-behind.md), [0120](../adr/0120-a-changed-setup-is-read-again-in-parts.md) (with the books on mod managers and on dependencies).

This book is about the scan itself and the findings that are not about a place in the world. Findings about placed objects, doors and paths belong to the books on [map collisions](map-collisions.md) and [paths](paths.md); script extender versions, crash reports and plugin dependencies to [versions, crashes and the toolbox](versions-crashes-and-toolbox.md); the page that lists the findings (the overview, with *Next up* and the list of everything open) to [overview and next up](overview-and-tasks.md); the actions that act on them to [mod managers and actions](mod-managers-and-actions.md).

## What it is for

A person with several hundred mods cannot see what is wrong with the setup: the game starts, but a patch is missing, a plugin was switched off, a texture is purple. A scan reads the game's files and the mod manager's records, compares what it finds with what the files themselves, the mod manager and the community's lists say should be there, and returns a short list of things that are wrong, each explained in plain words and each with a stated confidence. A scan never changes anything.

## How it works now

### The three stages

A scan is a pipeline with all file, process and network access at the edges (ADR 0004). `mallet_engine::scan_with` (`crates/mallet-engine/src/lib.rs`) is the only place where the stages meet.

1. **Ingest.** Adapters read files and produce `Facts`, plain data defined in `mallet-core` (`crates/mallet-core/src/facts/`). Parsing is a pure function from bytes or text to facts; finding and opening the file is separate code.
2. **Analyse.** Each analysis is a pure function from `Facts` (and a `ModSource`, see below) to `Finding`s. `mallet_analysis::all()` lists them; `run_all` runs them all and sorts the result by severity, then confidence, then finding identity, so the order is the same on every run.
3. **Present.** `mallet-messages` turns findings into text in the reader's language; the shells (command line, desktop app) show them. Nothing in the analyses knows a language.

`mallet-core` and `mallet-analysis` do no I/O at all. An analysis is tested with hand-written facts and no file on disk. This is enforced by the dependency rules in [crates](../architecture/crates.md) and checked by `cargo xtask ci`.

### The steps of a scan

`ScanStep` (`crates/mallet-core/src/progress.rs`) has eight steps, always in this order. The engine reports the step and, for the slow ones, `done` of `of` items; counts are rationed to one report per 200 ms, except the first and the last of a step (`Progress`).

| # | Step | What happens |
|---|---|---|
| 1 | `library` | Find the game and list the files of its data folder. |
| 2 | `archives` | Read the file lists of the archives the game loads, in load order. |
| 3 | `meshes` | Read the loose meshes that matter: which textures meshes name, which were made for another game, which replace an archive's mesh. |
| 4 | `plugins` | Read the active plugins: masters, characters, placed objects, land, markers, navigation meshes, doors. |
| 5 | `mods` | Read the mod manager: which mod owns which file, installers (via 7-Zip), mod versions. Also reads LOOT's rules and the versions of the game and its script extender, without a step of their own. |
| 6 | `models` | Read the models of the objects that may collide, and of the hidden ones. |
| 7 | `checking` | Run the analyses, the world map, the duels, the path conflicts, the load order. |
| 8 | `saving` | Write the report into the store. Only `scan_and_store` has this step. |

Inside `scan_with` the order is: the manager's settings first (for Mod Organizer, whose profile decides what the game sees, ADR 0064); `gather_facts` (the extender log, crash reports, then the setup: steps 2–4); LOOT's rules; the mod manager (step 5); plugins of switched-off mods; whether the game rewrote the plugin list; the versions and what changed since the last scan; the patches Mod Mallet itself installed; models; paths between mods; analyses; report. The window shows the step as "Reading plugins 37 of 398" and "Step 3 of 8" (`scan-progress.tsx`, `scan-texts.ts`). The text of step 7 is "Checking your setup", because that step runs every analysis.

A scan that cannot read something does not fail. Without a load order the scan still reports what it can and adds `setup.load-order-unknown`; a file that cannot be read becomes `setup.file-unreadable` (ADR 0013, point 4). It fails only if the game directory is unknown or missing (`EngineError::GameNotFound`, `GameDirMissing`) or the game is not one Mod Mallet knows.

`ScanOptions` says where to look; every field that is `None` is found by a rule. The shells never decide anything: the command line (`mallet scan`) and the desktop app both build `ScanOptions` and call the engine.

### What a scan costs

Measured on the reference setup (379 plugins, 24 logical cores, release build, a copy of the app's cache, warm, nothing else running (the second round, below, was measured with other work on the machine, and says so); the median of three runs; `mallet scan --format json --cache <copy>` timed from outside, and the test `crates/mallet-engine/tests/scan_compare.rs`, which prints the steps). Before 2026-12-18 a scan took 74.6 s; now 35.5 s:

| Step | before | string tables once | and the twins shared |
|---|---|---|---|
| library, archives, meshes, mods, saving | 2.1 s | 2.1 s | 2.1 s |
| plugins | 32.4 s | 7.6 s | 7.6 s |
| models | 11.6 s | 11.0 s | 11.0 s |
| checking | 27.3 s | 26.7 s | 22.5 s |
| whole scan, test binary (system allocator) | 71.4 s | 47.4 s | 43.1 s |
| whole scan, `mallet` (system allocator) | 74.6 s | not measured | 45.1 s |
| the same with mimalloc ([ADR 0125](../adr/0125-mimalloc-is-the-allocator-of-the-shells.md)) | - | - | 35.5 s |

- **A localized plugin's string table is read once per scan.** `MarkerReader::names` (`ingest.rs`) remembers the table of the plugin it read last, so the map markers and the land of a plugin share one read (it was two, for about 75 Creation Club plugins, 165 ms each). The tables are found through `markers::StringIndex`: every loose `.strings` file and every one in an archive, sorted once per scan (0.2 s), so a plugin's table is a search and not a walk over every path of every archive. The choice is the same as before (English first, else the language that sorts first; a loose file beats an archive's of the same or a lesser rank; of equal ones the later archive wins), and a test compares the index with the old walk. `catalogue::string_table` (the Assets page, the moves and the plugin of paths) already looked into a path index (`LodLibrary`, only `strings/`), so it was left as it is.
- **The pairs of mods that duplicate each other are worked out once** (`Context`, used by the suggestion that a mod duplicates another and by the one that mods collide widely): 4.5 s less in step 7.
- **mimalloc** is the allocator of `mallet` and of the app, not of tests, probes or fuzz targets ([ADR 0125](../adr/0125-mimalloc-is-the-allocator-of-the-shells.md)). Peak working set 1.92 GB, with mimalloc 1.97 GB (median; 1.94 to 2.12 GB over runs); `mallet.exe` 18.75 MB, +48 KB.
- **Same result.** The report of every build was compared field by field with the one of the build before (`scan_compare.rs` writes it as JSON with the time left out): findings, mods, map places and spots, duels, versions and the rest are equal. The one exception was found and fixed on the way: the terrain heights and water of 4 to 5 of the 103 worlds differed between two runs of the *unchanged* build, because two cell records of different plugins at one place were picked in the order of a hash map (`terrain::Collector::finish`); the greater record ID now wins every time. Two runs of the fixed build are byte for byte equal (28,936,360 bytes); the old build's `map.worlds` differs from them only in those cells.
- **Scan speed 2 (2026-12-18): the analyses run side by side, and the plugins are read once for the paths.** Measured in one session, old and new binaries alternating, on a machine other agents were using (CPU load 17 to 52 % when sampled, so every figure is slower than on a quiet machine; the same old binary took 54 s here and 35.5 s above). `mallet scan` from outside, three pairs: old 51.0, 54.0, 54.3 s (median 54.0), new 30.2, 31.9, 34.0 s (median 31.9). The test binary with the system allocator, median of four old and three new runs:

  | Step | before | after |
  |---|---|---|
  | plugins | 12.5 s | 13.3 s (not touched; the difference is noise) |
  | models | 17.3 s | 11.8 s |
  | checking | 39.5 s | 14.5 s |
  | whole scan | 72.7 s | 43.4 s |

  - **Checking.** `Context` is `Send + Sync` now: a `OnceLock` per shared result instead of a `OnceCell`, and `ModSource: Send + Sync` (every manager's source and every test double already were; nothing else had to change). The other way, a `Context` per thread, would have made each thread compute the shared results again (the twins alone are 4.5 s). `run_each` (`mallet-analysis/src/lib.rs`) runs the analyses on as many threads as the machine has cores (standard scoped threads: `rayon` is only in the tree through LOOT's crates, and the engine already uses scoped threads), the four slow ones first; what two of them need (the collisions, the twins, the paths between meshes) is made once by whichever asks first, the other waits. Each analysis's findings go into a slot of its own, so the order is the order of `all()` whichever thread was quicker; `in_report_order` sorts as before. A test compares the side by side run with one analysis after the other. The engine's `analyse` is otherwise unchanged and still runs the map, the duels, the conflicts and the load order one after the other (about 1 s of the 11 to 12 s it takes now; the analyses themselves are bounded by the slowest, the conflicts of navigation meshes).
  - **Models.** The three readings of the plugins in this step (the cells around the objects the patch hides, around the meshes mods replace for each other or lay beside others', around those Mod Mallet repairs) were three passes over every plugin; they are one now: `walkways::read_each_with_destinations` reads each plugin once for the cells of all of them (the blocks of the union, then each reading keeps only the records its own cells would have entered; a test compares the one pass with the three readings alone, for cells in different blocks, with and without the plugins of paths, for outside and inside). The plugins are read on several threads and taken in one after the other in load order (`cells::read_ordered`: a window of reads ahead, so not everything is held at once), and the readings take a big plugin in at the same time. Placed objects that stand elsewhere are told apart before anything is built for them (`destinations::Collector::placed`). In the engine the plans (the models of objects that may collide, of objects without paths and of hidden ones, the three sets of cells) are worked out side by side, and the models are read while the plugins are. The paths reader stays what it was: `paths_between::read_between` and `read_repaired` became `plan_between` / `between_read` and `plan_repaired` / `repaired_read`.
  - **Memory.** The plugins are read ahead in a window (`cells::read_ordered`) and the models and the paths are read at the same time, so more is held at once: peak working set of `mallet scan` (release, mimalloc) 2.12 and 2.22 GB in two runs on a loaded machine, against 1.97 GB (1.94 to 2.12 GB over runs) of the build before, so about 0.15 to 0.25 GB more. The times of those two runs (141 s with a cold file cache, then 77 s) are not comparable with the table: the machine was busy with other builds.
  - **Same result.** `scan_compare.rs` on the real setup: the reports of the old binary (twice) and of every new build (twice or more) are the same bytes (28,936,360; sha256 6d713a2e...). `mallet scan --format json` differs between old and new only in `scannedAt`.
  - **What is left.** *Models*, about 12 s under load, of which about 2.4 s are the plans and 6 s the read of the plugins: the outside pass waits for the plugins about 2.8 s (the first, the game's own, takes 1.3 s alone) and takes them in for 3.6 s (2.2 million placed objects are looked at; the filter is by blocks of 8 by 8 cells, then by position), the inside pass 1.6 s after it; the two passes could be one but then the order of the versions of meshes would have to be kept by hand. *Checking*, about 14 s under load, was not split again: the analyses are bounded by the slowest, the rest of `analyse` is about 1 s. *Plugins* (12 s, 7.6 s above on a quiet machine) was not touched.

### The report

The result is a `ScanReport` (`crates/mallet-core/src/report.rs`, contract version `SCHEMA_VERSION = 1`, see [contracts](../reference/contracts.md)): the findings, the places that were read (`locations`), the game's name and version, counts (plugins, archives, installers, meshes), the mods the manager knows, the world map, duels, the installed patch, the load order, versions and version changes. Fields added later carry a serde default so the version number did not have to change.

### A changed setup is read again in parts (ADR 0120)

`crates/mallet-engine/src/recheck.rs` has two halves.

**The watcher** (`poll_changes`, `rebase_changes`) keeps one short text per source (`ChangeSource`, `crates/mallet-core/src/recheck.rs`), made by `watch`:

| Source | What it is compared by |
| --- | --- |
| `plugin-list` | the content of `plugins.txt` (a hash, read again only when size or time moved) |
| `mod-set` | Vortex's state, both the link's copy and the backup, parsed: the ids, install paths and archive ids of the mods and which are switched on; `writtenAt` and the rest are left out |
| `manager-records` | the same states: the mods' versions, newest versions, installer choices, names, the tools, the downloads path |
| `deployment` | the content of the list of deployed files |
| `data-dir` | the names (and size and time of the files) lying directly in the data folder, apart from the swap files; the folders of Unreal paks |
| `patches` | the swap files directly in the data folder |
| `extender-log` | the content |
| `staging`, `masterlist`, `manager-files` | size and time |

Downloads, the unpacker and crash reports are not watched: they do not change what a report says. `Watcher::poll` returns *idle*, *settling* or *due*. A look that differs from the baseline starts a clock; the same look 5 seconds later (`SETTLE`) and no fresh `"deploying": true` in the link's status file (written by extension 0.13.0 from Vortex's `will-deploy` to `did-deploy`; `Link::deploying`; an older extension never says so, and then only the quiet protects) make it due; every further change starts the clock again. `decide` maps the sources that differ to a plan: `patches` → the *patches* part; `deployment`, `manager-records` → the *manager* part; the mod set, the staging folder or the data folder → the *manager* part only if an announced action of Mod Mallet explains it (`Announced::FileOverrides`, `Announced::PatchInstalled`, set from `run_actions` and `hide_objects`; valid while the action runs (at most ten minutes) and, once the mod manager took the request, four minutes more for the deployment; withdrawn at once if the manager did not take it; kept until it runs out, because what it explains can come in steps: Vortex writes an override at once and deploys minutes later), else a full scan; the plugin list and the masterlist → the *plugins* part; the extender's log → the *manager* part (the game rewrites it at every start, so it is read again with what the manager says, not scanned for); the other manager's files are always a full scan. Vortex's state counts once, from the file a scan reads (the link's copy while it is the newer, else the backup), so the hourly backup catching up is not a second change. A due plan is told once; the shell calls `rebase_changes` when its check ends, which takes the setup as it was when the check *began* as the baseline (`begin_look`, called at the start of every scan and re-check), so that what changed while it ran is noticed afterwards. The shell does not call it after a failed check.

**The re-check** (`recheck`). Every scan keeps its facts and the findings of each analysis in memory (`retain`; one setup at a time, keyed by the scan options). `recheck(options, cache, parts)` asks the mod manager again (`ScanManager::read`, `into_parts`, the patches in the game), then
- *manager* part: first lists the files the game sees again (`ingest::file_lists_in`: the loose files and the archives it loads); if they are not those of the kept facts (a deployment moved, removed or added files) it fails with `PluginsChanged` and the shell scans in full, because the asset analyses read those files. Then it reads the extender's log again, sets the installers, the switched-off plugins, whether the game rewrote the list, the newer versions and the hidden objects in the kept facts and runs every analysis again (`analyse`, which a full scan also ends in), then replaces the mods, the findings, the duels, the map, the load order, the paths, the unreal paks, the versions and what is missing of the report; it forgets what the 3D views kept (the files may differ);
- *plugins* part: asks the load order for the active plugins; only if they are the plugins of the kept facts in the same order (case ignored, plugins the last scan could not read skipped) it reads LOOT's rules again into the kept facts and then does what the *manager* part does (the analyses run again over all facts, which is cheap beside reading them). Otherwise it fails with `PluginsChanged` and the shell scans in full;
- *patches* part: replaces the installed patch; only if the objects it hides differ from the kept facts, runs the analyses named in `DEPEND_ON_HIDDEN_OBJECTS` again and merges their findings.

The new report is stored as the last one. Without a kept scan of this setup it fails with `NothingToRecheck` and the shell scans in full. Each decision logs "the setup changed and has settled" (sources, plan, announcements), each re-check logs "re-checked the setup" (what was read again, findings, time).

Also kept for as long as the setup looks the same (the content fingerprint of the plugin list, data folder, patches, mod set, staging and deployment; `paths_fingerprint`): the full check of every broken place (`safe_path_repairs_kept`, namespace `path-checks`) and what the window keeps (`kept_text`, `keep_text`, namespace `kept-…`).

### The store is a cache

`mallet-store` (`crates/mallet-store/src/lib.rs`) is a SQLite file that holds only what a scan can recreate (ADR 0006):

- the last report (without findings) in one row, each finding in a row of its own;
- a `text_cache` table, `(namespace, key) → (fingerprint, value)`.

The layout has a version (`SCHEMA_VERSION = 4` of the store, not of the report; the finding's id is not unique in it, so two findings with one id cannot make a scan unsavable). A file with another number is emptied on the next open; there are no migrations. A report that this version cannot parse counts as no report (`last_report`). `synchronous` is off: the file holds nothing that cannot be recreated.

Adapters never see the store. They get the `TextCache` trait of `mallet-core`: a text under a namespace and a key, with a fingerprint of the files it came from. Asking with another fingerprint finds nothing. The namespaces in use today are `fomod` (installer descriptions, by archive size and modification time), `fomod-plugins` (the plugins in an installer's archive, one path per line, under the same fingerprint as `fomod`), `staged-files-2` (a mod's folder listing, by what its folders hold and their times), `loose-meshes`, `archive-meshes` and `mesh-textures` (what meshes name), `lod-texture`, `mesh-thumbnail`, `last-doors` (the stacked doors of the last scan, for merges), the re-check's `kept-<namespace>` entries (measures kept between partial re-checks), and the per-plugin caches of the game's own plugins (land, markers, doors). Reading the setup writes thousands of small entries, so it runs inside one transaction (`Store::batched`).

Each game has its own cache file: Skyrim Special Edition's is `cache.sqlite` in `%LOCALAPPDATA%\mod-mallet`, every other game's has its identifier added (`cache-fallout4.sqlite`, `game_cache_path`). `--no-cache` on the command line and a missing store give a scan without any of this; it then also reports no version changes (below).

What the user decided is not in the store. It lives in `%APPDATA%\mod-mallet\settings.json`, one section per game (`Settings`: places, findings set aside, duels, patches, ranking, chosen mod manager, last health). Deleting the cache is always safe; deleting the settings loses decisions.

### What a finding is

A finding (`crates/mallet-core/src/finding.rs`) carries no prose. It names a kind and the arguments for that kind's message; the text is made later.

- **Kind.** Declared once in `crates/mallet-core/src/kinds.rs` (`KindInfo`: id, severity, confidence, argument names) and listed in `ALL`. The id is `area.what-is-wrong`, is permanent and is never renamed or reused, because decisions refer to it. Adding a kind is described in [adding a finding](../architecture/findings.md); the generated [finding catalog](../reference/findings.md) lists all 52 kinds with their texts.
- **Severity** (`Severity`): `error` (something does not work), `warning` (probably looks or behaves wrong), `info` (shown as "note"; worth knowing). Fixed per kind.
- **Confidence** (`Confidence`): `certain` (a fact read from the setup), `likely` (a heuristic that is usually right), `hint` (knowledge that may not apply here). Fixed per kind. Only `certain` findings may ever be fixed without asking, and only by an action that is trivially undone. No kind does that today: every action waits for a click.
- **Subject** (`Subject`): a `File` (path relative to the game directory, lower-cased, with `/`), a `Mod` (manager and the manager's own id), an `Override` (winner and loser), a `Pair` (two parties in a fixed order that does not depend on the load order), or the `Setup`.
- **Identity** is `kind:subject`, for example `extender.plugin-incompatible:file:data/skse/plugins/example.dll`. It must not depend on the load order, the machine or the language. Never put a full FormID into a subject (its first byte is the load-order slot); use the plugin's file name and the record's local number.
- **Arguments** (`args`) fill the placeholders of the message. Every finding must carry exactly the arguments its kind declares; a scan test checks it.
- **Provider**, the mod the subject comes from, if the manager knows; **actions**, what can be done about it (empty if Mod Mallet can only describe it); **previews**, files worth looking at.

`mallet-messages` renders a finding from Fluent catalogs, `locales/<lang>/findings.ftl`, English the source, German so far. Each kind needs a title, `.explanation`, `.remedy`, `.summary` and `.headline` in every language; a test fails otherwise and `cargo xtask ci` runs it. Only `.summary` and `.headline` may use the arguments. Texts of the app's own controls live in the frontend; `locales/*/ui.ftl` holds the words of actions, tools and shared reports that Rust renders.

### Where knowledge comes from

Mod Mallet judges from these sources, in this order of trust (ADR 0008):

1. **The mod's own content**: file paths, record types in its plugins, DLLs, the installer description. A mod that ships `textures/landscape/grass` changes grass, whatever its page says.
2. **The mod manager's metadata**: which mod owns which file, version, category, source, the installer choices.
3. **Community-maintained data**, first of all the LOOT masterlist.
4. **Mod Mallet's own rules**, as code or data that can be reviewed.
5. **Language models**: not used. The rule that their output could only ever be a *hint* and that no feature depends on them still stands.

This makes a scan work offline and without an account, and makes it reproducible. Nothing is sent anywhere ([ADR 0014](../adr/0014-offline-and-private.md)).

#### The mod manager as a source

Analyses ask a `ModSource` (`crates/mallet-core/src/mods.rs`): `provider_of(path)` (which mod brought this file), `staged_files(mod)` (every file the manager keeps for a mod, deployed or not; default `None`) and `switched_off_with(path)` (the switched-off mods that bring a file at this path; default none). Vortex (`mallet-source-vortex`) and Mod Organizer 2 (`mallet-source-mo2`) implement all three; see [mod managers and actions](mod-managers-and-actions.md). The rest of this section describes Vortex.

- **Deployment manifest.** Names the winner of every deployed file and the staging folder (`stagingPath`).
- **Vortex's state.** Installed mods, their versions, installer choices and archives. Two files can hold it: Vortex's own backup, which Vortex writes about once an hour, and the Mod Mallet link's copy (`vortex-bridge\state\<game>.json`), which the extension rewrites within a second of a change, in the same shape (ADR 0021). A scan reads **the newer of the two by modification time** (`StateSources::newer_live`) and the report's places name the one it read (role `manager-state`). If the link's file cannot be parsed, the backup is read. A state file named explicitly (`--manager-state`) is read as it is and the link's file is not looked for. The scan never asks the link for anything.
- **Staging folders** (ADR 0049). So that "mostly overridden" can see the common case of two mods bringing the same loose file, the engine lists every deployed mod's folder in the staging folder (`crates/mallet-engine/src/staging.rs`). Only folder listings are read, never a file. A listing is cached under the folder's modification time, which Vortex changes when it installs the mod again. A file changed by hand deep inside a mod's folder is seen only after the cache is cleared or the mod is reinstalled. The staging folder is a place of its own on the places page: found as "named in Vortex's list of deployed files" (`origin: manager`), shown without a path until the user has agreed, or named with `--staging-dir`.
- **Switched-off mods** (ADR 0056). The folders of mods that are installed but not enabled in the profile are listed too, in the same way and cache, but kept apart (`with_switched_off_files`): their files do not reach the game, so the suggestions about whole mods do not count them. They are used for one thing: telling where a missing texture is.

#### LOOT's masterlist, evaluated by libloot

`mallet-knowledge` (`crates/mallet-knowledge/src/lib.rs`) reads the masterlist with `libloot` and evaluates every rule's condition (`active("x.esp")`, `file(…)`, `checksum(…)`, `version(…)`) against the game as it is, so that only rules that apply reach the analysis (`KnowledgeFacts`). It only reads: files are looked up, checksums computed.

- **The list is not downloaded.** Mod Mallet reads the most recently modified of Vortex's copy (`%APPDATA%\Vortex\<game>\masterlist\masterlist.yaml`) and LOOT's (`%LOCALAPPDATA%\LOOT\games\<folder>\masterlist.yaml`, `standard_places`, `find_masterlist`). It is found automatically only if Vortex's state is found automatically too; whoever names the state wants exactly the files they named (`planned_masterlist`). No masterlist, no LOOT checks, and the scan says nothing about it except in its places.
- **Games.** Every game Mod Mallet knows has a LOOT type; Enderal is read as Skyrim Special Edition from a folder of its own; Oblivion Remastered is handed the installation's top folder, from which libloot finds the old game's data itself (ADR 0065, 0092). The load-order list must be named `Plugins.txt` for the library; Mod Organizer's profiles say `plugins.txt`, so where that matters a renamed copy is read in a temporary folder (`ListCopy`) and removed again.
- **What the analysis (`mallet-analysis::knowledge`) decides**, per active plugin:
  - a required file that is missing, or a required plugin that is not active → `plugins.requirement-missing` (warning, likely);
  - an incompatible file that is there, or an incompatible plugin that is active → `plugins.incompatible` (warning, likely), one finding per pair; both sides' mods are offered for switching off;
  - a version known to delete references or navigation meshes → `plugins.needs-cleaning` (warning); one with nothing but unchanged copies of records → `plugins.identical-records` (note). Both name the cleaning utility from the list. The game's own plugins, the Creation Club content in `Skyrim.ccc` / `Fallout4.ccc`, and the files of `Game::official_plugins` are never reported for cleaning (updates replace them, and whether to clean them is disputed); their requirements are still checked;
  - LOOT's own messages, quoted in English as plain text (emphasis dropped, a link becomes its text with the address in brackets): `plugins.loot-warning` (warning) for its errors and warnings, `plugins.loot-note` (note) for the rest, both *hints*, one finding per plugin and level (ADR 0035). The kind's own text says that what follows is LOOT's.
  - General messages of the masterlist that name active plugins in their condition (`knowledge.general`) are not findings of their own; they appear as "LOOT says" lines (at most three) under the suggestion about a mod that collides widely. General messages about versions become `versions.loot-warning` (see the versions book).
- **Not used:** tags, groups and load-after rules (sorting stays with the mod manager).
- A rule that cannot be evaluated is left out and logged, not reported.

#### Installers, through 7-Zip

A mod's installer description (`fomod/ModuleConfig.xml`) lies inside the archive the mod was installed from. Mod Mallet reads it by running a 7-Zip that is already on the machine (`mallet-unpack`, ADR 0019). It never unpacks to disk: `7z l -slt` for the listing, then `7z e -so` to write one file to standard output; the archive's path comes after `--` so that a name cannot be taken for an option.

- **Where 7-Zip is looked for**, in a fixed list (`Unpacker::locate`, nothing is searched on the disk): the 7-Zip Vortex ships (`…\Vortex\resources\app.asar.unpacked\node_modules\7z-bin\win32\7z.exe` under `ProgramFiles`, `ProgramW6432` and `%LOCALAPPDATA%\Programs`), `7-Zip\7z.exe` in the program folders, then `7z`, `7zz`, `7za` on `PATH`. The user can name another. The place used is listed in the report. Zip, 7z and rar are all covered this way, which is why no archive library (and no rar library with an unsuitable licence) is needed.
- **Which mods.** Only mods that are enabled, went through an installer (have installer choices saved), are deployed, and have an archive name in the manager's state. The archive is looked for in the downloads folder (taken from the manager's state, or named by the user).
- **How many at a time.** Up to six workers (`MAX_WORKERS`), fewer on a small machine; more only makes them compete for the disk. A worker that panics contributes nothing.
- **What the options install.** From the same look into the archive the scan keeps the paths of its plugins below the installer's own folder (the one that holds `fomod`), and from the description the files and folders each option installs and the files the installer puts in by itself under a condition (`conditionalFileInstalls`). A folder's plugins are taken from the archive's listing; only plugins that land at the top of `Data` count. This says which option put which plugin in (`LoadedPlugin::option` in the report).
- **Caching.** The text is kept under the archive's size and modification time, and an empty entry records "no installer". An archive is opened again only when it changed. A setup with about forty installers needs around fifteen seconds the first time and about one second later (ADR 0019, measured on the reference setup).
- **Without a 7-Zip** the checks that need archives do not run and the places list says that no unpacker was found. Everything else works. Tests that need a real 7-Zip are skipped where there is none.

### The checks, by kind

The kinds below belong to this book. Severity and confidence are fixed per kind; "note" is severity `info`.

| Kind | Sev. | Conf. | What it says | Based on |
|---|---|---|---|---|
| `setup.file-unreadable` | warning | certain | A file of the setup could not be read. Makes a scan never look more complete than it was. | the reader's error |
| `setup.load-order-unknown` | warning | certain | The load order could not be read; the rest still runs. | load-order library error |
| `extender.plugin-incompatible` | error | certain | The script extender switched a plugin off for this game version. | the extender's log |
| `extender.plugin-not-loaded` | error | certain | A plugin was not loaded for another reason, quoted from the log. | the extender's log |
| `extender.plugin-no-version-data` | note | certain | A DLL in the plugin folder is not a plugin. | the extender's log |
| `plugins.master-missing` | error | certain | An active plugin builds on a plugin that is not installed; the game would close while starting. A master that is installed but switched off is left to the mod manager. Offers the way out that fits the plugin first (below). | masters in plugin headers; the data folder; installers; the mod manager |
| `plugins.generated-outdated` | warning | likely | A plugin generated from the load order (DynDOLOD, `Occlusion.esp`, Synthesis, Mator Smash, Wrye Bash's `Bashed Patch, N.esp`) lists its masters in an order that no longer matches the load order: the tool must run again. Only these file names are looked at. | masters order |
| `plugins.requirement-missing`, `plugins.incompatible`, `plugins.needs-cleaning`, `plugins.identical-records`, `plugins.loot-warning`, `plugins.loot-note` | see above | | LOOT's rules and messages | masterlist |
| `installer.options-now-recommended` | warning | likely | A mod's installer would now tick options that were not installed. | installer description, choices, the current setup |
| `installer.options-no-longer-fit` | warning | likely | Options chosen in a mod's installer no longer fit: made for a plugin that is no longer active, or they put in a plugin whose master is gone. | installer description and archive listing, choices, the current setup |
| `npcs.face-mismatch` | warning | likely | The face mesh comes from one mod and the winning character record from another that describes other head parts: the "dark face" bug. Shown with the face textures. | facegen files, character records, who wins |
| `meshes.made-for-other-game` | note | hint | Meshes of a mod were made for another game or edition; skinned ones crash the game when shown. | NIF headers |
| `meshes.texture-missing` | warning | hint | A mod's meshes name textures the game does not have. | see below |
| `meshes.retexture-bypassed` | warning | likely | A loose mesh replaces an archive's mesh and no longer uses a texture that a retexture mod provides. | textures both meshes name |
| `assets.loose-over-archive`, `assets.archive-over-archive` | note | certain | Loose files, or one archive, cover files in another mod's archive; maybe intended. | the order the game loads in |
| `plugins.switched-off-but-loaded`, `plugins.switched-off-left-behind` | warning / note | certain | A mod switched off in the manager is still in the game, and what a switched-off mod left behind in the data folder. | manager state against the data folder |
| `plugins.stray-in-data` | note | likely | A plugin the game loads that no mod manager deployed and that does not come with the game (an old copy of a mod, put there by hand). | manager's list against the active plugins; `Facts::game_plugins` |
| `plugins.game-rewrote-load-order` | warning | likely | The game switched plugins off at its last start. | see below |

`extender.*` and `plugins.master-missing` have not changed since the first rounds. The extender's log describes the *last start* of the game, so a plugin it names that is no longer in the game is dropped (`without_removed_plugins`) and a plugin the version checks have read themselves is not repeated from the log.

#### Installer options ticked now (`installer.options-now-recommended`)

`mallet_analysis::installer` replays the installer's own rules against the current setup. An option is reported when all of this holds:

1. it was not chosen;
2. the first rule of the installer that applies marks it *recommended* or *required*, and that rule looks at an installed file (`Condition::File`); options recommended to everyone are left alone: not choosing those was the user's decision;
3. its step is shown, given the flags set by the chosen options;
4. its group allows adding it without replacing a choice: groups of the kinds *exactly one*, *at most one* and *all* are skipped.

A file counts as installed if it is a loose file the game sees; a plugin is "active" if it is in the load order. An unknown condition counts as true. The finding names the first five options as `step › group › option`, with the page they are on, and offers one action, `ReinstallMod` with `tick`: step, group, option, position in the group, page and page count. The link adds these options to the choices Vortex saved with the mod (the `installerChoices` attribute), so that Vortex's own installer opens with them ticked; if the install is cancelled or fails, the previous choices are put back (ADR 0034, extension 0.6.0; the protocol stays at version 1 because the field is optional). Without saved FOMOD choices nothing is ticked in advance: a preset of a few options would replace the installer's defaults.

#### What a removed mod leaves behind (`installer.options-no-longer-fit`, `plugins.master-missing`)

When a mod is removed or switched off, the patches made for it stay: plugins that name its plugin as a master, and options of other mods' installers chosen for it. `mallet_analysis::removal` works this out once per scan (`Context::removal`, ADR 0113):

- **Missing masters**: every master an active plugin names that is not active, with whether its file is still in `Data`, the switched-off mods that have it (`ModSource::switched_off_with`), the page LOOT names for it (`KnowledgeFacts::absent`: the plugin's `url` in the masterlist, a Nexus Mods page first) and the plugins that need it. The report carries them as `missingMasters`, with the mod's own page where the mod manager knows it.
- **Options that no longer fit**, per installer of an enabled, deployed mod. A chosen option on a page that is shown no longer fits when (a) the installer would no longer recommend it, and its recommending rules want a plugin active that is not (or the rule that applies now greys it out because a plugin is missing): only plugins count, not other files; or (b) it installs a plugin that is active and has a master that is not. Groups of the kind *all* are left alone. Where a group of the kind *exactly one* or *at least one* would be left empty, the option the installer recommends now is ticked in its place, else the first it does not grey out; with none, the option stays. Options on pages that only the left-out options showed go too. Files the installer put in by itself count when their condition no longer holds once the options are left out and they install a plugin that loses its master.
- **`installer.options-no-longer-fit`** names the options (`step › group › option`), the plugins they were made for (`needs`), the plugins they put in that lost their master (`plugins`) and what went (`gone`: the mod that has a lost master, else a switched-off mod that has a plugin the options were made for, else nothing). It offers one action, `ReinstallMod` with `untick` (and `tick` where a group needs another option): the link takes the options out of the choices Vortex saved, so its installer opens with them unticked and every other choice kept (extension 0.10.0).
- **`plugins.master-missing`** offers, first, the way out that fits the plugin (`wayOut`, the mod it acts on in `wayOutMod`): `reinstall` when the plugin came from an option of its mod's installer that no longer fits (the same `ReinstallMod` as above); `patch-mod` when every active plugin of its mod (those the mod manager keeps for it, else those credited to it) loses a master or builds on one that does, so the mod is only patches for what went (`DisableMod`); otherwise `plugin` (`DisablePlugins` for the plugin and what builds on it, through Vortex's plugin list). Then `EnableMod` for each switched-off mod that has a missing master, and last `DisableMod` for the plugin's whole mod. The arguments also carry the options (`options`), the mods that have the missing masters (`masterMods`), LOOT's page (`masterPage`) and `gone`.

#### Missing textures (`meshes.texture-missing`)

For every mesh the game actually uses (a loose mesh, or one in an archive that no loose file or later archive covers), the texture paths it names are checked against everything the game provides: loose files and archives (`AssetIndex`). Findings are per mod, since the meshes of one mod usually miss the same thing for the same reason. A finding keeps up to 500 textures with the meshes that name them (`list`), counts the textures a switched-off mod brings (`offCount`), names those mods (`offMods`) and offers `EnableMod` for up to three of them, the one that brings the most first. The kind stays a *hint*; the window lists a finding that offers to switch a mod on among the clicks for the mod manager and everything else under checks (`arrange.ts`). What the finding cannot tell: whether any plugin uses the meshes at all, and whether the textures are an installer option that was not ticked.

#### When the game rewrites the load order (`plugins.game-rewrote-load-order`)

When the game starts and finds a plugin it cannot load, it switches it off and writes `Plugins.txt` itself, with a header of its own; Vortex then warns that another program changed the load order, and people suspect Mod Mallet (ADR 0089). Mod Mallet answers why.

- **Who wrote the list** is read from its header comment (`plugin_list::writer_of`): "generated by Vortex", the game's own ("this file is used by … to keep track of …"), or anything else, which is left alone. Only games whose list marks active plugins with `*` are read this way: Skyrim Special Edition, Skyrim VR, Enderal Special Edition, Fallout 4 and Fallout 4 VR (`uses_asterisks`).
- **What the game switched off.** A plugin counts if the game wrote the list, it is listed unticked and not among the active ones, it is not one of the game's own, and either it stands in the block of unticked plugins at the top (where the game puts them) or the game could not load it anyway (missing file, not a plugin, missing master). If Vortex's `loadorder.txt` is there, only plugins it lists count, in its order; a plugin Vortex never had does not count.
- **Why**, from the files, in this order: file not in the Data folder; file does not read as a plugin; masters not among the plugins the game loads (each with whether its file is there and the switched-off mod that has it); otherwise too many (more than 254 full or 4,096 light plugins are on); else unknown.
- **The finding** is one for the whole setup: game, plugins, the shared cause (or "mixed"), the missing masters, the mods that have them. With Vortex it offers `EnableMod` for each switched-off mod that has a missing master and `DisablePlugins` for the plugins, so that Vortex's list agrees with the game's; both on the user's click only. Without Vortex there is no action and the text says what to do by hand.
- **Only reads.** `Plugins.txt` and `loadorder.txt` are never written; the mod manager settles the list. The text is read as UTF-8, else Windows-1252.

#### Textures shown as pictures

A finding can name files worth looking at (`Finding::previews`): face textures of a few of the characters, a few textures a mod replaces, the textures of a replaced mesh and of the replacing one. The window shows every version of such a file that the setup has, side by side, from the archives in the order the game loads them and the loose file, with the mod each comes from, and marks the one the game uses (`file_preview`, `Preview.tsx`). Nothing is rendered, lit or put on a mesh; the picture is the largest mipmap level that fits 256 pixels. The decoder reads BC1, BC2, BC3 and BC7; any other format shows "no picture". Files are read from the user's installation only when a finding is opened and are never stored or sent anywhere. Face textures show colour and markings, not the shape of a face.

## What the user sees

- **The places page** (first start, and in the settings). Before anything is read, Mod Mallet shows every place a scan reads and how each was found (`planned_locations`): the game folder, the plugin list, the script extender's log, the mod manager's files (deployment manifest, staging folder, saved state, downloads), the masterlist and the unpacker, each with "given", "registry", "standard", "Steam", "GOG", "named by the manager" or "named in the manager's settings". The user agrees, types or pastes another path, or picks one; a field left as suggested stays "found by its rule" and only changes are remembered. No mod, plugin or game file is read before the user has agreed (ADR 0018); finding the places (registry, Steam libraries), the toolbox and the cached report come before, see [The app around it](app-shell.md). The manager picker on this page is described in the mod-manager book.
- **While scanning**: the step (step 7 is called "Checking your setup", since it runs every analysis), a bar by the step's own counts, and "Step n of 8". The first scan of a game shows this on the loading screen.
- **When it is done**: the findings, in the app's own order of work: [overview and next up](overview-and-tasks.md). Each finding has a headline for lists, a summary (what exactly is wrong in this setup), an explanation (what the problem is and why it matters), a remedy, and its severity and confidence in words (`RenderedFinding`). Findings the user set aside stay in the report and are shown apart.
- **Re-checks after changes** (ADR 0120): see "A changed setup is read again" above. In short: the app looks every 5 seconds, waits until the change has been quiet for 5 seconds, and reads again only what the change touches.
- **On the command line**: `mallet scan`, `mallet report`, `mallet explain <kind>`, `mallet kinds`, and `mallet vortex status` / `install-extension` / `reinstall` for the link (see [Mod managers and actions](mod-managers-and-actions.md)), with `--game`, the places as options (`--game-dir`, `--staging-dir`, `--unpacker`, `--masterlist`, `--manager-state`, `--no-cache`), `--lang`, `--verbose` (events on standard error) and `--share`. See [the command line](../reference/cli.md).
- **Logs.** The desktop app writes the engine's events to `%LOCALAPPDATA%\mod-mallet\logs\mod-mallet.log`; see [logs](../reference/logs.md).

## Rules and limits

- **A scan only reads** (ADR 0005). It changes nothing in the game directory, in a mod, or in the mod manager's data; `scanning_changes_nothing_in_the_game_directory` (`crates/mallet-engine/tests/scan.rs`) compares the game directory before and after. Original mod files are never modified by any feature. Changes go through the tool that owns the thing changed, as an action the user starts. The only things written are Mod Mallet's own: the cache, the settings, logs, its patch plugins, and, on request, its Vortex extension in its own folder.
- **Mod files are untrusted input** (ADR 0013). Code that reads external data never panics: `unwrap`, `expect`, `panic!`, indexing, `todo!`, `unimplemented!` and `dbg!` are denied for the whole workspace (`Cargo.toml`, `[workspace.lints.clippy]`), `unsafe` is denied (`deny`, not `forbid`, so one reviewed exception stays possible; none exists). Every parser has a property test (`proptest`) that feeds it arbitrary bytes. Sizes and counts read from a file are checked before memory is allocated for them (for example crash reports of at most 16 MB, programs of at most 512 MB).
- **Run only what is listed.** The only program Mod Mallet starts for reading is a 7-Zip at one of the listed places or one the user named. It also uses `tasklist` and `taskkill` for Vortex (toolbox book).
- **Findings carry no prose.** One-off wording is impossible by design; free-form detail has to be an argument. LOOT's messages are the one place where English prose from outside is quoted.
- **Identities must not depend on the load order.** No FormID in a subject.
- **Confidence belongs to the kind.** `meshes.texture-missing` stays a hint even when a switched-off mod brings the textures; the difference shows in the window's order of tasks, not in the kind (ADR 0056).
- **Test data is synthetic** (ADR 0017): no game or mod file in the repository.
- **Names on disk are matched whatever their case** (`crates/mallet-game-bethesda/src/locate.rs`). Windows ignores how a folder is spelt; Linux does not, and installers write `Data`, `SKSE`, `Plugins` in any case. `on_disk` takes, for each folder, the entry spelt exactly as asked, else the first in byte order of those that differ only in case, so the choice is the same on every run whatever order the folder lists its names in. The game's data folder is found once that way (`locate::data_dir`) by every reader: plugins, archives, loose files, the patch in the game, other files and switched-off plugins. The script extender's plugin folder can exist in two spellings side by side (`SKSE/Plugins` from the extender, `skse/plugins` from a mod); `every_spelling` lists both, and versions, the extender's log and the toolbox read every one. The decisions are made on the names a folder lists, so the tests run them on made-up case-sensitive listings on Windows too. Vortex's deployment manifest is still looked for below `Data` as written, because Vortex runs on Windows only.
- **What is deliberately not done:** no language model; no download of the masterlist; no use of LOOT's tags, groups or load-after rules; no listing of dirty game plugins; no writing of `Plugins.txt`.

## Not tried yet, and open

- **A re-check is not a scan** (ADR 0120). It builds on the facts of the last scan of this run: what a file of the same name now holds (a mesh a duel decided on) and the paths near newly hidden objects are read at the next full scan or at the Scan button. A load order that names other plugins or in another order, a new archive, and a mod installed or removed are full scans; making those targeted needs `read_setup_in` split into stages. The *manager* and *plugins* parts run every analysis again over all facts, not only the findings of the affected mods. The engine keeps the last scan's facts in memory while the program runs.
- **Vortex's deployments are only known from extension 0.13.0** (0.13.1 also ends the flag when a deployment Mod Mallet asked for fails). With an older extension the five seconds of quiet are all that holds a re-check back, and a deployment of two to three minutes can be read in the middle. The announcement of an own action is not told apart from a mod the user installs by hand in the same few minutes: a mod without a plugin installed then is read as the manager part.
- **Re-checks have not run on the reference setup** with a real Vortex; the logic and the engine are tested on made-up setups. Nothing of 0.5.0 to 0.7.0 was tried in the game yet.

- **Unticking installer options in advance (ADR 0113) has never run in a real Vortex**, like ticking them. Measured read-only on the reference setup after Open Cities Skyrim, Immersive Citizens and Immersive College of Winterhold were switched off: no active plugin still needed Open Cities (the mods that brought patches for it were themselves switched off); the College left two patches without their master, both from installer options, so both get "reinstall without the option" first (Legacy of the Dragonborn Patches, Lux Orbis - Patch Hub, the latter also leaving out a patch for JK's Sky Haven Forge, which is not active). Lux, Lux Via and Stendarr Rising have options for plugins of mods that are switched off (Immersive Citizens; No Snow Under the Roof): each a reinstall, grouped under the mod that went. Three groups in all; no plugin is to be switched off.
- An option chosen on purpose for a mod the user means to install later is reported as no longer fitting.

- **Pre-ticked installer options (ADR 0034) have never run in a real Vortex.** The extension's side is tested. How Vortex's FOMOD engine matches a preset (by title or by position) is not documented; both are sent. If a mod's installer orders its options differently from the way Mod Mallet reads them, a wrong option could be ticked; the user still sees every page before anything is installed.
- **Mod Organizer 2 has never run on a real instance.** Both the scan and the staging question are tested against made-up instances.
- **LOOT's masterlist licence** has not been checked, and the LOOT team has not been contacted before a release. The masterlist itself is never fetched by Mod Mallet; with neither Vortex nor LOOT on the machine the rules are skipped, and updating it from Mod Mallet would have to be an explicit, visible action ([ADR 0014](../adr/0014-offline-and-private.md)).
- **Oblivion Remastered's LOOT check** ran against a masterlist written for the check; no real one is on the reference machine.
- **`meshes.texture-missing` cannot tell** whether a plugin uses the meshes at all, or whether the textures are an installer option that was not ticked.
- **Previews read the Vortex manifest only** (`preview::deployment`), so with Mod Organizer a version of a texture is shown without the mod it came from.
- **The Linux job in CI** was green for the first time on 2026-11-28; case-sensitive paths (`locate::on_disk`, `every_spelling`, `ListCopy`) are covered by it and by tests on made-up listings, not by a Linux user. A game folder with two spellings of `Data` side by side has never been seen; the one spelt `Data` is read and the other is ignored.

## How it came to be

- **2026-11-15** — A scan is a pipeline with I/O at the edges ([0004](../adr/0004-pipeline.md)); it only reads and every change is a reversible action ([0005](../adr/0005-read-only-and-reversible.md)); the store is a cache that is emptied, not migrated ([0006](../adr/0006-store-is-a-cache.md)); findings have kinds, a fixed confidence and a load-order-free identity ([0007](../adr/0007-findings.md)); knowledge comes from the setup first, a model never ([0008](../adr/0008-knowledge-sources.md)); mod files are untrusted ([0013](../adr/0013-untrusted-input.md)); archives are read with the 7-Zip Vortex ships, because rar could not be read by a licence-compatible library ([0019](../adr/0019-archives-through-7zip.md)).
- **2026-11-15** — The Vortex backup is an hour old, so a user who ticked the missing patches was told they were still missing: the link now writes the state itself and a scan reads the newer file ([0021](../adr/0021-state-from-the-link.md)). Verified on a real Vortex that evening.
- **2026-11-16** — Textures are shown as flat pictures ([0028](../adr/0028-pictures-of-textures.md)). LOOT's masterlist is read with libloot, not with a reader of our own ([0030](../adr/0030-rules-from-the-loot-masterlist.md)); its messages were first left out, then quoted ([0035](../adr/0035-loots-messages-are-quoted.md)). Missing installer options are ticked in advance, after the first real reinstall left a hidden option unticked twice ([0034](../adr/0034-installer-options-ticked-in-advance.md)).
- **2026-11-18** — Staging folders give the files every mod brings, deployed or not ([0049](../adr/0049-the-files-every-mod-brings.md)).
- **2026-11-19** — The folders of switched-off mods are listed too, so that a missing texture can name the mod that has it and offer to switch it on ([0056](../adr/0056-missing-textures-found-in-switched-off-mods.md)).
- **2026-11-28** — What a removed mod leaves behind: chosen installer options that no longer fit are reported and left out by a reinstall that unticks them, and a missing master offers the way out that fits its plugin first, not "disable the whole mod" ([0113](../adr/0113-what-a-removed-mod-leaves-behind.md)).
- **2026-11-29** — On a system that minds case the data folder is no longer assumed to be `Data`, a folder spelt two ways is chosen the same way on every run (the exact spelling first), and the extender's plugins are read in every spelling of their folder.
- **2026-11-25** — The game's rewrite of `Plugins.txt` is explained, after Vortex blamed another program for the game's own change ([0089](../adr/0089-when-the-game-rewrites-the-load-order.md)).
- **2026-12-16** — a mod's folder is listed again when a file was added or removed deep inside it (the cache key counts the entries of the first four folder levels and takes the latest time of those folders, `staged-files-2`; a change below that is seen only when a folder above it changes too, as a mod manager's reinstall does, because a full walk cost as much as the listing it was to save); without a deployment manifest the mods of Vortex's state are still listed.

- **2026-12-16** — Follow-up: the extension (0.13.0) says when Vortex deploys; the state is watched from the file a scan reads; announcements end with their action; a changed plugin list or masterlist is a *plugins* part when the same plugins are active in the same order ([0120](../adr/0120-a-changed-setup-is-read-again-in-parts.md)).
- **2026-12-16** — A changed setup is read again in parts, once it is quiet: content fingerprints for Vortex's state, own actions announce their changes, targeted re-checks of the patches and the manager's part on the last scan's facts, the full check of broken places kept in the cache ([0120](../adr/0120-a-changed-setup-is-read-again-in-parts.md)).
- **2026-12-17** — Audit fixes: a manager re-check scans in full when the loose files or archives are not those of the kept facts; the extender's log is read again with the manager part instead of a full scan; the watcher's baseline is the look from before the check, and is not taken after a failed one; an announcement is not used up by the first decision.

- **2026-12-17** — Brought up to date with 0.7.x: 52 kinds in the catalog, the name of step 7 as the window shows it, no Tasks page, the audit fixes of the re-check as they are in the code.
- **2026-12-17**: books checked against the code after 0.7.1: cache namespaces and the `mallet vortex` commands completed; what is read before the user agrees said exactly.
- **2026-12-18**: the readers of untrusted files (plugins, both archive kinds, meshes, navigation meshes, textures, scripts, string tables, installers, Steam key-values) get fuzz targets in `fuzz/` and `cargo xtask fuzz-smoke` (20,000 damaged and random inputs per reader, part of `cargo xtask ci`); no reader panicked or hung, in 20,000 inputs each nor in 600,000 each with two other seeds.
- **2026-12-18** (W9): a weekly Linux workflow runs every fuzz target for 60 seconds with nightly Rust (ADR 0013); `cargo deny` also checks `fuzz/Cargo.toml`, with the license NCSA of libFuzzer's runtime allowed.
- **2026-12-18** (scan speed): a scan takes 35.5 s instead of 74.6 s on the reference setup: the string table of a localized plugin is read once and found by an index of archive paths, the pairs of mods that duplicate each other are worked out once, and `mimalloc` is the allocator of the two shells ([0125](../adr/0125-mimalloc-is-the-allocator-of-the-shells.md)); the terrain of a world no longer depends on the order of a hash map.
- **2026-12-18** (scan speed 2): the analyses run side by side on all cores (`Context` is `Send + Sync`, `ModSource: Send + Sync`), the plugins are read once for the three readings of paths in the models step (on several threads, taken in in order) and the plans of that step are worked out side by side; a scan of the reference setup takes 31.9 s instead of 54.0 s in one loaded session (old and new binaries alternating), the report is byte for byte the same.
- **2026-12-20**: the cache's finding table no longer requires a unique id (store `SCHEMA_VERSION` 4, so an older cache is emptied once), and a failed `COMMIT` of a batch is rolled back.
- **2026-12-20** (analyses read what they cannot tell as unknown): an installer rule that could not be read no longer counts as true when the first rule that applies is looked for (an option is not offered or called unfit on its word); a plugin nobody manages is no longer taken for the game's own when face meshes are compared (needs the game's plugin list and a manager that deployed some plugin); meshes of no known mod are one finding about the setup instead of one named after their first file; an installer group that needs an option but has none to choose instead is reported without a reinstall that could not work; a mod that names a map marker the game left unnamed counts as changing it; a master that is installed but inactive no longer counts its plugins as stranded; archives of a stray plugin are those named exactly like it or "name - part"; two spellings of a crashing DLL are one finding; two objects without any room are never a clear decision; a record's plugin is lower-cased when read back from JSON.

### Where the decision records no longer hold

- ADR 0006 says decisions go into "a separate, human-readable, versioned file that is migrated with care". The file is `settings.json`, readable, with one section per game ([0036](../adr/0036-one-adapter-for-the-bethesda-family.md)); it has **no version number** and relies on serde defaults, and the one migration (a file from before the per-game layout is read as Skyrim Special Edition's) is decided by the shape of the file.
- ADR 0004 says facts will move into the store when ingest becomes expensive. They have not: the store caches per-file texts (see above) and the last report, not facts.
- ADR 0013 asks for fuzzing targets for binary parsers, run on Linux in CI. There are property tests everywhere and, since 2026-12-18, fuzz targets in `fuzz/` (nightly Rust) and `cargo xtask fuzz-smoke`, which runs in `cargo xtask ci` on stable Rust ([Fuzzing the readers](../contributing/fuzzing.md)); the workflow `.github/workflows/fuzz.yml` builds every target on Linux and runs each for 60 seconds, every Monday and on request (not on every push). It has not run on GitHub yet, and the fuzzer itself could not be run on the developer machine (no AddressSanitizer runtime), so no long run has been done.
- ADR 0007's table does not mention severity. Severity (`error`, `warning`, `info`/note) is the second fixed property of a kind; the catalogue shows both.
- ADR 0030 says LOOT-based findings are *likely*. `plugins.requirement-missing` and `plugins.incompatible` are; `plugins.needs-cleaning` and `plugins.identical-records` are *certain* (the checksum matches a known dirty version); the two quoted-message kinds are hints.
- ADR 0049 describes the staging question for Vortex only. Mod Organizer 2 answers `staged_files` and `switched_off_with` as well.
- ADR 0028 names BC1, BC3 and BC7; the decoder reads BC2 as well. Its "3D stays a decision of its own" was overtaken by the 3D views ([0029](../adr/0029-duels-and-a-3d-view-of-single-things.md) and later).
- ADR 0026 and the `extender` findings: see the versions book.
