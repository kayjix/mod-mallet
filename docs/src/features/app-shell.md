# The app around it

<!-- Feature book. Describes the app as it is; see docs/src/features/README.md. -->

Scope: First run and the places the app reads, settings, privacy and sharing a report, the app's version, the UI kit and one job per page, languages and themes, and Mal the Rubber Mallet.

Decisions this book replaces as the place to read: [0014](../adr/0014-offline-and-private.md), [0018](../adr/0018-ask-before-reading.md), [0027](../adr/0027-findings-offer-decisions.md), [0048](../adr/0048-one-job-per-page.md), [0057](../adr/0057-one-version-for-the-app.md), [0077](../adr/0077-one-ui-kit-for-every-page.md), [0086](../adr/0086-preferences-learned-from-decisions.md), [0091](../adr/0091-a-report-to-share.md), [0107](../adr/0107-mal-is-always-there-and-speaks-up-for-what-is-open.md).

## What it is for

A tool that reads someone's mod setup owes them an answer to "where did you look, and did you send it anywhere?" before it reads, not after. This book describes everything that is not one feature's own page: the first start that asks, the places the app reads, the settings, the promise to stay offline and the one way to hand a report to someone who helps, the single version the app carries, the kit all pages are built from, the languages and themes, and Mal, the small mallet in the corner that says what is still open.

The audience is someone who installs mods but has never opened a modding tool. Texts are plain; the app may be friendly, but it never stands in the way of the work.

## How it works now

### First run and the places (`Places.tsx`, `place-kinds.ts`, `crates/mallet-engine/src/settings.rs`)

**Mod Mallet never searches a disk.** It reads a small fixed set of places, each named by the user or found by a rule that fits in a sentence (the launcher's registry entry, a Steam library, a standard folder, a path named in the mod manager's own settings). Below the game directory it reads the data directory.

- Per game, `Settings.confirmed` in `settings.json` says whether the user has agreed. A game not confirmed shows the first-run page, whatever page is asked for (`askFirst` in `App.tsx`); switching game reloads the window, so a second game gets its own first run. During it the scan box and Mal are not drawn and every sidebar entry is disabled.
- **The page** has the only visible title of the app, **Before Mod Mallet reads anything**, an intro ("Mod Mallet does not search your disk. It reads only these places, the files below the game directory, and the installer description inside each mod archive. It changes nothing."), the **mod manager picker**, one row per place, and the button **Use these and scan**.
- **The manager picker** offers Vortex and Mod Organizer 2 (a radio each; one per instance if there are several), marks what is on this computer, tags the suggested one, and says for Mod Organizer that it takes no requests so fixes are worded as instructions. Picking another manager shows the places it *would* read (`places_for_manager`) and stores nothing.
- **A place row** shows its label, a text field (placeholder "find by itself"), **Browse…** and a status line giving how it was found: *named by you*, *from the entry the game's launcher wrote into the Windows registry*, *at its standard place*, *found in one of your Steam libraries*, *from the entry GOG Galaxy wrote…*, *named in Vortex's list of deployed files*, *named in Mod Organizer's settings* (`LocationOrigin`). A place not found is shown in the warning colour and in words ("could not be found; please enter it"). Once the user edits a field its status is blank. The places for Vortex, in order: game directory, list of active plugins, script extender log, Vortex's list of deployed files, Vortex's folder of installed mods, Vortex's saved state, LOOT's list of known plugin problems, the program for looking into mod archives (the downloads folder only if the user named it). For Mod Organizer the instance is added and the Vortex places are left out. The roles `crash-logs` and `manager-mods` exist but are not editable here; they only appear in "What was read" after a scan.
- **Browse…** opens the system's own dialog (`@tauri-apps/plugin-dialog`; the window is granted only `dialog:allow-open`): a file dialog for the plugin list, extender log, manager state, deployment manifest, masterlist and unpacker, a folder dialog for the others (fixed table `KINDS` in `place-kinds.ts`; a new role that is not listed fails to compile). It opens at the field's text only if that is a full path. The dialog hands back a path and reads nothing.
- **Confirming** (`confirm_places`) sends a path as *named* only if it was already named or the text differs from what was shown; a field left as suggested stays "found by its rule" every time. It sets `confirmed = true`, stores the chosen manager (the suggested one becomes the chosen one), replaces the named map, goes to the Overview and scans.
- **Later starts** open on the Overview of the game in use with the cached last report; there is no rescan at start. The first tick of the live watcher only records the setup fingerprint, so a change made while the app was closed is not noticed until the next change. If no report is cached the pages show "No scan yet. Start one to see what Mod Mallet finds." with a **Scan** button.

