# Overview and next up

<!-- Feature book. Describes the app as it is; see docs/src/features/README.md. -->

Scope: The home page with its two big buttons, its health score and verdict, *Next up* and the list of everything that is open (what the Tasks page was until 2026-12-16): tiles by category over one list, one thing to do per row, crash risks first. Also the suggestions about whole mods, the trouble report of a mod and the Mods page with its side panel.

**The Tasks page no longer exists** (since 2026-12-16). The file keeps its name `overview-and-tasks.md` so that links stay valid. It was a page of its own with a menu entry; its parts moved: what a removal left behind, the undo bar for what was set aside, the crash risks, the clicks for the mod manager, the decisions and the tools that need a look are *Next up* on the overview (at most five items, each with its own button); the full list by category is one fold under it, *Everything that is open*; collisions are only on Map collisions (their line and tile are gone from the old page), duels about files on Assets, tools on the toolbox. Every action stayed reachable. Old names in the code (`task-plan.ts`, `Tasks.tsx`, `TaskRow`, `openTaskCount`, `counts.tasks`, "task" in texts) are the rows and the plan, not a page.

Decisions this book replaces as the place to read: [0022](../adr/0022-the-report-is-a-task-list.md), [0027](../adr/0027-findings-offer-decisions.md), [0043](../adr/0043-suggestions-about-whole-mods.md), [0045](../adr/0045-a-health-score-and-tasks-by-what-to-do.md), [0048](../adr/0048-one-job-per-page.md), [0061](../adr/0061-switched-off-mods-and-mods-to-remove.md), [0076](../adr/0076-task-rows-crash-risks-first.md), [0082](../adr/0082-task-page-tiles-by-category.md), [0113](../adr/0113-what-a-removed-mod-leaves-behind.md).

## What it is for

After a scan a modded setup can have hundreds of findings. Someone who has never opened a modding tool needs two answers: *will the game run?* and *what do I do first?* The **overview** answers the first with a score from 0 to 100, a verdict and the few reasons that lower it most, and the second with *Next up*, with the full list one fold further: what can crash the game comes first, what Mod Mallet can hand to the mod manager comes next, then what the user decides, then what they must do by hand. Everything optional or only worth knowing sits behind tiles of its own.

The page also holds the advice about **whole mods**: a mod that collides in very many places, a mod almost nothing of which reaches the game, a mod that duplicates another. These are suggestions, never faults, and the page says what would break before it offers to switch a mod off.

Collisions (placed objects) and duels about files are decided on their own pages. The overview shows them as a count and a way there (see [Asset collisions and the catalogue](assets-and-catalogue.md) and the books on map collisions).

## How it works now

### Where the work happens

The engine finds, classifies and words nothing for the score. It gives each finding a kind, severity, confidence and actions (see [Scan, findings and knowledge](scan-and-findings.md)). **The window arranges and weighs**: `apps/desktop/src/health.ts` (score), `arrange.ts` (steps, counts), `task-plan.ts` (categories, order, parts; pure and tested in `apps/desktop/test/task-plan.test.ts`), `Tasks.tsx` (the rows, `NextUp`, `OpenWork`, `TaskAside`), `Overview.tsx` (the overview), `next-up-texts.ts` and `overview-home-texts.ts` (their texts). The score lives in the window because the things that move it, set-aside findings and decisions about collisions, are kept by the window in the game's settings. The engine knows neither.

### The health score (`healthOf` in `health.ts`)

`healthOf(report, ignored, choices)` is recomputed whenever the report, the set-aside list or the decisions change. `choices` are only the decisions that do not wait for a switched-off mod (see [Mod managers and actions](mod-managers-and-actions.md)).

**Weight of a finding** (`weightOf`). Every kind has an *impact* and points; then severity and confidence have a say (below):

| Impact | Kinds (points) |
| --- | --- |
| crash | missing master 30 (`severe`); crash logs `crash.*`/`crashes.*` 25 (`severe`); cleaning that would delete navigation meshes 10 (`severe`); skinned meshes made for another game 12 (`severe`) |
| broken | script extender plugin not loaded or incompatible 12, and the version kinds that say the same (`versions.plugin-wrong-game`, `-needs-newer-game`, `-before-anniversary`, `-needs-newer-extender`) 12; no script extender library or Address Library for the game's version (`versions.extender-lacks-game`, `address-library-lacks-game`, `address-library-missing`) 20; missing requirement, incompatibility 8; face mismatch, missing texture 6; paths between mods broken and doors cut off 6; paths laid over each other (`navmeshes.paths-stacked`) 2; other meshes for another game 6; any unknown error 10 |
| quality | generated plugin out of date 4; retexture bypassed, installer options now recommended, installer options that no longer fit, LOOT warning (also `versions.loot-warning`), cleaning without navigation meshes, unknown warning 3; `versions.master-updated` and unknown hint 2 |
| note | things placed without paths (`navmeshes.objects-without-paths`) 1; identical records 0.5; navigation mesh changes undone 0; every other info finding 0 |
| scan | `setup.file-unreadable`, `setup.load-order-unknown`: 0 points, only marks the score as possibly too kind |
| advice | the three `mods.*` suggestions: 0, never count |

