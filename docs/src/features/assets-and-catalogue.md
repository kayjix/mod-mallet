# Asset collisions and the catalogue

<!-- Feature book. Describes the app as it is; see docs/src/features/README.md. -->

Scope: Files of two mods for the same thing, decided pair by pair and by ranking, compared side by side on a stage or as text, pictures of meshes, and the catalogue of the game's things.

Decisions this book replaces as the place to read: [0029](../adr/0029-duels-and-a-3d-view-of-single-things.md), [0033](../adr/0033-comparison-stage-and-ranking.md), [0054](../adr/0054-a-catalogue-of-the-games-things.md), [0066](../adr/0066-other-files-compared-side-by-side.md), [0085](../adr/0085-pictures-of-meshes-and-a-faster-relief.md).

## What it is for

Two mods often bring their own version of the same texture, mesh, face or file. The game shows one of them. Which one is the user's taste, and to decide it they have to *see* the two. **Asset collisions** lists the pairs of mods that disagree about files, shows both versions side by side, says why one might be preferable and lets the user pick a side, pair by pair or by ranking mods once ("this face overhaul beats everything").

The **catalogue** ("Assets" in the sidebar) is the other direction: it lists the game's things, such as the steel sword, a guard's helmet or a character's face, with the version each mod brings, shown together, and lets the user pick which version the game shows, whether or not two mods collide over it.

Collisions of *placed objects* are a different page (Map collisions, see [Map collisions](map-collisions.md)).

### Names that are easy to mix up

The sidebar has three entries for the game: **Map collisions** (placed objects), **Asset collisions** (this book: duels and ranking; internal view `assets`, `Compare.tsx`) and **Assets** (the catalogue; internal view `catalogue`, `Catalogue.tsx`). ADR 0048 called the duels page "Assets"; ADR 0054 renamed it. Some texts still use the old names: the overview tile that leads to the duels page is titled "Assets" (`journey-texts.ts`), the one for map collisions "Collisions", and `assets-texts.ts` says "decided under Collisions".

## How it works now

### Duels: how a pair of mods is formed (`crates/mallet-analysis/src/duels.rs`)

The engine gathers the findings about two mods into one **duel** per pair, once per scan (`mallet_analysis::duels`, called from `crates/mallet-engine/src/lib.rs`).

- **Which findings.** By topic: `npcs.face-mismatch` is *faces*; `meshes.retexture-bypassed` is *meshes*; `plugins.contained` is *contained*; kinds starting `assets.` are *textures*, then split by count into meshes, textures and other files (older findings without those counts count whole as textures); kinds starting `objects.` are *objects*. Only findings about two parties (override or pair) count; a finding where a side is unmanaged (no mod manager attributes it) forms no duel.
- **Sides.** Identified by `mod:<source>:<id>` if the mod manager attributes the path, else `file:<path>`; sorted by key, so the duel id is `duel:<firstKey>|<secondKey>`. Plugins of a side are collected only from plugin files.
- **Where the files come from** (`assets.rs`): the analysis looks only at archives a mod manager attributes to a mod and reports files replaced by a loose file (`assets.loose-over-archive`) or by another mod's archive (`assets.archive-over-archive`); both are info. Each finding quotes up to 40 textures and meshes (`PREVIEW_LIMIT`), then up to 400 other files (`OTHER_PREVIEW_LIMIT`). Loose-against-loose is not reported here: the mod manager settles it when it deploys. A loose file no manager owns forms no duel.
- **`ModDuel::files`** lists the files of the pair, `data/` stripped, without repeats, each with its topic by extension (`.nif` meshes, `.dds` textures, else files), and, where a base object's model is the file, the object's name (`BaseObject::name` from `FULL` when the plugin is not localized, else the editor ID) and kind (static, movable, group of objects, tree or plant, furniture, container, door, activator).
- **Order**: by the total count of what they disagree about, most first, then id.

**Suggestions** (`duels.rs`): only two rules exist, tried in this order.