**What is read before the user confirms.** ADR 0018 says nothing is. In fact, at start and before confirmation, the app reads: Windows registry entries and Steam's `steamapps/libraryfolders.vdf` to *suggest* the game directory; existence and times of the places it will list; the **toolbox**, which reads the script extender log's text and the game's version and looks whether Vortex runs; the manager link's status; the cached report if there is one; and a picture from Vortex's own folder for the game card. It opens no mod, plugin, archive or Vortex state, runs no scan and does no live polling. At start it also leaves a small note and icon in Mod Mallet's *own* link folder, but only if that folder exists.

### Where settings live

- **`%APPDATA%\mod-mallet\settings.json`**, one file for all games, `camelCase`: the last game and a `games` map of per-game records (`confirmed`, `places`, `manager`, `ignored`, `ranking`, `decisions` and `patchChoices` (legacy, migrated into a patch once), `patchBook`, `preferences`, `assetChoices`, `lastHealth`). A file without these keys is read as Skyrim SE's (the older format). Writes pass one mutex so two changes do not undo each other. It is not part of the cache; deleting the cache loses no decision.
- **The window's browser storage** (`localStorage`, per machine and window, not per game, not shared with `settings.json`): language `mod-mallet.lang`, theme `mod-mallet.theme`, live scan `mod-mallet.live`, Mal's presence `mod-mallet.mal`, key bindings `mallet.keys` and `mallet.arrows`, and many small per-page conveniences (`mallet.*` and `mod-mallet.*` prefixes, not systematic).
- Other files: the cache (`%LOCALAPPDATA%\mod-mallet\cache.sqlite`, `cache-<game>.sqlite`), the log `logs\mod-mallet.log` (set aside as `.previous.log` above 2 MB at start; see [Logs](../reference/logs.md)), shared reports in `shared\`, the link folder `vortex-bridge`, the patches folder.

### The window (`App.tsx`)

The shell is a sidebar of 220 px and a page; below 760 px the sidebar stacks above the page. The sidebar, top to bottom: the logo (a toy: five clicks within a second break it into shards) and the name **Mod Mallet**, which opens *All games*; the game card (picture, name, a short line per game) opening the Overview; the **scan box**; the game's pages; back and forward buttons; **Toolbox** and **Settings**; and the foot with the patch being edited (a chip on pages that decide things) and the mod manager's line (running, link state).

| Page | Badge, as coded |
| --- | --- |
| Overview | none |
| Step by step | none |
| Tasks | open tasks (`counts.tasks`) |
| Map collisions | open spots |
| Asset collisions | duels about files with no side picked |
| Paths | listed only when path conflicts exist; badge: broken meshes nobody decided or set aside |
| Patch | a dot (not a number) when decided spots are not in the installed patch |
| Map, Assets (the catalogue), Mods | none |
| Toolbox | tools that are required or recommended and not ready |

Badges show only above 0. The sidebar has no toolbox pill and no game select (ADR 0048). *All games* lists the games and is the only place to switch; the Overview and the scores on it are described in [Overview, health and tasks](overview-and-tasks.md).

- **History**: back and forward keep up to 100 places (mouse side buttons, Alt+← and Alt+→, rebindable); it is lost when the window reloads.
- **Scan box**: primary **Scan**; while running a step name, a bar and "Step n of 8" (reading the game library, archives, meshes, plugins, your mods, measuring models, checking collisions, writing it all down; reports are rationed to one per 200 ms); afterwards "Last scan: ‹time›" and, with live scanning on, a chip "Scans again by itself".
- **Live scan** is on by default. Every 5 s (`WATCH_EVERY`), unless the window is hidden or a scan runs, the window asks for the setup's fingerprint (path, size and time of the files a scan starts from and of the game's `Data` folder); a changed fingerprint starts a scan ("Your setup changed. Scanning again…"). The toolbox is read every 15 s while the window is visible.
- **Errors** are a danger note at the top of the page. It reads "The scan could not be completed: ‹error›" and is also used for failures that are not scans (saving the patch book, ranking, loading places, confirming places, setting a finding aside).
- Games drawn differently (Oblivion Remastered) show "not drawn here" on pages that cannot help; games without a catalogue or patches show a note saying what they lack.

### Settings (`Settings.tsx`)

Five tabs: **General**, **Places**, **Keys**, **Preferences**, **About**.

- **General**: *Language* (English, Deutsch); *Appearance* (Like Windows, Light, Dark); *Live* (a native checkbox: scan again by myself when the setup changes); *Mal the Rubber Mallet* (Always there, Only with something to say, Hidden); *Log* (the file's path and **Open log**, which opens the log folder).
- **Places**: the same component as the first run, headed "Where Mod Mallet reads", with **Save and scan** and no intro.
- **Keys**: every key of the app in one list; a click on a key changes it (belongs to [Working in the 3D views](3d-interaction.md)).
- **Preferences**: see below.
- **About**: the name, a tagline, a sentence on what the app does, and the version line (below), with the graphics line ("3D views drawn by: ‹GPU›", or drawn without the card, slowly, or no card found).

### Privacy and the shared report

**Offline, as coded.** No HTTP client is used anywhere in the workspace crates (`reqwest`, `hyper` and `tokio` are in `Cargo.lock` only through `tauri`); the window has no `fetch`, `XMLHttpRequest`, `WebSocket` or beacon outside the dev-only sample API; no remote fonts; the Vortex extension has no network use. The Content Security Policy allows no remote content: `default-src 'self'; connect-src ipc: http://ipc.localhost; img-src 'self' data:; style-src 'self' 'unsafe-inline'`. There is no telemetry and no account. **The LOOT masterlist is never downloaded**: Mod Mallet reads the newest copy Vortex or LOOT already keeps. So the example in ADR 0014 ("updating the LOOT masterlist") does not exist; there is no explicit network action at all. The only outward things are links the user clicks, which `open_page` hands to the system's browser (a fixed list of 14 address prefixes such as nexusmods.com, silverlock.org, learn.microsoft.com, loot.github.io, 7-zip.org, with a restricted character set; the browser connects, Mod Mallet does not), and `open_folder` (only the patches and logs folders) and `show_data_file` (only a plugin or archive name in `Data`). The log contains paths and mod names and is never sent anywhere; read it before passing it on.