Kinds without a case use the fall-through rule at the end of `kindWeight`: info is a note, a hint is quality 2, an error is broken 10, a warning is quality 3. A kind is added to the table when its weight is known; until then it counts by severity (ADR 0045).

**Score and list tell the same story.** After the table, `weightOf` applies two rules so that what the overview lists as a note or as a recommendation is never a crash risk in the score: a finding of severity *info* counts as a note with no points (so the crash logs' summary `crashes.recent`, meshes made for another game and the like are notes), and a *hint* whose kind weighs as a crash counts as quality 2 (so `crashes.mod-involved` is a guess like any other). Hence a finding weighs as a crash exactly when the list shows it as a crash risk (`apps/desktop/test/health.test.ts` walks the kinds to check it). Hints of the other impacts still count, at 0.4 × their weight, although the list shows them as recommendations when they have no action; the overview's "recommendations do not count" means the three `mods.*` kinds.

**From weight to score:**

1. A finding counts weight × confidence factor (`CONFIDENCE`: certain 1, likely 0.8, hint 0.4).
2. Findings of one kind (and impact) count their mean times √n, so dozens of notes do not weigh like dozens of crashes. A finding about broken paths whose places are all decided on the Paths page counts half while a repair among them waits for the patch, as decided collisions do, and not at all once each was accepted as it is.
3. Collision spots count by the kind the worklist gives them (`SPOT_WEIGHT`): duplicate 1, door 0.6, overlap 0.4, deep touch 0.15 (touch deeper than `DEEP` = 140 game units), touch 0.01. A spot with no decision counts fully; a spot decided to hide one side counts half until every object it hides is in the patch installed in the game (then 0); a spot decided to keep both counts 0. Together: `1.5 × √(sum)` raw points. Spots from older scans without a kind count as overlaps.
4. Each group (the impacts crash, broken, quality, note, plus collisions) is saturated: raw points *r* with cap *c* give `c × (1 − e^(−r/c))` (`saturate`). Caps (`CAP`): crash 60, broken 30, collisions 30, quality 15, note 5.
5. The groups take their share one after the other: score = `round(100 × ∏ (1 − loss/100))`, clamped to 0–100. With every group at its cap it is about 16, never 0, and fixing one of many findings still raises it.
6. What is lost in all is shared out to the reasons by their part, so the points shown on the overview add up to 100 minus the unrounded score. Reasons below 0.5 points are dropped.

**Verdict**: *crashes likely* if a finding with a `severe` weight is open and not a guess (hint), or the score is below 40 (`CRASH_BELOW`); *playable, but the quality suffers* if any finding of impact broken is open or the score is below 80 (`GOOD_FROM`); *playable* otherwise.

**Excluded:** findings set aside; the three `mods.*` recommendations; collision findings (`objects.*`, `plugins.contained`, `doors.stacked`), which count through their spots instead.

### Score per game

The window keeps the score of the game in use in that game's settings as `lastHealth` (score, verdict, time of the scan; `LastHealth` in `mallet-core`, written by the Tauri command `set_last_health`). It writes after the numbers have rested for 1.5 s (`KEEP_HEALTH_AFTER` in `App.tsx`) and only once the decisions are loaded, because the score depends on them. *All games* returns it with each game: the game in use shows its score "as it stands now", every other game "scan of ‹date›", an installed game without one "Not scanned yet" (`gameScoreOf` in `game-health.ts`). A game scanned before scores were kept shows one once it has been opened again. The stored number is whatever formula was current when it was written; other games are not recomputed.

### The list: categories, steps, order

`stepOf` in `arrange.ts` puts every finding in one *step*, testing in this order: collision (no step; counted by spot), set aside, `mods.*` (advice), info (notes), a missing texture that has an action (one click), hint confidence (advice), any finding with an action (one click), else a fixed table by kind (install, update, choose, scan, check). `categoryOf` in `task-plan.ts` folds the steps into the page's categories: one click → *One click*; install, update, scan, check → *Do it yourself*; choose → *Decisions*; advice, notes, set aside map to themselves. The nine steps of ADR 0045 are no longer shown as parts; they survive only as this mapping.

A finding is a **crash risk** (`isCrashRisk`) if its category is one of the three to-do categories and its weight impact is crash. Guesses (hint) are already recommendations, and notes are notes, so neither ever is.

Findings that belong to a duel about files (`report.duels[].duel.findings`) are taken out of the lists unless set aside; the duels are shown as a line with the way to Assets. **Counts follow the lists** (`openTaskCount`, `duelsOnTasks`, `isListed` in `arrange.ts`): the *Everything open* tile, the sidebar badge on *Overview*, the *All games* tile count the findings the page lists, without those of a duel, plus the duels about files that wait for a side (the *Decisions* part of the list counts them too). The *Decisions* tile adds the file duels that still wait for a side (since the audit of 2026-12-17 it no longer adds decided ones), so it agrees with the list header and the *Everything open* tile.

### After removing a mod (`removal-chain.ts`, `removal-panel.tsx`; first in *Next up*)

When a removed or switched-off mod left patches behind, the findings `plugins.master-missing` and `installer.options-no-longer-fit` name what went (`gone`, see [Scan, findings and knowledge](scan-and-findings.md)). `removalGroups` gathers the findings the page lists that name the same `gone`, leaving out those set aside and those that name nothing, into one group: one step per first action (the same reinstall from a patch's finding and from its installer's finding is one step), reinstalls first, then patch mods to switch off, then single plugins; the group with the most plugins first. The way back is the first `EnableMod` of its findings. `requestsToRun` makes the requests for "take all steps": reinstalls and mods one by one, the plugins merged into requests of at most 50. Each request names the steps it settles, a merged request only those whose plugins it carries, and a step that one request of the run did not hand on keeps that outcome even when another for it went through (`withOutcome`). The outcomes are kept once for every group, by step key, so an installer with patches for two mods that went is one step in both groups and is taken once; and only until the next scan (`scannedAt`), so a reinstall cancelled in Vortex is offered again once a scan shows it is still to do.

**Before switching a mod off** from inside the app, what it would leave behind is shown first (`chainOf` in `dependencies.ts`, `ChainPreview`): from the report's load order, every plugin that would lose a master, directly or through others, by mod, each with the way out the engine would recommend after the next scan: reinstall the mod without the option that put the plugin in (`LoadedPlugin::option`), switch off a mod all of whose plugins would go, or switch off only the plugins. It replaces the question of a mod that collides widely, and any task row's "Disable" of a mod others rely on asks it first; without anything relying on the mod, the button acts at once.

### Whole-mod suggestions (`crates/mallet-analysis/src/recommendations.rs`)

Three kinds, all severity info and confidence hint, subject the mod. Only mods a mod manager knows are candidates; the game's own plugins and files no manager claims can be named as the other side.

- **`mods.collides-widely`.** Looks at collision spots of exactly two parts, between objects of two different owners, not duplicates (those belong to the third kind). Of the two sides, the one that places fewer objects (equal counts: both) is the candidate. A mod is suggested if it is the candidate in at least **20 spots** (`MIN_SPOTS`). A spot is *clear* if the larger object's box is at least **20 times** the smaller (`CLEAR_RATIO`). *Rooms of its own*: interior cells where the mod places at least **10** objects (`MIN_ROOM_OBJECTS`) and at least **4 times** as many as its partners together (`ROOM_SHARE`). The finding quotes up to 3 LOOT messages, the plugins of other mods that build on its plugins (`dependents`, through other plugins too, ADR 0068) and the mods whose base objects show models only this mod brings (`assetUsers`). It always offers a `DisableMod` action.
- **`mods.mostly-overridden`.** Compares the parts of a mod it can compare: objects its plugins place (not objects of the game it moves), characters its plugins define or change, files in its archives and its loose files. Each counts as reaching the game if its version is the one the game uses; a version from a plugin that names the mod's plugin as master still counts as the mod's. Suggested if at least **20 parts** (`MIN_PARTS`) were compared and at most **10 %** reach the game (`MAX_SHARE_SURVIVING`), and no plugin of another mod builds on it. Offers `DisableMod`. Records other than objects and characters (items, quests, scripts) are not compared.
- **`mods.duplicates-another`.** Two objects are twins if they show the same model (without a model, the same base object) within **32** units (`TWIN_DISTANCE`). A mod duplicates another if at least **20** of its objects (`MIN_TWINS`) and at least **half** of all it places have a twin there. Where two mods duplicate each other, the one that places fewer objects is named. It names, for each side, the plugins of other mods made for it alone and what LOOT says. No button: which of the two to keep is the user's choice. Spots between such a pair do not count towards *collides widely*.

**Tone** of the *collides widely* advice (`toneOf` in `wide-advice.tsx`): *keep* if the mod has rooms of its own ("keep it and decide only these places"); else *bulk* if at least half of its places are clear ("go through them step by step and take every clear suggestion at once", with a button to the guided review); else *remove* ("think about removing it", with the number of places and mods). Before any of this the text says what relies on the mod.

**Switching off.** The button is offered for every *collides widely* mod. Where plugins of other mods build on it, a click first asks, naming them and saying the game will not start until they are switched off too, and only then sends the request to the mod manager. Objects whose models only this mod brings (`assetUsers`) are named in the text but do not trigger the question. *Mostly overridden* is never suggested for a mod others build on; *duplicates another* has no button.

## What the user sees

### Overview (`Overview.tsx`; sidebar entry "Overview")

The window opens here, on the game in use. *All games* (`AllGames.tsx`) is a level above and the only place to switch games. The sidebar's badge on *Overview* counts what is open (`counts.tasks`).

The page is a column that fits the window: nothing scrolls as a whole, the two blocks side by side scroll inside themselves.

1. **Banner**: the game's picture (read at run time from the mod manager's installation; none is shipped), name, game version, script extender and its version, and, after a scan, two large buttons. **Fix my Skyrim** (primary) opens Step by step with the patch and mode pages and *Automatic* already chosen, so the warning has to be read and ticked before anything runs; then comes the run end to end: the questions (mods that make trouble, hard pairs with pictures, the game's version, moving apart, paths rated okay), the run with its progress per step, the report with the health score before and after, and the in-game check list, all taken back by one button ([Step by step](step-by-step.md)). **Just fix one thing** opens the top bar's search palette (`openGlobalSearch`), or the Map where no top bar is drawn. A quiet "Carry on with Step by step: ‹step›" appears when a review is stored.
2. Before a scan: a welcome line, **Scan this game to see how it stands and what there is to do.**, and a button **Scan**; while it runs, the loading screen with the mallet.
3. A **version changes** row if the game, extender or plugins changed since the last look (see [Versions, crashes, dependencies and the toolbox](versions-crashes-and-toolbox.md)); one row that opens, and its button leads to the full list of what is open.
4. **Left column.**
   - **Health panel**: a ring with the score ("of 100") and the verdict (**Playable**, **Playable, but the quality suffers**, **Crashes likely**) with an (i) that holds what the verdict means, how the score is counted and the notes (something could not be read, N set aside, N recommendations that do not count); then **What lowers it most**: up to four reasons (`REASON_LIMIT`), each with a chip for its impact ("can crash", "wrong in the game", "quality", "not read", "collisions"), a title, the points as "−N" and an arrow button to the full list, the collisions or the patch. The reasons about collision spots carry no count of spots; the Collisions tile has it (ADR 0121, one count per concept). Without reasons: "Nothing open lowers the score."
   - **What was read**: the scan statistics line and a folded list of the places read (role, path, how it was found).
   - **Share the report** ([The app around it](app-shell.md)).
5. **Next up**, the right column (`NextUp` in `Tasks.tsx`). It starts with, when there are any:
   - **Pinned spots** (`PinnedSection`; see [Map collisions](map-collisions.md)): the pinned spots that are still open, each opens with one click.
   - **The check list line** (`GameChecksLine`): how many places of the patch in the game still wait to be looked at, with a button to the list on the Patch page, and up to three places that were *not fine*, each with **Take the change back** and **Look again** (see [Patches and the plugins Mod Mallet writes](patches-and-written-plugins.md)).
   - **The items**, at most five (`NEXT_UP_LIMIT`, `nextUpGroups` in `task-plan.ts`), in the order of work: the group *After removing ‹mod›* of each removed mod (one item each), the one line about duels of files that wait for a side with **To the assets**, the line about tools that need a look with **To the toolbox**, then the groups of the list of everything open in its order (crash risks first, then one click, decisions, do it yourself), each a row or a group row with its own button. At least one group is always named. Where more is open: "There is more to do after these." and **Show everything that is open**. When nothing is open the line says so.
   - **Everything that is open**, a fold under the items (`OpenWork`): the tiles by category over one list, described below. Collisions are not in it; their page counts them.
6. **Four tiles** in a row at the foot, each only a title and a number, with a tone; the sentence that says what the number counts is the tooltip. Each opens its page: **Collisions** (spots still to decide), **Assets** (duels about files still without a side; the tooltip adds how many mods are in your ranking), **Patch** (objects the installed patch hides, "–" without a patch; the tooltip says "N decided, not in the patch yet" or "Up to date"), **Mods** (switched on of all; the tooltip names how many have a newer version). The words *spot*, *duel* and *patch* in the titles carry an explanation. The tiles for Tasks, Map and Toolbox are gone: the open work is *Next up*, tools that need attention are an item of it, the map is in the sidebar (and the fallback of *Just fix one thing*).

### The removal groups in *Next up* (`RemovalGroups`)

While a removal left something behind, *Next up* starts with one panel per removed mod: **After removing ‹mod›**, a sentence that patches made for it stayed and how many steps Mod Mallet recommends, the steps in order, each with the action's label, the plugins and installer options it covers, a **Do this** button and, once done, "Handed to your mod manager" until the next scan; then **Take all N steps**, which asks once, listing the steps (and that each reinstall opens an installer in Vortex with the patch unticked), **Switch ‹mod› back on** where the mod manager still has it, **Get ‹mod› again** with its page, **Scan again** after a step was handed on, **Install the extension** when the link is missing, and **Update the Vortex extension** or **Restart Vortex** when the extension Vortex runs is too old for a step (see [Mod managers and actions](mod-managers-and-actions.md)).

### Everything that is open (`OpenWork`, `Tasks.tsx`)

What the Tasks page held, without its head, collisions card and tile, and without the removal groups (those are first in *Next up*). Setting a finding aside from any row of *Next up* or of the list shows one bar at the foot of *Next up* with **Undo** (`TaskAside`). Counts follow the lists (see above). Under the fold, seven **tiles**, which are tabs (`TileTabs` in `ui/tiles.tsx`; arrow keys, Home and End move between them), each with a count and a short line:

| Tile | Holds |
| --- | --- |
| Everything open | all things to do, crash risks first (the page opens here) |
| One click | what the mod manager can do |
| Decisions | which of two mods wins, with the line about duels of files and **To the assets** |
| Do it yourself | install, update, look into it; **To the toolbox** |
| Recommendations | optional: the three mod-level kinds and every finding that is only a guess; **To the mods** |
| Good to know | notes, calm |
| Set aside | what the user left as it is, calm, not counted |

A tile with crash risks shows how many, with the crash mark. The last two step back visually.

**Everything open** has numbered parts in this order: *First: what can crash the game*, *Done with one click in your mod manager*, *Decide which mod wins*, *Do it yourself*. Empty parts are dropped; if duels of files exist and there is no decision part, an empty one is kept for their line. Nothing to do shows "Nothing Mod Mallet found crashes the game or looks wrong in it." Recommendations, notes and set-aside findings are only under their tiles. Inside a category the groups are ordered by worst impact (crash, broken, quality, not read, note, optional), then groups with an action, then size.

**A row** (`TaskRow`, `ui/rows.tsx`) has the same shape everywhere:

- a **mark** with a shape per impact: stop sign (can crash), triangle (wrong in the game), diamond (quality), square (not read), ring with an i (note), dashed ring with a plus (optional), tick (handed to the mod manager). Its words are tooltip and screen-reader text; colour is never the only sign;
- the **title** (the finding's headline) and a line with the **mods**: the first two names, "+N more", all of them in the tooltip. No initials and no pictures;
- **one thing to do**: the first action the engine offers, else the way Mod Mallet suggests (open the pair, open the worklist, show on the map, open the mod's page). A tinted button, orange on hover; a plain button for ways that only lead somewhere. Switching off a mod others rely on, or the plugin of a switched-off mod still loaded, opens the row first;
- **Details**: the whole row opens on a click, the Details button is what the keyboard reaches. Opened, it shows what the finding is, the advice about the mod where it is a suggestion, other ways and **Leave it as it is**, what to do, what it means, the mods and up to eight spots.

Findings of one kind share one **group row** with the kind's title, count, mods and **Show all N** / **Fold**. A group of up to three findings starts open (`OPEN_GROUP_LIMIT`). The only way a group offers is **Look at the paths** for the kinds of the Paths page (`navmeshes.paths-broken`, `door-cut-off`, `changes-undone`, `paths-stacked`): it opens the page at the group's first finding; each row still opens at its own, and keeps the way to the Creation Kit in the toolbox among its other ways. Until 2026-11-29 the group offered only that tool, although the page repairs many places itself.

**Done and undone.** Once an action is handed on (status started, installing or applied) the row folds, its mark becomes a tick, it says "Handed to your mod manager" and offers **Scan again**. A row about broken paths (`navmeshes.paths-broken`, `door-cut-off`) whose every broken place is decided on the Paths page (`pathFindingState`) is marked **Decided** the same way and says either that the repair reaches the game with the patch (a repair is among the decisions) or that it was accepted as it is. **Leave it as it is** moves a finding to *Set aside* (saved per game by finding id) and a bar at the bottom offers **Undo**; there it reads **Bring back**.

**Keyboard**: arrow keys up and down move between row buttons across the whole panel (Home, End to the ends); right opens a row, left closes it.

### The trouble report of a mod (`assessment.rs`, `trouble.ts`, `trouble-panel.tsx`)

Computed after the scan from what it found anyway, and carried in the report as `trouble` (`mods` and `pairs`; no text, only numbers, a grade and the key of one reason). Only mods the mod manager knows are graded. A mod with nothing to report has no entry.

- **Numbers per mod.** Collision spots it takes part in (`spots`); with how many other mods (`otherMods`, the game's own plugins counted) and which ones most (`partners`, five); in how many cells (`cells`), regions (blocks of 8 by 8 cells, `regions`) and closed spaces (`interiors`); how many meshes of paths it undoes (`brokenPaths`: the mod whose plugin wins a mesh whose state is *broken*); its own records others override without building on them (`overriddenRecords`: placed objects and characters, counted as *mostly overridden* counts them, a later plugin of the same mod never counts); files it loses in duels about textures, meshes, faces and files (`lostFiles`); how many objects it places (`placed`), how many of them stand in a collision (`inConflict`) and the share in thousandths (`conflictPermille`); and up to 24 hotspots (a cell or closed space and its spots, for a heat map).
- **Grade.** *Severe*: at least 100 spots, or at least 5 meshes of paths undone, or at least half of its objects (of at least 10) in a collision with at least 20 spots. *Notable*: at least 25 spots, one mesh of paths undone, at least a quarter of its objects (at least 10 spots), at least 50 files lost, or 8 regions and closed spaces. *Minor*: any spot or lost file. *Fine*: only overridden records. The thresholds are constants at the top of `assessment.rs`.
- **Reason** (one key, the first that holds): *breaks-paths*, *mostly-in-conflict*, *spread-wide*, *many-mods* (5 mods), *loses-files*, *many-places* (25 spots), *few-places*. The window words it from the numbers (`trouble-texts.ts`).
- **Pairs** (`pairs`): two mods that share at least 5 spots or a passage: spots, cells, regions, passages, plugins and up to 8 hotspots. The base of the questions per pair.
- **On the Mods page.** A column *Trouble* with the grade, the filter *Makes trouble* and the sort *Most trouble first* (only with a report). The opened mod shows the report on its *Trouble* tab (see the side panel below): reason, numbers, partners, the heat map (the cells outside as dots, north up, closed spaces in the list), the pairs it meets at many places with *Decide this pair* (opens the pair in Map collisions), and for every mod that is not *fine* three ways:
  - **Remove.** Switches the mod off in the mod manager through the existing action, after the chain of what it leaves behind ([0113](../adr/0113-what-a-removed-mod-leaves-behind.md)).
  - **Trim.** Hides in the active patch every object of the mod that stands in an open place with another mod, and takes back every broken mesh of paths the mod's plugin wins, in those cells or anywhere else (the safe *take-back* repairs of the Paths page, never ticked ones). Scripts, characters and everything that collides with nothing stay.
  - **Let it win.** Hides the other side at every open place the mod shares with others.
  Both are decisions in the patch, made by `takeEverySuggestion` with the side to keep given instead of suggested (`takeWay` in `trouble-run.ts`): only what may go is hidden, tied-in parts, the game's own objects and places where characters walk stay or are left to the user, decisions by hand are kept. A preview says before anything is written how many objects of which mods go, how many stay, how many places and meshes of paths are concerned; one undo takes the whole batch back while nothing changed since.
- **Stray plugins.** `plugins.stray-in-data` (info, likely, subject the plugin's file): a plugin the game loads that no mod manager deployed and that does not come with the game, is no generated plugin (`generated.rs`) and no plugin of Mod Mallet's own. Said only where the manager deployed at least one plugin, so without a manager's list every plugin would look stray. It names the archives of the same name that no manager deployed, and a switched-off mod that has a plugin of that name. No button: move the files out of `Data` by hand.

### The Mods page and a mod's side panel (`ModsView.tsx`, `mod-drawer.tsx`, `mod-state.ts`)

The page lists the mods like a mod manager (version, state, findings and open places, trouble grade) with a search, the filters *All*, *With problems*, *Makes trouble*, *Switched off* and the sorts *Most problems first*, *Most trouble first*, *Most collisions first* and *Name*. A click on a mod opens it in a **side panel** beside the list (ADR 0121) of about 45 % of the width; the list stays whole beside it in compact columns (name, state, problems); *Escape* or the cross closes it, and the mod stays open even if a filter would hide its row. It replaces the endless expansion inside the list.

- **Head.** Name, version and author, state, the trouble grade, the mod's page, close. A mod switched off whose plugin is still loaded, and the suggestion that it collides widely, are said above the tabs.
- **Tabs** (`tabsOf` in `mod-state.ts`): *Findings* (what was found, then the recommendations; the findings count), *Collisions* (one line per other mod with the kinds and *Decide* in the list of collisions; the number of places), *Overridden* (what of the mod wins or loses against another in file duels and what else covers it), *Dependencies* (only where the load order is known; the strip and the two lists of [Versions, crashes and the toolbox](versions-crashes-and-toolbox.md)) and *Trouble* (only where the scan has a report for the mod). It opens on *Trouble* where the grade is notable or severe, else on the first tab that holds something, else on *Findings*; another mod starts afresh.
- **Long lists** show their first few lines (6 findings, 4 recommendations, 8 collisions, 10 overridden lines) and *Show N more* (`CappedList`).
- The duels of the report reach the page (`duels={report.duels}`), so *Overridden* has the file duels.

### Where the advice about whole mods shows

Among the recommendations (a row whose details open to the advice); on the Mods page as a tag ("Think about removing it", "Many clear places", "Has rooms of its own") and a banner at the top of the mod's side panel; on the Collisions page when the list is narrowed to the mod or a pair with it.

## Rules and limits

- **A scan and the page only read.** An action goes to the mod manager only on the user's click; for Mod Organizer 2 the button states what to do by hand ([Mod managers and actions](mod-managers-and-actions.md)).
- **Colour is never the only sign** of impact, and a row has exactly one primary thing to do.
- **Nothing is hidden by the score.** The weights are a judgement, written in `health.ts`; changing one changes this book. The score says what is left to do, not how many mods a setup has. A finding the user set aside counts not at all, because they have looked at it and decided.
- **Recommendations never count**, and a mod-level suggestion is never a fault. They are info, hint.
- **Mod-level suggestions need a mod manager.** Without one there is no mod to name and none is suggested. Loose files the manager does not deploy because another loose file wins are not seen by *mostly overridden*, unless the manager gives the list of the mod's staged files ([ADR 0049](../adr/0049-the-files-every-mod-brings.md)). References of other mods' records to a mod's forms are not read, so "nothing relies on it" can be wrong for mods that use forms without naming the plugin as master. Whether other mods already bring back what a mod restores is not detected.
- **A mod others build on is never suggested as mostly overridden.** For *collides widely* it can still be switched off, behind the question.
- The score cannot reach 0 and a single severe finding sets the verdict to *crashes likely* whatever the number.
- A scan that could not read everything (`setup.*`) says so, but only in the tooltip of the score's (i).

## Not tried yet, and open

Nothing of the overview as it is now (versions 0.5.0 to 0.7.0) was tried in the game or on a real removal; it was seen with sample data and with the tests.

- The trouble report and its grade thresholds were tested with made-up data only; on a real setup the five biggest troublemakers still have to be read against what the user knows. The grade does not weigh a mod's share of the pairs; a mod that collides with nothing but the game's own plugin counts its spots all the same.
- Trimming takes back paths only through repairs the Paths page calls safe; a broken mesh no safe repair covers is left to the Paths page. A mod that wins broken paths but no collision spot can still be trimmed (the preview then counts only meshes).
- *Remove* is the mod manager's switch-off, not a removal of files; the mod stays in its list.
- A mod graded for lost files only has nothing to trim.

- The health weights were changed for ADR 0097 (doors cut off and broken paths are now "wrong in the game", 6 points, no longer crashes) and have not been compared with a real setup since. The figures in ADR 0045 (about 30 and 38 points) belong to the earlier formula. The score has a test suite (`apps/desktop/test/health.test.ts`, with `arrange.test.ts` for the counts); it checks the rules above, not the weights against a real setup. The weights of the `versions.*` kinds (12 and 20) were set by judgement and have never met a real game update.
- The advice about whole mods was tried on one setup (about 400 plugins, Vortex); no mod there was mostly overridden (the lowest share reaching the game was 84 %) and none duplicated another, so those two checks have never fired on real data.
- The group *After removing* was seen with the sample data in the browser, not yet with a real removal in the app; several reinstalls in a row depend on Vortex queueing its installers.
- Pictures of mods (from Vortex or Nexus) were left out on purpose (ADR 0082). A mod page's own summary of tasks is not on this page.

## How it came to be

- **2026-11-15**, first desktop app: every finding a card, then a report as a three-level task list: one sentence and five numbers, a line per finding with its button, details behind it ([0022](../adr/0022-the-report-is-a-task-list.md)).
- **2026-11-16**: findings offer their options side by side with a button each; the window gets a home page, light and dark themes and the first kit pieces ([0027](../adr/0027-findings-offer-decisions.md)).
- **2026-11-18**: suggestions about whole mods, three kinds, lowest severity ([0043](../adr/0043-suggestions-about-whole-mods.md)). A health score from 0 to 100 with a verdict, computed in the window, and tasks grouped by what to do ([0045](../adr/0045-a-health-score-and-tasks-by-what-to-do.md)); the first formula added hard caps and scored 0 on real setups, and was replaced the same day by saturation and shares one after the other. One job per page: home split into *All games* and an overview ([0048](../adr/0048-one-job-per-page.md)).
- **2026-11-21**: a plugin of a switched-off mod the game still loads is a warning; advice about whole mods gets a tone and says what relies on the mod; switching off is offered for every such mod behind a question ([0061](../adr/0061-switched-off-mods-and-mods-to-remove.md)).
- **2026-11-22**: rows get one shape; crash risks first; groups; done steps fold ([0076](../adr/0076-task-rows-crash-risks-first.md)).
- **2026-11-25**: the task page becomes tiles by category over one list; no initials ([0082](../adr/0082-task-page-tiles-by-category.md)). The summary line of ADR 0076 was dropped in the same change.
- **2026-11-26**: *All games* shows a score for every game, kept in each game's settings ([0048](../adr/0048-one-job-per-page.md), amendment).
- **2026-11-28**: the score follows the page: notes and guesses are no crash risks, the `versions.*` kinds have weights and steps, and counts leave out the findings of duels (and add the duels that wait for a side). The score got a test suite.
- **2026-11-28**: what a removed mod left behind is one group at the top of Tasks, with one step per mod and one question for all; switching a mod off previews what it would leave behind and how each would be taken out ([0113](../adr/0113-what-a-removed-mod-leaves-behind.md)).
- **2026-11-29**: the steps after a removal say "handed on" only until the next scan, a request of more than 50 plugins answers only for its own steps, one installer for two removed mods is taken once, and a reinstall the running extension is too old for offers its update instead of counting as handed on.
- **2026-12-16**: the trouble report of each mod and the pairs that meet at many places, with three ways on the Mods page (remove, trim, let it win), and the stray plugins in the Data folder. The Mods page now gets the duels of the report, which it never received before.
- **2026-12-16**: a mod opened on the Mods page shows in a side panel with the tabs Findings, Collisions, Overridden, Dependencies and Trouble instead of expanding inside the list; long lists are capped with *Show more* (package 7.11).
- **2026-11-29**: decisions on the Paths page reach Tasks and the score: a broken-paths task whose places are all decided says **Decided**, counts half while a repair waits for the patch and nothing once accepted; the group of path findings offers **Look at the paths** instead of the Creation Kit.
- **2026-12-16**: bug round: a hint-confidence warning listed as a recommendation takes nothing off the score; a single note row's button is quiet; a spot decided so that it hides nothing counts as kept, not as waiting.
- **Later**: ADR 0097 lowered doors cut off from crash to wrong-in-the-game and added broken paths; ADRs 0045, 0076 and 0082 still name the earlier weights.
- **2026-12-16**: the Tasks page was dissolved. The overview became the home: *Fix my Skyrim* and *Just fix one thing*, the score, *Next up* (at most five items from the old list, with what a removal left behind first, duels, tools and pinned spots), the old list as a fold, four tiles instead of seven. The menu entry went; links that said "tasks" (score reasons, the version notice, Step by step's "To what is open", All games' tile) lead to the overview. Collisions, duels and tools keep their own pages.
- **2026-12-16**: the Overview fits the window: a compact banner with the two main buttons, what changed as one row that opens, the health and the next steps side by side (each scrolls inside itself), a slim row of ways in; the explanations of the verdict and the share box are ⓘ and tooltips ([0121](../adr/0121-ui-building-blocks.md)).
- **2026-12-16**: the overview is a flex column, so the health and next-steps block keeps its bounded height when the "what changed" row is absent (it used to fall into an auto row and overflow the page).
- **2026-12-17**: *Fix my Skyrim* runs end to end (questions, run, report, check list; see [Step by step](step-by-step.md)); the paths it takes include generated paths rated good.
- **2026-12-17**: audit fixes: the "To decide" tile counts open duels only, so it agrees with the list header and the "Open" tile.
- **2026-12-17**: brought up to date with 0.7.x: the overview as it is laid out now (health and sources left, *Next up* with pinned spots and the check list line right, four plain tiles), the Tasks name dropped from the title and the prose, and the audit fix for the *Decisions* tile.
- **2026-12-17**: books checked against the code after 0.7.1: *Just fix one thing* opens the search palette (it opened the Map every time, because the search had become a button); the Mods sorts and two weights listed.
- **2026-12-17**: trimming a mod takes back every broken mesh of paths its plugin wins, not only those in the cells of the trimmed places, and is offered when the mod has such meshes but no open place.

Where a decision record and the code disagree, this book follows the code: ADR 0022's five numbers and sections, ADR 0043 points 5 and 7 (replaced by 0061 for *collides widely*), ADR 0045's weights for doors and undone navigation meshes and its nine visible steps, ADR 0061's "shown first among the recommendations" (nothing orders it so on the Tasks page), and ADR 0076's summary line and its example of 26 doors that can crash the game.
- **2026-12-17**: on the Mods page the side panel takes about 45 % and the list keeps name, state and problems. In the dependency diagram the arcs of the picked plugins can be pointed at (the arc is highlighted, a tooltip says "A needs B") and clicked (it stays chosen, with a line whose two names lead to their mods); only a click on a name leaves for a mod (`arc-hit.ts`, `DependencyArcs.tsx`).