1. *Built on*: if a plugin of one side names a plugin of the other as master, the side that builds on it should win ("made to change it"). If both build on each other, or neither, the rule is silent.
2. *Specialist*: for the pair's biggest topic, each side's share is its disagreements with *any* mod about that topic over all its disagreements. If the shares differ by at least **25 percentage points** (`SPECIALIST_MARGIN` 0.25), the larger wins. A face overhaul whose conflicts are nearly all faces beats a content mod that touches faces in passing.

Otherwise there is no suggestion. LOOT's rules and the size rule of map places are not used for duels. The suggestion only makes a button primary and adds a sentence; the user has the last word.

### Deciding a duel (`Duels.tsx`, `decisions.ts`)

Picking a side (`resolveDuel`, `usePick`):

1. For each finding of the duel that is a collision of objects between two plugins, the losing side's plugin is the one to hide in the patch being edited; the window says "N objects of the other mod go into the patch."
2. Each *resolution* of the chosen side is run through `runAction`. Resolutions exist only where a finding carries a `LoadAfter` action, and **only face findings do** (`faces.rs`). So picking a side in a duel about textures, meshes or other files hands nothing to the mod manager; it records the decision. (ADR 0029 says every action that makes it win is run; in effect that is the face rule alone.)
3. The decision is always recorded, even if an action failed, as a patch decision `duel:<id>` = side 0 or 1 in the patch being edited ([0081](../adr/0081-one-source-of-truth-for-decisions.md), `chooseDuel`); the older `decisions` field in the settings is only read once to migrate into a patch.