**The shared report** (`share-report.tsx`, `crates/mallet-engine/src/share.rs`, `Shortener` in `mallet-core`). A panel **Share the report** at the bottom of the game's Overview ("For a forum post or for someone who helps you: the problems, the places read and the load order, without your user name and the folders of your computer."). It is the last *stored* scan, not a new one, and does not filter set-aside findings.

- **Share report** puts the Markdown on the clipboard (`navigator.clipboard.writeText`) and says "The report is on the clipboard; paste it where you ask for help." and what was removed; if the clipboard fails it says to save it as a file; any error is a danger note. If no scan is stored the click does nothing, silently.
- **Save as text (.md)** and **Save as data (.json)** write `%LOCALAPPDATA%\mod-mallet\shared\mod-mallet-report-<game>.md|.json` (one per game and format, replaced each time) and open the explorer with the file selected. There is no save dialog (only the open dialog is granted). The `.json` is the shortened `ScanReport`, valid against `schemas/scan-report.schema.json`, as large as the report including terrain.
- **How it is made.** The report is turned into JSON, every string at any depth *and every key* passes through `Shortener::shorten`, and it is read back, so every field, present and future, is covered. Fields that are data rather than words (`heights`, `water`, `image`; `DATA_FIELDS`) are left alone.
- **What is replaced**: the folders of this machine in either slash and any case (game directory `<game>`, mod staging and mods folder `<staging>`, an MO2 instance `<instance>`, downloads `<downloads>`, documents `<documents>`, `%LOCALAPPDATA%`, `%APPDATA%`, `%USERPROFILE%`; the longest wins); the user and computer name where they are a folder of a path (`<user>`, `<machine>`); the folder below `C:\Users` or `/home` whoever it belongs to, except `Public`, `Default`, `Default User` and `All Users`; a mod manager's profile folder (`<profile>`: Vortex's random id, MO2's profile name). Doubled backslashes (as in quoted JSON) and 8.3 short names are handled. **What stays**: mod names, plugin names, versions, the load order, findings and paths inside the game directory. A user name that is also an ordinary folder name (`Data`) is replaced there too (hides a little, never leaks); a mod named after its user keeps its name. A property test checks that it never panics and that no home path survives.
- **The text** (`mallet-messages`, `share.rs`): "# Mod Mallet report", the setup, the quoted sentence of what was removed, a legend of the placeholders actually used, the places read, errors and warnings in full, notes one line each, and the load order.
- **Command line**: `mallet report --share` and `mallet scan --share` print the same Markdown (`--lang en|de`, default `en`); `--format json` prints the shortened report.

