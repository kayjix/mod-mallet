# Games

Scope: The Bethesda family through one adapter, settings per game, what works for which game and why, Oblivion Remastered's two worlds, and what Morrowind would take.

Decisions this book replaces as the place to read: [0010](../adr/0010-games.md), [0036](../adr/0036-one-adapter-for-the-bethesda-family.md), [0065](../adr/0065-oblivion-remastered.md), [0078](../adr/0078-other-games-closer-to-skyrim.md), [0092](../adr/0092-closing-gaps-in-the-games-matrix.md).

The detailed matrix of *what works for which game*, with the numbers measured on the reference machine and the reason for every gap, stays in [What works for which game](../product/games.md). This book says how the games are wired in and where to change it; it does not copy the matrix. When a feature starts or stops working for a game, change the matrix in the same commit.

## What it is for

People who mod Skyrim often mod Fallout 4, New Vegas, Oblivion or Enderal as well, and their problems are the same ones: plugins and masters, files that cover each other, objects two mods place in the same spot. Mod Mallet reads all these games with the same code and tells the user, per game, what it can and cannot do. It does not guess: what is not known for a game is left out, and the window says so in a sentence.

## How it works now

### One adapter, one table

`mallet-game-bethesda` reads every game of the family (ADR 0036; it was `mallet-game-skyrimse` and one crate per game was foreseen by [0010](../adr/0010-games.md)). The games share their file formats (plugins of records in groups, `.bsa` and `.ba2` archives, NIF meshes) and most of what their records mean (placed objects, cells, worldspaces, land, map markers). What differs is data, collected in one place: `Game` in `crates/mallet-game-bethesda/src/game.rs`, an enum with one entry per game and `const fn` accessors. Code elsewhere asks the table instead of naming a game. A trait per game was rejected: the differences are data, not behaviour; a trait can come when a game needs code of its own.

`mallet-core` and `mallet-analysis` contain no game-specific code. Core vocabulary is general ("script extender", not "SKSE"). A concept moved into the game-neutral core when a second adapter needed it, not before ([0010](../adr/0010-games.md)).

The ten games, their identifiers (the ones Vortex and LOOT use; `Game::from_id` ignores case) and the facts that decide how they are read:

| Game | Identifier | Family | Program | Archives | Script extender |
|---|---|---|---|---|---|
| Skyrim Special Edition (also the Anniversary Edition) | `skyrimse` | Skyrim | `SkyrimSE.exe` | `.bsa`, named after plugins | SKSE64 |
| Skyrim VR | `skyrimvr` | Skyrim | `SkyrimVR.exe` | `.bsa` | SKSEVR |
| Skyrim (2011) | `skyrim` | Skyrim | `TESV.exe` | `.bsa` | SKSE |
| Enderal Special Edition | `enderalspecialedition` | Skyrim | `SkyrimSE.exe` + `Enderal Launcher.exe` | `.bsa` | SKSE64 |
| Fallout 4 | `fallout4` | Fallout 4 | `Fallout4.exe` | `.ba2`, `<plugin> - <name>.ba2` | F4SE |
| Fallout 4 VR | `fallout4vr` | Fallout 4 | `Fallout4VR.exe` | `.ba2` | F4SEVR |
| Fallout: New Vegas | `falloutnv` | Fallout 3 | `FalloutNV.exe` | `.bsa`, by name prefix | xNVSE (log in the game folder) |
| Fallout 3 | `fallout3` | Fallout 3 | `Fallout3.exe` | `.bsa` | FOSE (log in the game folder) |
| Oblivion | `oblivion` | Oblivion | `Oblivion.exe` | `.bsa` (version 103), by name prefix | OBSE (log in the game folder) |
| Oblivion Remastered | `oblivionremastered` | Oblivion | `OblivionRemastered.exe` | `.bsa` | OBSE64, beside the Unreal program |