The statuses `started`, `installing`, `applied` count as done (`action-outcomes.ts`). `link-missing`, `manager-not-running`, `no-answer` and `wrong-game` stop a run of several duels. Under Mod Organizer 2 every action returns `by-hand`: that is not a failure; the pick shows the step to take there (the face finding's wording, "drag ‹plugin› below ‹after› in the list of plugins on the right"), and the ranking lists the steps of all pairs it decided under its result (see [Mod managers and actions](mod-managers-and-actions.md)).

**Decide again** deletes the `duel:` entry only. It does **not** remove a `load-after` rule already handed to the mod manager (ADR 0029 says it does), and says so: for each rule of the side that was picked, "If your mod manager got the rule to load ‹plugin› after ‹after›, it keeps it: "Decide again" only forgets the choice here. If you no longer want the rule, remove it in your mod manager's list of plugins." Removing it through the link was left out on purpose: the extension does not add a rule that already exists, so the rule may be the user's own.

**Nothing to decide.** If every file of a duel is a non-picture file and every file the two mods disagree about (the topic's count, not only the 400 a finding lists and a comparison reads) came back "the same", the window says so and offers **Nothing to decide**, which records the side that wins now as the decision and runs nothing (0066 point 4). If any differs it says "N of M files differ between the two mods." If all compared are the same but not all could be compared, it says "N of M files are the same in both mods, byte for byte. The other K could not be compared, so Mod Mallet cannot say there is nothing to decide" and offers no button (`sameness` in `compare-files.ts`).

### Ranking (`RankingPanel` in `Compare.tsx`, `rankedSide` in `Duels.tsx`)

The user orders mods by preference. A marker row, **All other mods (N)**, stands for every mod not placed (stored as `"*"`, `OTHERS`), so that one mod can be put below everything else without ordering the rest. In each pair the side higher up wins; a mod not in the list stands at the marker; two unplaced mods decide nothing. The list is `Settings.ranking`, per game, entries are the mod manager's ids (or the side's name when no mod is attached).

One button decides all open pairs the ranking decides, after a confirmation ("This asks Vortex to change the load order for N pairs. Decisions you made yourself stay as they are, and every pair can be decided again later."). It runs `resolveDuel` for each, shows "Deciding… i of N", and stops before the first duel whose answer says the manager is unreachable; what was decided stays. Only duels with no decision are touched. The confirmation text names Vortex and a load order even for Mod Organizer users and for the many duels that send no rule.

The ranking also marks a pair ("Your ranking: X"), counts on the overview tile and is one of the suggestions the learned preferences do not learn back (a decision equal to it weighs a quarter, see [The app around it](app-shell.md)).

### The comparison stage (`Stage` in `Viewer3D.tsx`)

- **One camera for all panes.** Drag turns, wheel zooms, a click on **Reset** restores camera, turning, light and scene. Start yaw 0.6, pitch 0.25, auto-turn 0.5 rad/s, zoom 0.2 to 5, drag 0.01 rad per pixel, pitch clamped to ±1.4. Each pane is its own WebGL2 canvas; contexts are released on unmount.
- **Controls**: **Turn / Stop turning**, **Reset**, sliders **Brightness** (0.3–2), **Light around** (0–360) and **Light height** (−20 to 85), and **Scene**: dark room (default), white room, meadow, forest, cave, snow. The scenes are painted gradients and ambient colours, not game assets. The light direction is relative to the camera.
- **Shading**: ambient plus 0.8 × |n·l| (both faces lit), grey 0.72 if there is no texture, the face tint multiplied for tinted shapes (a face's texture colours its head), alpha test at 0.5 (cut-out only). Skeletons are bones drawn as lines. It does **not** draw normal, gloss, glow or environment maps, shadows, semi-transparency, animation, the game's lighting model or an ENB; effect-only meshes, cameras and empty nodes show nothing.
- **A duel shows at most two panes**, one per side. For the selected file the window asks `filePreview(path)` (every version of the file, textures as PNG up to 256 px, the game's last) and takes, per side, the last version that side's mod provides (the one the game would take of it), the same pick as the comparison of other files (`sideVersionIndex` in `compare-files.ts`); if a side has none, the game's own copy (`original`: from an archive the game brings, `Game::ships_archive`), labelled "‹Name› – the game's original", never a third mod's copy or a loose file no manager knows; without the game's own copy that pane stays empty. A mesh is drawn from `meshView(path, version)` (textures up to 512 px, read through the setup's index). A texture is wrapped twice around a ball (UV sphere radius 50, 32 × 48) and shown flat below it at 256 px.
- Four versions side by side is the catalogue's limit, not the duels'.

### Other files (`compare-files.ts`, `CompareOtherFile.tsx`, `crates/mallet-engine/src/compare.rs`)

Any file of a duel that is not `.dds` or `.nif` is compared as text, picture or script. One call per duel (`compareFiles(paths, folders)`) reads every version: the archives in load order, the loose file in `Data` (up to 64 MiB), and, for the two mods named, the copy the mod manager keeps back (only with a Vortex deployment manifest, inside the staging folder, up to 64 MiB). Under Mod Organizer 2 every switched-on mod's copy is read from its folder, named after the mod. Per version it returns size, date (of the file, or of the archive), the earlier version with the same bytes (`sameAs`), and, where it applies:

- **text** for 13 extensions (json, ini, toml, txt, psc, xml, yaml, yml, cfg, csv, md, log, html), up to 256 KiB (`MAX_TEXT`; longer is cut and says so); a BOM is stripped; a NUL byte means not text; invalid UTF-8 is read byte by byte for old code pages;
- **pictures**: PNG and JPEG up to 4 MiB;
- **scripts**: a `.pex` is read per function with a fingerprint of the instruction count and the source line of each instruction counted from the function's first line, which needs the debug information the Papyrus compiler writes by default; function identity is state, name and kind.

The window names each file by its kind (`kindOf`: script, script source, menu, quest start data, animation, SKSE plugin, plugin in an archive, sound or voice line, lip movement, face shapes, material, picture, settings, SKSE plugin settings, menu texts, text, other), with a badge, what the kind is for and what it likely means when the other mod's version is not used. It then shows, for a verdict: "Both versions are the same, byte for byte. It makes no difference which one wins." or "The two versions differ." with the two texts as a line diff (LCS up to 4,000,000 cells, three lines of context, "N lines the same"), the two pictures, or the functions that differ, exist on one side only, or work the same. Scripts without debug information say they carry no function names. Anything else (a DLL, `.hkx`, `.swf`) shows facts and the verdict only. Engine reads only.

### Pictures of meshes (`thumbnail.rs`, `raster.rs`; `mesh-thumbs.ts`, `mesh-thumb.tsx`)

A list of meshes shows each as a small picture.

- **The engine draws them** (`mesh_thumbnails`): a software renderer, orthographic, textured triangles, a depth buffer, a transparent background, 2 × 2 supersampling (`SUPERSAMPLE`), at most 2,000,000 triangles, alpha test at 128. Camera yaw 0.6, pitch **0.3** (the 3D viewer starts at 0.25), the viewer's light (35° around, 40° up), shade `0.42 + 0.72·|n·l|` (the viewer's formula differs slightly). A texture is the material file's (`.bgsm`/`.bgem`) first, else the shape's own, decoded at no more than **128 px** (`TEXTURE_SIDE`). No face tint, no normal maps, no bones. The window asks for 112 px (`THUMB_SIDE`).
- **Cache**: store namespace `mesh-thumbnail`, key `side|path|version`, fingerprint `r1|<setup fingerprint>` (`RENDERER` is bumped when the renderer changes). Failures and gaps are cached too. Nothing evicts rows no one asks for again, and the setup fingerprint hashes the game's `Data` folder as one entry, so a replaced loose mesh may keep its old picture until another watched file changes.
- **A mesh without picture says why** (`MeshGap`): missing, unreadable, skeleton, only effects, nothing to see, surfaces Mod Mallet cannot draw yet. The list shows a sign with the reason as tooltip.
- **The window asks lazily** (`ThumbQueue`): a slot asks when it comes within 160 px of the view; 6 pictures per call (`BATCH`), 2 calls at once (`PARALLEL`), newest first; a slot scrolled away before its turn is withdrawn; answers are kept 5 minutes, at most 600; a failed call forgets its keys so they are asked again. A shimmer stands in meanwhile.
- **Used in two places only**: the file rows of the duel page (the game's version) and the version rows of a catalogue thing. The catalogue's item list has no pictures.
- `BSLODTriShape` is read as the `NiTriShape` it extends. About 94 % of the meshes of the reference setup draw.
- **The relief's textures** (the map's 3D ground, shared work of this ADR): read through the setup's index; textures asked for at 1024 px or more and whose finished picture is at least 2,000,000 characters (`KEPT_FROM`, `KEPT_FROM_LENGTH`) are kept between runs in namespace `lod-texture` (key `world|path|max_side`, fingerprint `p1|<setup fingerprint>`). The map is described in [Map and the world in 3D](map-and-world-view.md).

### The catalogue (`crates/mallet-game-bethesda/src/catalogue.rs`, `crates/mallet-engine/src/catalogue.rs`, `versions.rs`; `Catalogue.tsx`)

**What is read.** From every active plugin, in load order, the top-level groups of 22 record types: weapons, armour, armour addons, ammunition, characters, outfits, leveled items, keywords, races, books, potions, ingredients, keys, soul gems, scrolls (`SCRL`, not in ADR 0054's list), other things to carry, furniture, containers, doors, activators, plants and lights. The version the game uses wins; `changed_by` lists the later plugins; a deleted record disappears. Unreadable plugins are skipped silently. Names are `FULL`; for localized plugins from the string tables, in the window's language where the setup has it (tries the language's own files, then English, then any available), else the editor ID.

**It is a fact of the setup, never a finding, and not part of a scan.** It is read when the page opens (and again when the scan time or the language changes), kept in memory as one entry keyed by game, directory, language and setup fingerprint, and **not stored on disk**. On the reference setup (397 plugins) it holds about 22,800 things and 1,260 outfits and takes 8 to 10 s the first time (ADR 0054's figure; not re-measured).

**Which games.** Games with `has_catalogue()`: the Skyrim family (Skyrim SE/AE, VR, LE, Enderal SE) and, since [0092](../adr/0092-closing-gaps-in-the-games-matrix.md), Fallout 4 and Fallout 4 VR (with their own slot table and categories). Other games show a note that they have none. Oblivion Remastered shows "not drawn here" on both pages, because its meshes and textures are drawn differently.

**What a thing is.** Weapons by the game's weapon-type keyword (`WeapType*`), else the animation byte of `DNAM`, else "Other weapons"; worn things by the body slots they cover (body before head, hands, feet, shield, jewellery, else other worn); material from the keyword (`WeapMaterial*`, `ArmorMaterial*`) without prefix and a trailing Heavy or Light. **Playable things only** (the playable flags drop a creature's claws and skin), characters only if unique (`ACBS` flag 0x20) and with a face of their own (not borrowing another's appearance), and only things with at least one model. A character's model is its face mesh; an armour's are its ground model first and then each addon's model (the first male model per addon). **Variants** (enchanted weapons and armour, which name the plain one as template) are counted at the root, up to eight levels, not listed ("N variants look the same, such as enchanted ones").

**Sets are the game's outfits** (`outfits`): what is worn, with leveled lists expanded to all entries (depth ≤ 8), restricted to listed things; the weapons the characters who wear the outfit carry by default (carried items and leveled lists expanded), most common first, at most 12 (`MAX_OUTFIT_WEAPONS`); an outfit with nothing listed is dropped. Sets are never put together by hand.

**Versions** (`asset_versions` in `versions.rs`). The thing's files are its models plus the textures every copy of every model names (plus the face tint for a face), at most 40 files (`MAX_FILES`) from `meshes/`, `textures/` and `materials/`. A *version* is where copies come from: `game` (the game's own archives), `mod:<folder>` (the mod's archive, its loose deployed files, or its loose files kept back in the staging folder), `archive:<name>` (an archive no manager knows, e.g. Creation Club) or `loose` (loose files without a mod). `shown` counts the files whose copy the game uses (a loose file wins over any archive; a later archive over an earlier). Versions are ordered by most shown files, then the game, then id. The engine opens files in the staging folder (up to 64 MiB), only those of the thing looked at, only to show them. The sources are indexed once per setup.

**Picking a version.** A **Put into the game** button appears on a version when the engine produced a `choice`: an action `FileOverrides {files, leave_out, provide}`. `files` are this version's files it can win (its own loose copy in staging, or its archive is the last holding the file); `leave_out` are the other mods with a loose copy of those files; `provide` is the chosen mod itself if it has loose copies. No choice is offered if nothing is in the way (already shown, or the copy lies only in an archive a later archive covers: overrides cannot help there; only plugin order would). The action is run like any other (see [Mod managers and actions](mod-managers-and-actions.md)): Vortex adds the files to the overrides of the other mods and takes them out of the chosen mod's, then deploys. Hint: "Vortex leaves these files out of the other mods that bring them and deploys again. Only this thing's files change; you can take it back here or among the file conflicts in Vortex." Under Mod Organizer 2 the engine finds no mod's loose copies (it reads Vortex's manifest and staging folder only), so no choice is offered there at all.

**Remembered.** If, and only if, the status is exactly `applied`, the choice is kept in `Settings.asset_choices` (thing → version id). After that the versions are read again, at once and after 1.5, 5 and 15 seconds, until the chosen version shows in full (`catalogue-refresh.ts`): Vortex deploys after it answers. It feeds the "your choice" label and the **Chosen by you** filter. **Take the choice back** appears when a choice is remembered and the engine built a reset (every loose copy of the thing's files provided again); a change made in Vortex's own editor is not seen. A thing decided by file override and a duel of the same two mods can disagree; no code reconciles them (the override wins for its files).

## What the user sees

### Asset collisions (sidebar "Asset collisions")

Two tabs, **Pairs** and **Ranking**. Three columns on the Pairs tab:

- **Left, the pairs.** "N open · M decided" (and the patches the decisions live in), a search field ("Search mods or objects"), the checkbox **Show decided ones** (off by default), and the duels in groups **Faces**, **Textures**, **Meshes**, **Other files**, each collapsible with its open count. A duel's group is its first topic among the four, else the topic of its first file. A row shows both mods' names (decided winner and ranked side marked) and the topics ("34 faces", "N files"). Below, a line "N pairs of mods place objects in the same spots; that is decided under Collisions." with **To the collisions** (duels with only objects or contained plugins are not listed here). There is no filter by topic any more; the grouping replaces it. The list opens on the pair the user came from, else the first undecided one. When all are decided a note says so and lists them.
- **Middle, the pair.** Head "NameA ⚔ NameB", the object's name and kind tag, the stage, then for a texture the flat pictures, the sameness line (other files) and the **decision area**: two buttons "‹Name› wins" (the decided or suggested side is primary, with "✓" when decided), the ranking mark and the suggestion's sentence, **Decide again**, the results of actions and **To the patch** if objects went in.
- **Right, "What they disagree about".** Every file with a small picture (a mesh picture; a texture's 256 px preview; the kind badge for other files), the object's name or the file name, object kind and topic, and the path; normal, gloss and glow maps are hidden unless ticked ("Show normal, gloss and glow maps (N)"). "and N more files" or, for a report from before file names were kept, "This scan is older and names only a few of the files. Scan again to see all of them."

**Ranking** tab: the ordered list (move up, move down, take out), the marker row, **Not placed yet** with its own search (each mod with its number of pairs, **↑ prefer** and **↓ put last**), the hint "Put the mods you like best at the top. In every pair, the one higher up wins…" and the button **Decide N open pairs by the ranking** with its confirmation.

### Assets (sidebar "Assets", the catalogue)

- Header tabs for what to list: **Characters**, **Weapons** (opens here), **Armour & clothes**, **Items**, **Other**.
- Left: a search ("Search by name…"), **From** (Everything, Chosen by you, Only the game unchanged, Creation Club, Added by mods, Changed by mods, then each mod with its count), and **Arrange** as **By kind** (for characters **By race**), **By material** (weapons, armour) or **As sets**. Sections are collapsible and rows come 150 at a time. A row shows the name, the mod that brings it, "✎ n" for changed by n mods and "✓ your choice". A set shows its body piece's name (or the internal name in words), pieces, weapons and wearers.
- Middle: a thing's title, **Which model** (on the ground / worn; for a character just the face), the stage, and **Versions**: at most **four** tick boxes at a time (`SIDE_BY_SIDE`; the first four pre-ticked, the rest disabled until one is unticked), each with a small picture of that version's mesh, its name, "N models and M textures", "in the game" or "k of n in the game", "your choice", and **Put into the game**. A set shows every worn piece's first model plus at most two weapons (`STAGE_WEAPONS`) and the lists "Worn" and "Carried".
- Right: kind or race, material, where it comes from (game, Creation Club or mod and plugin), changed by (in order), the internal name, variants, "Wears" or "Part of these sets", and the model paths.

## Rules and limits

- **Everything here reads.** Only picking a side, a ranking decision and **Put into the game** can reach the mod manager, on a click, as actions.
- **A decision is for the pair or the thing, not for all files.** The ranking and a duel are decisions between two mods; a catalogue pick is a file override for *this thing's files only*. A rule between the two mods would move every other file they share.
- **Face duels are the only ones that send a rule.** For other duels the decision is Mod Mallet's record; the game shows what the load order and the manager's own rules say.
- **Not drawn**: see the stage's list. What is drawn is close to the game, not the game. The stage is not a renderer of the world.
- **Caps**: 400 other files per finding and per comparison call (`take(400)`; "nothing to decide" is not claimed then), 40 previews of textures and meshes per finding, 40 files per catalogue thing, text 256 KiB, pictures 4 MiB, staged and loose files 64 MiB, four versions on the stage, two panes per duel, 12 weapons per outfit, 22 record types; paths with `..` or outside the staging folder are refused.
- **Left out of the catalogue**: variants, unplayable items, non-unique characters and those that borrow another's face (they appear through outfits), things without a model, other record types (spells, shouts, trees, statics, magic effects), inactive plugins, the body and worn outfit of a character (a face only).
- **Names** of localized plugins that lack a table fall back to the editor ID.
- A catalogue read is memory only; a changed setup or language re-reads.

## Not tried yet, and open

- **Never tried in the game or in a real Vortex, as far as the repository says**: picking a catalogue version (the file-override request, extension 0.7.0, now 0.9.0 and exactly matched), and the load-after rule of a face duel. ADR 0085's timings (7 to 35 ms a picture, relief 2.3 s → 1.6 s → 0.4 s) were measured on the user's machine and not re-measured.
- **Mod Organizer 2**: the catalogue reads plugins and versions from the real `Data` folder and Vortex's manifest only, so mods' things, loose copies and names are not found and no choice is offered. (A choice that came back `by-hand` would rightly not be remembered: whether the user made the change is not known until the versions are read again.)
- **Suspected bugs** (from reading; none run):
  - "Nothing to decide" with no winner on the topic records side 0.
  - A duel's decision area reads like more happens than does: "wins", the ranking's confirmation naming Vortex and load order.
  - Texture previews of duels (`file_preview`) open archives per call instead of using the setup's index (ADR 0085 point 5 says every texture of the 3D viewer does).
  - `duels.rs` attributes a resolution to side 1 when its plugin belongs to a third mod.
  - A set is offered under every group tab, including Items and Other.
- Open by choice: ENB settings are not translated into the stage's light; object names of localized plugins; a character's body; an exact match of the catalogue to Fallout 4's records beyond what was added in 0092.

## How it came to be

- **2026-11-16**: findings about two mods become **duels** with a suggestion (built on, specialist) and one decision per pair; meshes and heads of the user's setup are drawn in 3D, one thing or two side by side ([0029](../adr/0029-duels-and-a-3d-view-of-single-things.md)). The same day: a comparison view in three columns, one stage with one camera, scenes, textures on a ball, and the **ranking** with a marker for unplaced mods and a "decide all" button ([0033](../adr/0033-comparison-stage-and-ranking.md)).
- **2026-11-18**: the comparison stage becomes a page of its own next to the map, the ranking its second tab ([0048](../adr/0048-one-job-per-page.md)).
- **2026-11-19**: a catalogue of the game's things read from the plugins, versions from every place a file can come from, a pick as a file override; the sidebar says *Map collisions* and *Asset collisions* and *Assets* is the catalogue ([0054](../adr/0054-a-catalogue-of-the-games-things.md)).
- **2026-11-21**: other files are compared side by side: text, pictures, Papyrus functions, "nothing to decide" for identical files ([0066](../adr/0066-other-files-compared-side-by-side.md)).
- **2026-11-25**: pictures of meshes drawn in the engine and cached; the relief reads textures through an index and keeps the large shared ones ([0085](../adr/0085-pictures-of-meshes-and-a-faster-relief.md)).
- **Later**: Fallout 4 gets a catalogue ([0092](../adr/0092-closing-gaps-in-the-games-matrix.md)); decisions live in the patch being edited ([0081](../adr/0081-one-source-of-truth-for-decisions.md)).
- **2026-11-28**: the stage and the comparison of other files pick the same version of a side (its last); "the game's original" is only the game's own copy; "nothing to decide" only when every file was compared; "Decide again" says the rule stays; a catalogue choice is read again until it shows; under Mod Organizer a pick's steps are shown, not counted as failures, and the versions of a file come from the mods' folders. The unused duel cards (`Duels`, `DuelCard`, `DuelLine`, `collisionWinner`) and their texts were removed.

Where a decision record and the code differ, this book follows the code: ADR 0029's "runs every action that makes it win" and "rules already handed to Vortex are removed" and its "who wins each topic now" (no longer shown), "no alpha" (cut-out alpha exists); ADR 0033's "filterable by topic" (grouped now) and its stage controls (also Turn/Stop); ADR 0048's name "Assets" for the duels page; ADR 0054's "only the Skyrim family", its record list (plus scrolls) and its "extension 0.7.0" (an exactly matching extension is required, the link then says *link missing* with an install button); ADR 0085's "every texture of the 3D viewer through an index" (not the duel previews) and the viewer's starting angle (the renderer uses 0.3 against 0.25).