### The version (`Cargo.toml`, `xtask/src/versions.rs`)

One version for the app: `[workspace.package] version` in the workspace `Cargo.toml` (now **0.2.2**); every crate inherits it, `tauri.conf.json` names none (CI fails if it does), and the two `package.json` files repeat it because npm wants one. Semantic Versioning: the minor number for a build that brings something, the patch number for one that only fixes. `CHANGELOG.md` (Keep a Changelog style, for people who install mods) has a section per version; tags are `vX.Y.Z`. The CI step **One version** fails when a package names another version, Tauri names one, or the change log has no `## [<version>]` section. The Vortex extension keeps its own version (0.9.0), which CI does not check against anything but its own test. Steps for a release: [Releases](../contributing/releases.md).

The build carries its commit: `cargo xtask app` passes the short hash (with `-modified` if tracked files changed) and its day to the frontend and the Rust build. **About** shows "Version 0.2.2, build 939d2a7 of ‹date›" (or "development build" for a build made outside `cargo xtask app`); the log's first line at each start is `Mod Mallet started version=… commit=… log=<path>` (the hash, not its day).

### The UI kit and one job per page (`apps/desktop/src/ui/`)

One kit, on tokens (`tokens.css`: palette, spacing 4/8/12/16/24/32 px, `--radius` 10 px, `--radius-small` 6 px, `--shadow`), with both themes. Components of `kit.tsx`: `PageHeader` (tabs left, a word on the page's state in the middle, the main action right; no title), `Tabs` (`role="tab"`, `aria-selected`: the parts of a page), `Segmented` (`aria-pressed`: how a list is grouped, sorted or shown), `Toolbar`, `SearchField`, `Chip` (a state in words; tone and optional colour dot), `Note` (a sign per tone, a hidden word read first: Note, Done, Careful, Problem; with `summary` one line that opens), `EmptyState`, `UndoButton`, `ToggleChip` (a switch with name and count), `SearchSort` (one button stepping through orders), `LevelToggle` (a tool with levels, used by the magic wand), `LoadingLine`, `LoadingScreen`. Alongside: `rows.tsx` (`TaskRow`, `TaskGroup`, `TaskPart`, `SeverityMark`, `ModLine`), `tiles.tsx` (`TileTabs`), `icon-badge.tsx` (signs with counts for the 3D views), `icons.tsx` and `view-icons.tsx`, `row-helpers.ts`; and outside `ui/`: `InfoTip` (the ⓘ), `LoadingMallet`, `EditingChip`.

Rules: the page's CSS is split (tokens, base, shell, kit, one file per page; no `App.css`); a page's own words live in `*-texts.ts` (44 files) rather than in `i18n.ts`, which still holds about 280 older fields; **state is never told by colour alone**; buttons are default, `primary` (the one call to action), `quiet`, `small`, `link-button`, `danger`; a card has a frame, one radius and the light shadow, none inside a card; undo is one component everywhere.

**One job per page** (ADR 0048): every thing has one home where it is shown in full and decided; elsewhere it appears as a count or a link. The homes are in `docs/src/product/journey.md`. At most two ways to do something per page (for example *Pairs* and *Ranking*). The exceptions are the mod's details, which show its findings as the Tasks rows, the guided review, which walks through the homes, and the Patch page, which lists decisions with *undo* and *change* but makes none.

### Languages and themes

Two languages: English (the source, default) and German; `Lang = "en" | "de"`. Two text sources: the engine's Fluent files (`crates/mallet-messages/locales/{en,de}/{findings,ui}.ftl`) render findings, actions, place labels and the shared report in Rust per language, for the CLI and the app alike; the window's own words are TypeScript `Record<Lang, …>` objects, so a missing language does not compile. The language is chosen in Settings (first start: stored value, else the browser's language starting with `de`, else English), kept in browser storage, and sets the page's `lang`. Changing it re-reads places, the last report and the link in the new language without a rescan. A missing Fluent message shows its id. Rust tests check that every catalogue loads, that both languages have the same message ids, that every finding kind has complete texts in every language, and that actions and outcomes are worded in each; TypeScript has no test that walks all text files.

Themes: *Like Windows* (default), *Light*, *Dark*, chosen in Settings and kept in browser storage; applied before the first paint (`main.tsx`) as `data-theme` on the root. The CSS defines the light tokens on `:root`, and the dark ones twice, under `prefers-color-scheme: dark` guarded by `:root:not([data-theme="light"])` and under `[data-theme="dark"]`. Map and spot colours are the same in both themes on purpose.

### Mal the Rubber Mallet and the preferences

**Mal** is the logo's hammer in a corner of the window. How present it is, is the user's choice, per window (`mal-mode.ts`, browser storage `mod-mallet.mal`): *always there* (default), *only with something to say* (shown while a favourite or nudge waits, while its panel is open, or while the result of applying a preference is shown), *hidden* (not shown, except to show the result of an Apply started from Settings). Clicking Mal opens its panel; its menu (⋯) has **Don't suggest this again** (for a favourite) and **Hide Mal…** (Only show me when there is something to say / Hide me completely / Keep me here; "You can bring me back in the settings"). Mal is not drawn on the first run.

- **Moves.** Idle only: one of toss, bounce or a tap to either side, every 50 to 75 s, never while a button is held, after a key, click, wheel or drag in the last 4 s, while the window is hidden, with the panel open, or with reduced motion. A rising count while closed gives one extra hop. It makes no sound, shows no dialog and takes no focus except by a click; Escape closes the panel.
- **Nudges** (`open-items.ts`, a pure selector over the report and the decisions; texts in `mal-texts.ts`), in this order and at most three at once, each one sentence with a button and **Not now**:
  - *paths*: meshes between mods the scan found broken that nobody decided or set aside, counted in places that lost their way ("n places lost their way — look at them."); **Show the paths**;
  - *patch*: a patch of the user's own, switched on, that does something (hides or moves objects, repairs or edits paths) and is not in the game ("“‹name›” is not in the game yet — install it so your decisions count.") or is in the game but lacks hidden objects of the decisions; **Open the patch**. Switched-off patches and patches loaded from others are not named;
  - *rescan*: the setup's fingerprint differs from the one taken when the report was shown, polled every 10 s, only while live scanning is off; **Scan again**.
  **Not now** puts a nudge aside until its key changes (the count, in either direction) or the window starts again; nothing is stored.
- **The badge** counts nudges (at most three) and favourites.
- **Learning** (`preferences.ts`, pure; nothing leaves the machine). Every decision that kept one mod against another is a vote: a duel's pick (per topic), a collision decided as a whole, a spot decided on its own, stacked doors merged into one (the kept door's mod against each mod whose doors go). The spots of one passage count as one decision. Objects hidden on their own and keep-both say nothing. Votes come from every patch of the user's own, switched on or off, the one being edited winning where two decide the same; patches loaded from others do not count. **Weights**: a decision that agrees with a suggestion (the size suggestion, a duel's reason, the ranking) counts **0.25**; one made by applying a preference counts 0; door merges count fully. **Thresholds** (`MIN_DECISIONS` 5 weighted, `MIN_SHARE` 0.8, `MIN_OPPONENTS` 2): a *favourite* is a mod kept in a topic (3D models, textures, faces and characters, other files, buildings and placed objects) in at least 5 weighted decisions, at least 80 % of them, against at least two other mods; a *pair* is one mod kept over another over all topics by the same thresholds. Mods are compared by the name the manager shows, trimmed and lower-cased; a renamed mod starts afresh.
- **Rules that count**: the user's own (always prefer a mod, for a topic or everything, over every other mod or one) and the learned ones not turned down while learning is on. A pair goes before a favourite, one the user set before one learned; opposite and equal ones decide nothing. A conflict they can decide is a duel about files or a spot of two mods' plugins; stacked doors are left to the door panel.
- **The offer.** The panel shows one favourite at a time (a pager if several): the mod, the topic, "You kept it 14 of 15 times.", **Show list** (each conflict with the way to it), and **Apply to n**. Apply decides into the patch being edited: each spot with the mod given up, hiding only the parts that may go, and **a spot where characters walk on what would go stays open** ("n left open"); duels are picked as by hand, which asks the manager to let the kept mod's files win, and stop if the manager cannot be reached. One **Undo all** takes the batch back in Mod Mallet; what the manager was asked stays there, and the note says so. The side a preference keeps is marked "suggested: your preference" (or "from your preference") on Map collisions, Step by step and Asset collisions. An older "Not now" answer for a favourite is still honoured and comes back after 5 more of the user's own decisions.
- **Settings → Preferences**: *Learn preferences from my decisions* (on/off); *Learned from your decisions* (each with "you kept it n of m times", a chip *in use* or *turned off*, a preview button, **Apply to n**, **Turn off** / **Use again**); *Set by you* (**Always prefer** [mod] **For** [topic] **Over** [mod] **Add**). Stored per game in `settings.json` as `preferences` (`PatchPreferences`: `rules`, `answers`, `applied`, `learningOff`). What is learned is never stored; it is read again from the decisions.