`Game::ALL` is the order the games are offered in. Each entry also says: the folder below `Documents/My Games`, the Steam folder names, GOG's ids, the key below `HKLM\SOFTWARE\Bethesda Softworks` (none for Enderal), the Nexus Mods domain, the game's own plugins (`official_plugins`, lower case; changes to them do not last, the game's updates replace them; the window's own shorter list, `game-plugins.ts`, holds only Skyrim's plugins and Creation Club files, so for the other games' DLCs it counts them as mods' where it has no game at hand), the Creation Club list (`Skyrim.ccc`, `Fallout4.ccc`), the prefixes of the game's own archives and the ones that load last, the script extender's loader, plugin folder, log and `versioned_library` prefix, the Address Library, the editor Bethesda released, the identifier for the load-order library, and whether the game is a 64-bit program.

What *differs in format* is handled in the formats crate, detected from the file: `.ba2` archives (Fallout 4) and plugins with 20-byte record headers (Oblivion) instead of 24. Oblivion's meshes do not say how long their blocks are, so they are read block by block for the block types the game's own meshes use; reading stops at the first unknown type and what lies before is used. Fallout 4's navigation meshes (version 15) and Fallout 3 / New Vegas's (version 11) are read into the same geometry as Skyrim's (`navmesh::geometry`, `record_geometry`) so that analyses see the same for every game.

### What a game turns on and off

Behaviour that applies to some games only is a `const fn` of the table, so the answer lives in one place:

| Question | Answer by game | Used for |
|---|---|---|
| `support()` | `Full` for Skyrim Special Edition and Enderal Special Edition, `Basic` for the others | the start page's line for a game |
| `has_object_swapper()` | Skyrim SE, Skyrim VR, Enderal SE | patches that hide objects (they are read by Base Object Swapper); the toolbox line for the swapper |
| `writes_plugins()` | Skyrim SE, Enderal SE | moves, repaired and generated paths (including regions laid anew and the game's map of paths, `NAVI`), merged doors: written in Skyrim SE's record layout |
| `reads_walkways()` | Skyrim, Fallout 4, Fallout 3 families (not Oblivion: path grids) | walkways, paths mode, reachability, doors of passages |
| `has_catalogue()` | Skyrim and Fallout 4 families | the catalogue of weapons, armour, clothes |
| `has_face_meshes()` | Skyrim and Fallout 4 families | faces compared with their records (`npcs.face-mismatch`) |
| `has_terrain_lod_pictures()` | Skyrim and Fallout 4 families | the map's picture from above; other games show the relief alone |
| `draws_its_data()` | all but Oblivion Remastered | whether meshes and textures in the data folder are what the game draws |
| `uses_asterisks` (`plugin_list.rs`) | Skyrim SE, VR, Enderal, Fallout 4, 4 VR | which games' `Plugins.txt` can tell that the game rewrote it |
| `exports` (`versions.rs`) | Skyrim Special Edition only | whose script extender plugins are judged by their version data |

`Game::lacks()` is derived from these (`catalogue`, `patches`, `written-plugins`, `walkways`); the report carries it in `GameInfo::lacks`. Where a game lacks a part, the window says so in one plain sentence naming the game instead of showing an empty page: the catalogue and patch pages, the legend of the paths mode, the refusal to write a plugin (`game-lacks.tsx`, `game-lacks-texts.ts`). The pages keep their place in the window for every game, so that nothing moves when the user switches games.

### Finding a game

`locate::game_dir` (`locate.rs`) looks where the launchers say they put the game, in this order: the entry Bethesda's launcher writes into the registry, Steam's game libraries (`libraryfolders.vdf` and Steam's own folder, `steamapps/common/<folder>`), the entry GOG Galaxy writes (only for games GOG sells). The first place that holds the game wins; how it was found is kept (`registry`, `steam`, `gog`) and shown. A directory counts only if the game's program is in it (`is_installed_in`), so an entry left behind by an uninstalled game is not taken for the game. Where two games share a program, the file that tells them apart must be there for this game and not for the other: Enderal Special Edition's `Enderal Launcher.exe` beside Skyrim Special Edition's `SkyrimSE.exe`. A user can always name the folder; `ScanOptions::game_dir` is then used as given. Nothing searches a disk.

### Settings per game

Everything the user decides belongs to one game. `settings.json` (`%APPDATA%\mod-mallet\`) holds `game` (the game looked at last) and `games`, one `Settings` per identifier: the places, the findings set aside, duels decided, the ranking, patches, the chosen mod manager and the last health. A game's decisions never mix with another's. A file from before the per-game layout (settings of Skyrim Special Edition at its top level) is read as Skyrim Special Edition's. Each game has a cache of its own, `cache.sqlite` for Skyrim Special Edition and `cache-<id>.sqlite` for the others. `select_game` changes only which game is looked at. The game looked at is the one used last, else the first installed in the order of `Game::ALL`, else Skyrim Special Edition (`SettingsFile::active_game`). Settings are written one change at a time (`update_settings`), so two changes made at the same moment both arrive.

The engine is told the game by its identifier (`ScanOptions::game`, `--game` on the command line); without one it is Skyrim Special Edition.

### Skyrim Special Edition and Enderal

Skyrim Special Edition was the first game and has everything. **Enderal: Forgotten Stories (Special Edition)** is a total conversion sold as a game of its own, on Skyrim Special Edition's program, formats and tools, with its own plugins, archives, settings (`My Games/Enderal Special Edition`) and master (`Enderal - Forgotten Stories.esm`, with SkyUI among "its own" plugins). It is a game of its own so that a user with both can switch between them like between any two games (ADR 0078). Facts that matter:

- It is looked for in Steam's libraries only: it writes no Bethesda registry entry, and its GOG id could not be confirmed.
- Its own archives are named `E - …` and `L - …`; they count as the game's own (`base_archive_prefixes`).
- Everything built for Skyrim Special Edition applies, the patches and written plugins included. LOOT reads it as Skyrim Special Edition from a folder of its own (`Enderal Special Edition`).
- The game's picture comes from Vortex's own installation, or the downloaded extension whose `index.js` names the identifier and that has a `gameart.jpg`; Vortex brings none for Enderal Special Edition, so the first Enderal's stands in (`Game::related_art`). Mod Mallet ships no pictures of games.
- Mods are made with Skyrim Special Edition's Creation Kit; Enderal has no editor of its own (`editor()` is `None`).
- **Enderal is built and tested against a made-up installation only.** Its real plugin and archive names are not taken; if its base archives are named otherwise, they are counted as mods' archives until the table is corrected.
- The script extender's version data (`SKSEPlugin_Version`) is interpreted for `Game::SkyrimSe` only (`versions::exports`); an Enderal plugin folder is read for file versions only.

### Oblivion Remastered: two worlds

Oblivion Remastered (2025) runs the old game's logic on the old game's data and draws everything with Unreal Engine 5 from assets of its own. Mod Mallet reads the first world as the other Oblivion records and lists the second.

- **Where it installs.** Steam installs it into `steamapps/common/Oblivion Remastered` with `OblivionRemastered.exe` there and the Unreal program in `OblivionRemastered/Binaries/Win64`. It is found in Steam's libraries by its program; Game Pass installs are not looked for (their folder names could not be confirmed on a machine; the user can name the folder); GOG does not sell it. A registry key is in the table, but no entry was found on the reference machine.
- **The old game's data** lies four folders below, in `OblivionRemastered/Content/Dev/ObvData` (`Game::data_root`): `Oblivion.ini`, a `Data` folder with `Oblivion.esm`, the DLC and Knights plugins, the new `AltarESPMain.esp`, `AltarDeluxe.esp`, `AltarGymNavigation.esp` and `TamrielLeveledRegion.esp`, and the classic archives. `Plugins.txt`, the list of active plugins, lies in that `Data` folder, not in `AppData`; a line starting with `#` is a plugin switched off; masters are not moved before other plugins. The folder every check reads below is `ObvData` (`locate::data_root`), so paths keep starting with `data/` and every check of plugins, masters, load order, LOOT's rules, archives and records works unchanged. The user may name either the installation or `ObvData`. What lies outside (the script extender, UE4SS, the Unreal mods) is found from the installation (`locate::install_dir`), and so is the load order, which the library reads from there.
- **Vortex** knows it as `oblivionremastered`; its default mod type deploys into the top folder, the data folder and the pak folder are mod types of their own, each with a manifest named after the type. The data folder's manifest is `Data\vortex.deployment.oblivionremastered-data-folder.json` (`data_manifest_path_for`). A manifest that names a drive the game has since moved from is read where it lies, for every game, when it was found in its usual place. Mod Organizer 2 is not mapped for this game.
- **Unreal mods are listed, not checked** (`mallet-game-bethesda::unreal`, `mallet-engine::unreal`). Every package in `OblivionRemastered/Content/Paks/~mods` and `…/LogicMods` (`.pak` with `.utoc`, `.ucas`, `.sig`; up to six folders deep) is listed once with its files, its size and the mod it came from, as Vortex's manifests in that folder or the installation's top folder say. Only folder listings and manifests are read. UE4SS's Lua mods (`ue4ss/Mods`) are not listed.
- **What the game does not draw is not read.** Meshes and textures in the data folder are not what the game draws (`draws_its_data`): loose meshes, meshes replaced from archives, the textures meshes name and the models of placed objects are not read (`ingest.rs`, `models.rs`). The collisions, assets and catalogue pages say in one sentence why they are empty (`NotDrawnHere`, `unreal-texts.ts`), and the report says `game.unrealVisuals`. Faces, the map's picture and the crash reports are not offered either.
- **LOOT.** LOOT's library (`libloot` 0.29) knows `GameType::OblivionRemastered`; it gets the installation's top folder and finds `ObvData\Data` itself. Its masterlist is looked for in Vortex's folder for `oblivionremastered` and LOOT's `Oblivion Remastered` folder.
- **OBSE64.** Forked from SFSE; its library names its log `My Games/Oblivion Remastered/OBSE/Logs/obse64.txt` and writes SKSE's lines. The log is read for the plugins it loaded or refused; its plugins lie in `Binaries/Win64/OBSE/Plugins`. No game version is read from it: OBSE64 packs the version as SKSE does (`major << 24 | minor << 16 | build << 4`), which this game's numbers (0.411.140 for the library, 1.512.105 for the game) do not fit, nor does `RuntimeVersion`, which keeps the minor in 8 bits. A finding about a refused plugin therefore speaks of "your game version". The toolbox shows OBSE64 and UE4SS by their files. OBSE64 runs with the Steam version only.
- **Crash reports.** The game writes Unreal crash dumps (`ue4ss/crash_*.dmp`), not text; none are read.

### What the user sees

- **The start page** (reached by the name *Mod Mallet* at the top of the sidebar; the game's card below it opens the Overview, [app shell](app-shell.md)): the game in use at a glance with its score, the buttons *Scan* (before the first scan), *Step by step* (or *Continue: ‹step›*) and *To the overview*, and four tiles (things to do, collision spots to decide, pairs of mods to compare, objects hidden by the patch), and a card for every game in `i18n.ts` (`games`). Every game that is installed and scanned shows its score — the one in use as it stands, the others as they were when the user last looked. A game that is installed and not in use has a "Switch to" button; one that is not installed says "not found on this computer". For a `Basic` game the card says in a line what works, taken from the matrix (`games[].reach`, ADR 0092); Skyrim Special Edition and Enderal Special Edition have none because everything works. Games Mod Mallet does not read (Morrowind, Starfield, The Elder Scrolls VI, and jokes after them) are listed as "soon" with a quip.
- **Switching a game** starts the window over (`window.location.reload()` after `select_game`): the report, the places, the findings set aside and the ranking all belong to one game, and nothing of the last game may stay on screen. The Mallet's line "Hammering on …" and a small quip per game (`scan-texts.ts`, every game has one, Oblivion Remastered's too) show on the scan and the start page.
- **Pages that do not apply** show one sentence instead of their content, as above.

## Rules and limits

- **What is not known for a game is left out, not guessed.** The kinds of map markers are known in Skyrim's numbering only; other games' markers are shown without a kind. Faces are compared only in games that keep a face mesh per character. Patches are offered only where Base Object Swapper runs. Mod Mallet writes plugins in Skyrim Special Edition's record layout only (Enderal included): Skyrim VR's are nearly the same but untested, Fallout 4's records differ and need a writer of their own; the refusal names Skyrim Special Edition and Enderal.
- **Only Skyrim's navigation-mesh layout is cut or written.** Reading other games' (Fallout 4 version 15, Fallout 3 / New Vegas version 11) gives walkways, paths mode, reachability and the doors of passages for them; no repair is written.
- **Support is two levels:** `Full` (Skyrim Special Edition, Enderal Special Edition) and `Basic`. `Basic` games get the checks that need only the shared formats: load order, file conflicts between loose files and archives, missing masters, LOOT's rules, placed objects, the map's relief and the toolbox; checks that need more knowledge of a game came one at a time. The start page's line says what each has today; `GameSupport` itself is only a coarse flag.
- **The table must not be bypassed.** Code elsewhere asks `Game`; a new `match game { … }` in an analysis is a sign that the table is missing a question.
- **Games outside the Bethesda family are neither excluded nor prepared for** (vision, non-goals): nothing is built for them on speculation.
- **Vortex first.** Mod Organizer 2 is read for every game but Oblivion Remastered; see [mod managers and actions](mod-managers-and-actions.md).

## Not tried yet, and open

Never checked on a real installation (see the matrix, marked ✔°): Enderal Special Edition, Skyrim VR, Fallout 4 VR, Fallout 3, New Vegas, and the older games' navigation meshes (made-up meshes only). The reference machine has Skyrim Special Edition, Skyrim (2011), Fallout 4 (never started, tested with a `Plugins.txt` in a scratch folder), Oblivion (never started) and Oblivion Remastered.

- **Oblivion Remastered's real game version, 1.512.105, is not read**, so that OBSE64 being built for 0.411.140 cannot be reported. It needs the game version from the text of the program's version information (the fixed numbers are Unreal Engine's, 5.3.2, which the versions page shows today) and a version type wide enough for this game's numbers.
- **Oblivion Remastered with LOOT** was checked against a masterlist written for the check; no real one was on the machine. OBSE64 has never written a log on the reference machine; the log's place and lines come from its library.
- **Fallout 4's guns built from parts** show only their receiver in the catalogue.
- **Fallout 4 has no patches and no plugin writer.** Everything else is there.
- **Everything new in 0.5.0 to 0.7.0 that writes (generated paths, laying a region anew, the map of paths, moving objects apart) works for Skyrim Special Edition and Enderal Special Edition only**; the other games get the reading side: the reports, the trouble report of a mod, the place file, search. None of it was tried on another game, and nothing of it in the game at all.
- **The overview's button reads "Fix my Skyrim" for every game** (`overview-home-texts.ts`); Step by step's automatic run was built and tested for Skyrim Special Edition, and for a game that lacks patches or a plugin writer its steps are not adapted by the window beyond the sentence that a page does not apply.
- **The map's picture** for the older games (their distant land is in another form), **Morrowind**, **Game Pass installs** of Oblivion Remastered, and **Unreal packages checked against each other** (two packages replacing the same asset; it needs the packages' tables of contents and the order Unreal loads them in) are not done.
- **Crash reports** are made for Skyrim Special Edition's loggers. Buffout 4 (Fallout 4) writes the same shape, tested with a made-up report; Skyrim (2011) is looked at in the same places, unchecked. Which plugin a DLL crash belongs to is looked up in the game's own extender folder (`CrashFacts::plugin_dir`, see the versions book); only made-up facts have run through it.
- **Places page for Oblivion Remastered.** `planned_vortex` now names the manifest a scan reads (`data_manifest_path_for`), the data folder's, as for every game; tested, not seen on a machine.

### What Morrowind would take

Morrowind (2002) is a Bethesda game, but of an older engine:

- plugins (`.esm`, `.esp`) of a different format: 16-byte record headers, records named by text instead of form IDs, cells by name or grid position;
- archives in an older BSA version (100), meshes in NIF 4.0, no navigation meshes but path grids;
- a load order kept in `Morrowind.ini` (`[Game Files]`) and by file date, which LOOT's library reads (`GameId::Morrowind`); OpenMW keeps its own;
- the Morrowind Code Patch and MWSE instead of a script extender.

So it needs its own record reader and most analyses would read other records. Vortex and Mod Organizer 2 both support it. It is left for later; the start page shows it as coming.

### Adding a game of the family

One entry in `Game` (every `match` in `game.rs` is exhaustive, so the compiler lists what is missing), its texts (name on the start page, a `reach` line, a quip), `locate` knowledge (Steam folder, program), LOOT's type in `mallet-knowledge`, Mod Organizer 2's name mapping, the toolbox's tools, and tests. Then the matrix.

## How it came to be

- **2026-11-15** — Mod Mallet starts with Skyrim Special Edition; the core and the analyses contain no game-specific code, game knowledge is meant to sit in one adapter crate per game, and a concept moves into the core when a second game needs it ([0010](../adr/0010-games.md)).
- **2026-11-17** — The second game arrives, and with it the finding that seven more crates would repeat each other: one adapter, `mallet-game-bethesda`, with a table per game, games found through their launchers, settings and cache per game, and `Full` against `Basic` support ([0036](../adr/0036-one-adapter-for-the-bethesda-family.md)). Merged into main as one commit; the old branch is not merged again.
- **2026-11-21** — Oblivion Remastered: the old game's data below the installation, Unreal mods beside it ([0065](../adr/0065-oblivion-remastered.md)).
- **2026-11-22** — Nobody had looked at which features already worked for the other games, and the window offered Skyrim's tools where they do not fit. Fallout 4's navigation meshes, Enderal Special Edition as a game of its own, a sentence for what does not apply, and the matrix page ([0078](../adr/0078-other-games-closer-to-skyrim.md)).
- **2026-11-26** — The gaps that paid off most: LOOT's rules for Oblivion Remastered, the catalogue for Fallout 4, the older games' navigation meshes, OBSE64's log, and a start page that says per game what works ([0092](../adr/0092-closing-gaps-in-the-games-matrix.md)).
- **2026-12-17** — Brought up to date with 0.7.x: the game table did not change since 0.4.0; the book now says what the writing features of 0.5.0 to 0.7.0 mean for other games and names the open points.
- **2026-12-17**: books checked against the code after 0.7.1: the start page is reached by the name *Mod Mallet*, with its buttons and tiles.
- **2026-12-20** (P1): where the list of games cannot be read the window says so (a notice with the reason) instead of staying empty as if it were loading.
- **2026-12-20** (plan 3 package P13): the window's own list of the games' plugins (`game-plugins.ts`) is said to hold Skyrim's plugins and Creation Club files only; the engine's `official_plugins` holds every game's.

### Where the decision records no longer hold

- ADR 0036 says support is `full` for Skyrim Special Edition and `basic` for the others. Enderal Special Edition is `Full` too (ADR 0078 did not say so).
- ADR 0036 says Fallout 4 Basic lacks nothing it did not read; since ADR 0078 and 0092 it has the paths, the catalogue and crash reports. The start page's text for `Basic` games (`gameBasic`) is only the fallback for a game without a `reach` line.
- ADR 0036's `mallet-game-skyrimse` is `mallet-game-bethesda`; ADR 0010's "adapter crate per game" and "formats shared by the family in one crate" became one adapter and the formats crate.
- ADR 0065's list of places that do not apply (collisions, assets, catalogue) is now generalised by `GameLack` for the pages that need Skyrim-only parts; the Unreal-specific sentence still has its own component.
- ADR 0092's `has_catalogue` / `reads_walkways` are in the table above; ADR 0078's "the report names what a game lacks (`GameInfo::lacks`)" lists four parts only.