## What the user sees

In the order they meet it: the first-run page with its places and Browse buttons; the Overview; the sidebar with its badges; Settings with five tabs; the Share panel on the Overview; About with its version; and, in the corner, Mal, who has a number on it when something is open. The user's way through the pages is the subject of the other books.

## Rules and limits

- **A scan only reads.** The app writes into its own files only: settings, cache, logs, shared reports, the patches it makes, the note in its link folder (only if the folder exists), and, on the user's click, the two extension files in Vortex's plugin folder.
- **No network, no telemetry, no account.** Anything shared is shared by the user's hand with private folders and names taken out. The sharing can only copy to the clipboard or write a file in Mod Mallet's own folder.
- **Nothing is decided by the kit, the shell or Mal.** Mal's nudges are a selector over data; their buttons go to a page, and only Apply and the buttons of other pages change anything, behind a preview or a click.
- **Mal never blocks**: no dialog, no sound, no taken focus, quiet with reduced motion; the user can hide it and the settings bring it back.
- **One version**; three places must agree and CI checks it.
- English is the source language; user-facing texts exist in English and German so far; texts address someone who has never opened a modding tool.

## Not tried yet, and open

- The system's **Browse** dialog and the **clipboard copy** of the shared report were listed as never tried on a real machine (as of 2026-11-26). Mal's always-present mode and nudges (built 2026-11-28) were not found as run in the app. Applying a preference has not been tried in the game.
- **Known inconsistencies** (from reading; none run):
  - The **Settings** button is enabled on the first run but does nothing, because the page is forced to the places page.
  - The places title for later visits and the Cancel path in `Places` are dead code: the places page is reached only on the first run; Settings → Places builds the same form itself.
  - The error text "The scan could not be completed" is used for failures that are not scans.
  - The About tagline "Hammering on" is not translated in German (the sidebar's is).
  - The Share button gives no feedback when no scan is stored.
  - A change of the setup made while the app was closed is not detected.
  - "Not now" brings a nudge back when its count goes *down*, not only when it gets worse.
  - The *Paths* entry shows whenever any path conflict exists while its badge counts only undecided broken ones, so it can show without a badge.
  - Native checkboxes remain in `Settings.tsx` (live scan, learning), `Catalogue.tsx`, `Compare.tsx`, `MapView.tsx` and `PatchView.tsx`, although ADR 0077's amendment says a switch is a `ToggleChip`; `Catalogue.tsx` and `passage-view.tsx` draw their own segmented control; `PageHeader` is used by seven pages, not by Overview, All games, Toolbox, Step by step, Patch, Map or the mods list.
  - The change log's *Unreleased* section has no entry for the share report, the Browse button, themes or the language switch.
  - The log's first line does not carry the commit's day, which ADR 0057 asks for.
- A mod renamed in the mod manager starts a preference afresh, and a rule the user set stays with the old name.
- `docs/src/product/journey.md` says Settings has four tabs (there are five) and its Mal section predates ADR 0107.

## How it came to be

- **2026-11-15**: the first app found the game by itself and showed findings at once; it now says where it looks, asks first, and keeps the confirmed places in a settings file ([0018](../adr/0018-ask-before-reading.md)). The promise to work offline, send nothing, ship a CSP that allows no remote content and make any report for sharing an explicit export ([0014](../adr/0014-offline-and-private.md)).
- **2026-11-16**: a home page, themes (light, dark, or whatever Windows uses), one set of building blocks and a settings page in tabs ([0027](../adr/0027-findings-offer-decisions.md)).
- **2026-11-18**: one job per page: home splits into *All games* and an Overview; the homes of things; badges ([0048](../adr/0048-one-job-per-page.md)); amended 2026-11-26 with a score per game.
- **2026-11-19**: one version for the app, a change log, the build carries its commit, CI checks it ([0057](../adr/0057-one-version-for-the-app.md)).
- **2026-11-22**: one UI kit for every page, with the CSS split and texts per page ([0077](../adr/0077-one-ui-kit-for-every-page.md)); amended 2026-11-25 (switches, sorting, notes that open) and 2026-11-26 (the last variants).
- **2026-11-25**: preferences learned from decisions, offered by a small mallet that waits in a corner, named Mal ([0086](../adr/0086-preferences-learned-from-decisions.md)).
- **2026-11-26**: the Browse button (amendment to 0018); a report to share without who and where the user is ([0091](../adr/0091-a-report-to-share.md)).
- **2026-11-28**: Mal is always there by default, can be hidden, and speaks up for what is still open ([0107](../adr/0107-mal-is-always-there-and-speaks-up-for-what-is-open.md)).

Where a decision record and the code differ, this book follows the code: ADR 0014's masterlist update (nothing is downloaded); ADR 0018's "nothing is read before" (the registry, Steam's library list, the toolbox and the cached report are); ADR 0027's home page (two pages since 0048) and settings in tabs (five); ADR 0048's page list (Step by step, Paths, the catalogue and the new names are missing from it, and *Mod against mod* is gone); ADR 0057's "commit and its day" in the log; ADR 0077's "a switch is a `ToggleChip`" (not everywhere); ADR 0086's "Mal waits only while a favourite does" (changed by 0107); ADR 0091's "home page" (the Overview), its two data fields (a third, `image`) and its three shared folders (four); ADR 0107's "until it is worse" (any change of count).
