# Decisions, patches and the plugins Mod Mallet writes

Scope: One source of truth for decisions, patches as mods of their own that say what they decide, hiding through Base Object Swapper, the plugins of moves and paths, sharing a patch in parts, and learned preferences.

Decisions this book replaces as the place to read: [0025](../adr/0025-patches-through-base-object-swapper.md), [0053](../adr/0053-shareable-patches-in-parts.md), [0060](../adr/0060-objects-moved-a-little-through-a-plugin.md), [0070](../adr/0070-several-patches-that-say-what-they-decide.md), [0081](../adr/0081-one-source-of-truth-for-decisions.md), [0086](../adr/0086-preferences-learned-from-decisions.md), [0117](../adr/0117-objects-of-the-game-brought-back.md) (what the plugin of moves takes back).

Related books: [Map collisions](map-collisions.md) (spots, passages, stacked doors: where most decisions are made), [Working in the 3D views](3d-interaction.md) (the move mode), [Paths characters walk](paths.md) (what the plugin of paths holds), [Mod managers and actions](mod-managers-and-actions.md) (how an archive reaches the mod manager).

## What it is for

The user decides hundreds of things on many pages: which side of a collision goes, which object is hidden or moved, which mod's file wins, which paths are repaired. Each decision should hold on every page that shows the same thing, be taken back from any of them, and end up in the game without Mod Mallet touching anyone's mod. A *patch* is such a set of decisions with a name: written as an archive, installed by the mod manager as a mod of its own, switched off there to undo all of it, and passed on to others like any patch with options on Nexus.

## How it works now

### Where decisions live: the patch book

- **Settings, per game.** `%APPDATA%\mod-mallet\settings.json` (`crates/mallet-engine/src/settings.rs`), under the game's entry, holds `patchBook` (`PatchBook`, `crates/mallet-core/src/patch.rs`): the patches in their order, which one is `active` (being edited), and three things that belong to no patch: `pins`, `leftOnPurpose` and `hiddenWith` (ADR 0102).
- **A patch** (`BookPatch`) has a fixed `id`, a `name`, the name it is still installed under where it was renamed since (`installedAs`), an `author` (none for the user's own), a `version`, where it was loaded from, whether it is someone else's (`foreign`), whether it is switched `off`, its `decisions` (key → value) and the keys that are `unticked`.
- **The keys** are those the pages use:

| Key | Value | Written by |
|---|---|---|
| `<finding id>` | a collision as a whole: the plugin whose objects go, or null to keep both | Map collisions, Patch page |
| `spot:<finding>\|<parts>` | the plugin that goes, null, or `keep:<plugin>\|<id>` for stacked doors merged into one | Map collisions, Go through it, passages, door panel |
| `object:<plugin>\|<id>` | a plugin: hidden on its own; null: shown again | object cards, wand, part lists |
| `move:<plugin>\|<id>` | JSON `{dx, dy, dz, rz, at, cell}`, whole game units and degrees | move mode |
| `restore:<plugin>\|<id>` | JSON `{from, by, name, model, off, at, rot, scale, now, cell}`: the plugin whose version of an object of the game comes back, the plugin whose change it takes back, and how that version places it (ADR 0117) | passages (keeping a side or the game's version), the object card |
| `repair:<navmesh>` | a repair over hidden objects chosen by hand (JSON of place and point) | "Repair the paths" |
| `norepair:<place>` | the patch's own repair of a place turned off (`cell:<editor id>` or `<world>\|x,y`) | Patch page |
| `pathfix:<navmesh>` | `leave`, or JSON of a repair between mods | page Paths |
| `pathedit:<id>` | JSON of an edit by hand (`PathEdit`) | path tools |
| `duel:<duel>` | the side picked, `"0"` or `"1"` | Asset collisions, ranking |

  A passage decided as a whole is its spots' `spot:` keys plus `object:` keys for parts no spot names. A merged door's new target (its teleport) is not stored: it is worked out from the `keep:` decision when the patch is written (`withDoorMoves`, `doors.tsx`). Pins (`pin:`) are kept in the book, in no patch.
- **What counts** (`countedPatches`, `apps/desktop/src/book.ts`): the ticked decisions of every patch that is switched on, first the patches by someone else, then the user's own, each in the order of the book, and the patch being edited last whether it is switched on or not. On the same key the later wins, so the views always show what the user is editing.
- **A page's change** (`withChange`, `book.ts`; `setPatchChoices` in `App.tsx`): a key changed or added goes into the patch being edited and is ticked there; a key taken away is removed from the patch being edited and only unticked in any other patch that still makes it. Pins of a place that is now decided are dropped, with a note. The book is saved shortly after each change and when the window closes.
- **Moving in from older settings.** The old `patchChoices` become the first patch, "Mod Mallet Patch", the first time the book is read (`bookFromChoices`); duel picks kept in the settings before ADR 0081 move once into the user's first patch and leave the settings.

### One answer for every page: the decisions snapshot (`decisions.ts`, ADR 0081)

What the decisions mean is answered in one module, for a snapshot of the book, the report's spots and passages, the switched-off plugins and the findings set aside (`snapshotOf`). The window makes it once per change of the book or the report and hands it to every page (`useDecisions()`); every page keys what it derives on it, so all open pages redraw together. It offers:

- `isHidden(object)`, `hiddenKeys`, `hiddenObjects`: what is hidden;
- `hiding(object)`: why (on its own, by a spot or its whole finding, by doors merged into another, by a passage decided as a whole) and which patches make that decision;
- `waits(object)`: whether a decision that waits for a switched-off mod (ADR 0061) would hide it; such decisions are split off before anything else is worked out;
- `decisionOf(spot)`, `decisionOfPassage(passage)` (with its exceptions: a part shown again on the side that goes, or hidden by hand on the side that stays);
- `show(objects)`, `hide(objects)`, `move`, `keepSide`, `leftoversOf`: changes, a door of stacked doors always through the door decision;
- `duels` and `patchesOf(key)`: the file choices that count and the patches that make a decision;
- `pathDecision`, `editPaths`, `undoPathEdit`: the paths' decisions;
- `whatIf(choices)`: the same world with other choices, for pages that ask before they change anything.

Decisions about findings set aside hide nothing. Pages may compute a change of several steps with the pure functions of `patch.ts`, but read what is hidden only from the snapshot. `apps/desktop/test/decisions.test.ts` replays sequences across pages through the same functions.

### What a patch writes

When a patch is installed or its archive written, the window builds it from its ticked decisions that do not wait (`writtenPatch`, `patch-book.ts`): its parts (objects to hide, grouped), its moves (with the teleports of merged doors), its repairs of paths (every place where it hides something unless turned off with `norepair:`, the `repair:` choices, the doors to re-attach, the `pathfix:` and `pathedit:` decisions) and its manifest. The engine (`create_patch`, `crates/mallet-engine/src/actions.rs`; `patch_files`, `crates/mallet-engine/src/patch.rs`) writes one archive:

```text
%LOCALAPPDATA%\mod-mallet\patches\<name>.zip
  parts/<name> - <plugin> - <against>_SWAP.ini   one per part (plugin names without extension)
  plugins/<name> - Mod Mallet Moves.esp           when it moves objects or merges doors
  plugins/<name> - Mod Mallet Paths.esp           when it changes paths
  fomod/info.xml, fomod/ModuleConfig.xml          the installer
  mod-mallet-patch.json                           the manifest, not copied into the game
```

- **Names.** `archive_name` keeps letters, digits, spaces and `-.'()&+`, cuts to 48 characters, and falls back to "Mod Mallet Patch". Two parts that would get the same file name get " (2)".
- **The swap files** (`part_ini`, `crates/mallet-game-bethesda/src/swap.rs`): comment lines first, `; mod-mallet-patch: <name>`, `; author:`, `; version:`, `; plugin:`, `; against:`, so every installed file says what it belongs to; then `[References]` and one line per object, `0x<id>~<plugin>|0x3B~Skyrim.esm`: the object swapped for the game's invisible marker (`XMarker`). Lines are sorted and unique; a plugin name must end in `.esp`, `.esm` or `.esl` and contain none of `| ~ [ ]`.
- **The installer** (`crates/mallet-format-fomod/src/write.rs`): one page "Parts", one group "Mods the patch changes" in which any number may be chosen; each part an option such as "Roads.esp (for Town.esp)", described as "Hides N objects of X where they collide with Y", *recommended* (ticked in advance) when its plugin and its `against` plugin are active, else *not usable* (greyed out). The two plugins are files the installer always installs, so a patch is switched on or off with everything it does.
- **The manifest** (`PatchManifest`, format 1): name, author, version, every ticked decision by key (waiting ones included, pins not), the plugins and the mods it touches. A file choice cannot travel in an archive (it is a rule in the mod manager, and a patch carries no one else's files); it is kept in the manifest, and installed without Mod Mallet it does nothing.
- The zip is stored uncompressed with fixed dates, written to a temporary file and renamed.
- **Refused**: a patch with nothing to hide, move or repair; moves or paths when the setup is not known. Parts that hide nothing are dropped; an empty name becomes "Mod Mallet Patch".

### Hiding through Base Object Swapper (ADR 0025)

- Base Object Swapper, a widely used script extender plugin, reads every `*_SWAP.ini` in the data folder when the game starts and swaps the base object of each placed object a line names. A swap to the invisible marker hides the object: not drawn, not solid. No record of any plugin changes, saves are not changed, and removing the patch brings every object back.
- Read in its source: lines for the same object from several files are all kept, and the file read last wins; a line that swaps an object for its own base object is accepted and shadows the earlier lines.
- Games: Skyrim Special Edition, Skyrim VR and Enderal SE (`Game::has_object_swapper`). Base Object Swapper itself is found as `SKSE/Plugins/po3_BaseObjectSwapper.dll`, also in Mod Organizer's folders; without it the patch page says so.
- **The scan reads the patches in the game** (`installed_patch`, `crates/mallet-engine/src/lib.rs`): the `*_SWAP.ini` files (up to 4 MiB each) in the game's `Data` folder that start with Mod Mallet's description, plus the old single file `ModMallet_SWAP.ini`, read as a patch without parts. Parts are joined by patch name into `ScanReport.installed_patch` (`InstalledPatch`: the objects, the patches with their parts, the mod they came with). The objects swapped for the marker become facts (`hidden_objects`) for the checks of paths. Swap files written by others are not read.

### The plugins Mod Mallet writes (ADR 0060)

- **The writer** (`crates/mallet-formats-bethesda/src/plugin_write.rs`) knows nothing of what records mean. It writes a `TES4` header (format 1.71, form version 44, the author "Mod Mallet", a description, the masters) and nests records as a plugin needs: interior cells in blocks and sub-blocks by the last digits of their number; exterior cells in their worldspace's children, the persistent cell first, then blocks of 32 and sub-blocks of 8; each cell's records in its persistent or temporary children (`PluginBuilder::add_to_interior`, `add_to_exterior`, `add_top_level`). Records are written uncompressed. Fields over 64 KiB are announced by an `XXXX` field. At most 254 masters; a form ID naming a plugin not among them is refused. The plugin is flagged light where the game knows light plugins and its own new records fit, which a plugin of overrides only always does. Names are written as text, not localized; characters beyond Latin-1 become `?`. Round trips through the repository's own reader and a property test check that anything written reads back undamaged.
- **Which games**: Skyrim Special Edition and Enderal SE (`Game::writes_plugins`); every other game refuses with a reason.
- **The plugin of moves** (`mallet_game_bethesda::moves::build`): for each move, the version the game uses of the object, its cell and, outside, its worldspace, found in the load order without any of Mod Mallet's own plugins of moves or paths; outside only the blocks around where it stood are read, inside the cell is found by its editor ID. Each is copied with every form ID rewritten for the plugin's masters; only the object's position and rotation (`DATA`) change. A turn is applied to the placement matrix (`Rx(−x)·Ry(−y)·Rz(−z)`) from the world's side and turned back into angles. The teleports of merged doors are written into the same plugin (`XTEL` of the door at the other side, ADR 0067). Masters: the plugins whose versions are copied, every plugin those refer to and the target door's plugin, in load order.
- **Versions taken back** (ADR 0117): a move may name a plugin (`ObjectMove::restore`, from the `restore:` decisions, merged with a move of the same object in `withRestoreMoves`). Every version of such an object is read; the copy of the winning version takes the placement fields from that plugin's version: base (`NAME`), enable parent (`XESP`), size (`XSCL`) and position (`DATA`), missing ones removed, and whether it is switched off. Everything else stays as the winner has it. Where the winner deletes the object, the version taken back is copied whole. A version taken back never deletes: a deletion becomes switched off. A version taken back alone carries no paths (`made_moves`). Refused as not found where that plugin has no version of it. The views draw it from the decision (`areaWithRestores`), and the patch page lists it among the moves: "The game's Bridge01 brought back, as it was before Lux Via".
- **Fields are copied only where it is known which bytes are references** (`layout`, per record type and field of `REFR`, `CELL`, `WRLD`, including scripts `VMAD`, `XLKR`, `XTEL`, `XLOC`, a worldspace's large references `RNAM`, and the cloud model `MODL`/`MODT` of Solstheim). An unknown field refuses the object and names the field. A worldspace's offset table (`OFST`) is left out; names (`FULL`) of localized plugins are written from the string tables, English first, and an object whose name cannot be found is refused.
- **Refusals of a move** (`MoveRefusal`): not found (the object, its cell or world is not where the move says, or a form ID cannot be named), gone (deleted or initially disabled), unless a version is taken back, an unknown field, a name not found, another game.
- **The plugin of paths** is described in [Paths characters walk](paths.md#the-plugin-of-paths). Both plugins copy the winning cell as the game has it without any of Mod Mallet's own plugins (they are known by their name endings, `is_own_plugin`): a new plugin never copies from an older one of either kind, so the plugins of moves and paths of a patch written anew after it was installed never become each other's masters, and Mod Mallet's own plugins count as no patch between two mods when the scan looks for plugins that build on both (ADR 0100).

### Installing, switching off, Mod Organizer

- **Installing** is an action on the user's click only: `HideObjects { patch }` (`hide-objects`) writes the archive and asks Vortex through the link to install it (`Link::install_archive`, which accepts archives only from Mod Mallet's own folder). It is refused where the game has no Base Object Swapper and the patch hides something. Vortex names the mod after the archive; Mod Mallet finds a patch's mod again by that name (`patchMod`) and shows whether it is in the game, switched off or not installed yet (`stateOf`). A patch renamed while it is installed keeps the name it is installed under (`installedAs`, `apps/desktop/src/patch-names.ts`): it is looked up, and written again over the same mod, under that name until that mod is gone, so a rename never leaves a second copy of its plugins in the game. A new name is made unique by what its archive would be called (`freeName`), counting the names patches are still installed under.
- **Switching off and on** are `DisableMod` / `EnableMod` with the patch's mod; switching off also stops the patch from counting here, switching on makes it count again; its decisions stay.
- **Under Mod Organizer 2** actions are left to the user (`ByHand`): installing writes the archive and says "Mod Mallet wrote the patch to … Install it in Mod Organizer with "Install a new mod from an archive", tick the new mod, then scan again."
- The older separate `Mod Mallet - Moves.esp` and `Mod Mallet - Paths.esp` are no longer written: their actions (`MoveObjects`, `RepairPaths`) and commands (`create_moves`, `create_paths`) are gone, and moves and repairs reach the game only inside a patch. Where those old mods are still on, the patch page offers to switch them off once the patch that took over their moves and repairs is installed.

### Patches that disagree (`conflictsOf`, `patch-book.ts`)

Two patches that count disagree where they decide the same key differently (a spot, an object, a move, a duel), or decide the same spot through different keys with another result. In the game both apply: Base Object Swapper hides whatever either hides, and of two plugins that move or repair the same thing the later wins, while Mod Mallet's views show the patch being edited winning. The page lists each pair with the places. Where the losing patch is the user's own, "Keep «name»" settles it by taking the winning decision into it. A patch by someone else is never changed; the way out is switching one of the two off. The compatibility patch that would settle it in the game comes later.

### Loading a patch (`crates/mallet-engine/src/patch_archive.rs`)

"Load a patch…" reads an archive (zip natively, others through 7-Zip; at most 64 MiB, files at most 8 MiB). With a manifest, the patch is added to the book as it is, with its author: one with an author counts as someone else's, one without comes back as the user's own and becomes the one being edited. A manifest of an unknown format is refused ("made by a newer Mod Mallet"). Without a manifest, each hidden object of its swap files becomes an object hidden on its own. Nothing is installed by loading. A patch by someone else is changed only by making it one's own ("Make it mine").

### Preferences learned from the decisions (`preferences.ts`, ADR 0086)

- **Evidence.** Every decision that kept one mod against another is a vote: a duel's pick (for each of its topics), a collision decided as a whole, a spot decided on its own, stacked doors merged (the kept door's mod against each mod whose doors go). The spots of one passage count together as one vote. Objects hidden on their own and decisions to keep both say nothing. Votes come from every patch of the user's own, switched on or off, the patch being edited winning where two decide the same; patches by others do not count.
- **Weights.** A decision that agrees with a suggestion (the size suggestion of a spot or passage, a duel's reason, the ranking) weighs a quarter; one made by applying a preference weighs nothing.
- **Preferences**, by mod name as the mod manager shows it, per topic (meshes, textures, faces and characters, other files, places and buildings): a *favourite* is a mod kept in at least 5 weighted decisions, at least 80 % of them, against at least two other mods; a *pair* is one mod kept over another over all topics by the same thresholds. Rules the user sets ("Always prefer …", for a topic or all, over every mod or one) count too. A pair goes before a favourite, a rule the user set before one learned; equally strong ones that pull both ways decide nothing.
- **What can be decided**: duels about files and spots of two mods' plugins. Stacked doors are left to the door panel. A spot where characters walk on what would go stays open.
- **Kept** per game in the settings as `preferences` (`PatchPreferences`): learning on or off, the rules set, the answers to offers (applied, later, never) and which decisions applying a preference made. What is learned is not kept; it is read again from the decisions whenever they change. Nothing leaves the machine.

## What the user sees

1. **"Decisions go to: Patch X ▾"** in the sidebar's foot, on every page (the shell draws it; see [The app around it](app-shell.md)), with a quick switch to another patch or a new one.
2. **The patch page.** On the left the patches: name, author, state (in the game, switched off, not installed yet), number of decisions, the one being edited marked "editing"; *New patch* and *Load a patch…*. On the right the chosen patch:
   - what it does in a sentence, its state, and its buttons: *Install in Vortex* / *Update in Vortex*, *Switch off* / *Switch on*, *Duplicate* (the copy becomes the one being edited and the original is switched off here), *Make it mine* (others' patches), *Only write the archive* (with *Open folder*), *Rename*, *Forget all decisions* (with a question and an undo right after), *Remove*; "You are editing this patch: what you decide anywhere in Mod Mallet goes into it.";
   - the mods it touches with their number of decisions, marking those not installed or switched off ("You don't have X; its N decisions in this patch do nothing");
   - its decisions, grouped (places where mods collide by pair, objects hidden on their own, moved objects and merged doors, repaired paths, file choices; a spot of stacked doors whose choice hides one plugin's doors so that one is left is listed as doors merged, as `mergedBy` reads it everywhere else), each said in plain words, with a tick, a menu to move or copy it to another patch, and a link to where it was decided; the page draws no 3D;
   - "Paths repaired by the patch itself", a tick per place;
   - "Patches that disagree", with *Keep «name»*;
   - notes where needed: Base Object Swapper missing; a patch in the game that Mod Mallet does not list yet (*Take it into Mod Mallet*); an old separate mod of moves or paths still on (*Switch the old mod off*).
   A page opened from an entry of a patch shows "← Back to …" the patch; back and forward buttons sit in the sidebar (see [The app around it](app-shell.md)).
3. **Everywhere else** the decisions show as they count: an object hidden on the map is hidden in Map collisions, Go through it and the patch, and can be shown again from any of them; the object card says why it is hidden and in which patch.
4. **Mal** (ADR 0086, 0107): while learned preferences would decide open conflicts, Mal the Rubber Mallet in a corner carries their number. Clicked, a panel "Mal noticed a favourite" shows one preference at a time: the mod, the topic, how often the user kept it ("you kept it 14 of 15 times", those that followed a suggestion named apart), *Apply to N*, *Show list*, and in a small menu *Don't suggest this again*. Apply decides them into the patch being edited, a duel as by hand (which asks the mod manager to let the kept mod's files win where it can be handed on, and deploys once at the end, [0115](../adr/0115-a-decided-duel-reaches-the-game.md)); one *Undo all* takes the batch back in Mod Mallet, while what the mod manager was asked stays. Pages mark a side "suggested: your preference" or "from your preference". The settings have a page: *Learn preferences from my decisions*, what was learned with how often, *Turn off* / *Use again*, *Apply*, and the rules the user sets.

## Rules and limits

- **Never touch the original mods.** Everything is an archive in Mod Mallet's own folder that the mod manager installs; nothing is written into the game, a mod or the mod manager's data by Mod Mallet itself, and nothing is installed or switched without the user's click.
- **Not a plugin editor.** Mod Mallet writes only its own plugins of moves and paths, overrides copied from the winning versions with only the narrow change a decision asks for. Bringing an object of the game back takes only its placement from an earlier version (ADR 0117). Unknown fields are refused, not copied blindly: a reference in a field not understood would point at the wrong record after the masters change.
- **Copies of the winning cell and worldspace.** The plugins carry them as they were when written; if the load order changes later, they may undo another mod's later change of those records until the patch is written anew. Their masters keep them after every plugin they copy from.
- **What moving cannot fix**: the distant view (level of detail made by xLODGen or DynDOLOD shows the object where it was until made again), loose things a save has already placed by physics (a plate on a moved table stays where it lay), and an object moved past its cell's edge (it stays a child of its old cell). Paths are carried along ([Paths characters walk](paths.md)).
- **Hidden, not removed.** A hidden object leaves the invisible marker in its place; generated level of detail may still show it.
- **Objects the game relies on** (persistent ones, large references, those quests and scripts name; ADR 0046) are refused or warned about, with their reasons, before they are hidden or moved (see [Map collisions](map-collisions.md)).
- **Someone else's patch is never edited**: its author's next version would undo the edit. Disagreements are shown, not refused.
- **Preferences** are about mods by name: a mod renamed in the mod manager starts afresh.
- **Games**: hiding needs Base Object Swapper (Skyrim SE, VR, Enderal SE); written plugins need Skyrim SE or Enderal SE.

## Not tried yet, and open

- **Not built yet**: the compatibility patch that settles a disagreement with someone else's patch in the game (`~` file names and lines that swap an object for its own base); `version:` decisions for the catalogue; setting a patch's author and version on the page (own patches are always written without them); reading swap files and patch plugins written by others as decisions already made; making a patch for mods given as archives or folders; signatures. Until signatures exist, the author is plain text anyone can write.
- **Two patches that repair the same navigation mesh** are not listed as disagreeing when their keys are equal (or the repairs are the automatic ones): only the same key with different values, or a spot decided differently, counts. In the game the later plugin of paths wins.
- **Under Mod Organizer 2**, the scan reads the patches in the game only from the real `Data` folder, not from Mod Organizer's mod folders, and the plugins of moves and paths are built from the plugins in `Data`: an installed patch is probably not seen and moves probably refused as not found. Not tried with a real Mod Organizer setup.
- **A move refused as not found** (as `Update.esm` 0x000F15 on the reference setup, ADR 0096) has not been explained. One reading of the code: the masters are the plugins of the copied versions and those their fields refer to, not the plugin a record's own number comes from, so a form ID can fail to be named. A failed door retarget is also reported as "no longer where it was", which is misleading.
- The patch page says "Vortex" in its buttons and states also under Mod Organizer. "Only write the archive" writes its report always as `Mod Mallet Patch - report.txt`.
- An offer of a preference that was applied once is not offered again, even when new open conflicts appear; the preference still counts as a suggestion.
- **There is no global undo** of decisions: undo is per page (the patch page's last *Forget* or *Remove*, the move mode's history, a batch in Map collisions or Go through it, Mal's *Undo all*).
- **Not tried in the game or a real mod manager**: the plugins of moves and paths have been written and read back from the reference setup, never loaded in the game; the installer's parts ticked in advance, Mod Organizer 2 on a real instance, Enderal, and a patch shared through Nexus are untried.

## How it came to be

- **2026-11-15** A patch is one swap file for Base Object Swapper, `ModMallet_SWAP.ini`, in an archive Vortex installs; no plugin is written ([0025](../adr/0025-patches-through-base-object-swapper.md)).
- **2026-11-19** A patch has a name and parts, one swap file per part, with a FOMOD installer that ticks the parts that apply, so it can be shared ([0053](../adr/0053-shareable-patches-in-parts.md)).
- **2026-11-21** Objects are moved a little through a plugin Mod Mallet writes, `Mod Mallet - Moves.esp`, with a writer of overrides shared with the repair of paths ([0060](../adr/0060-objects-moved-a-little-through-a-plugin.md), [0058](../adr/0058-paths-repaired-on-the-ground-below.md)); merged doors' teleports join it ([0067](../adr/0067-stacked-doors-are-merged-into-one.md)).
- **2026-11-22** Several patches in a patch book, one being edited, each its own mod with its own plugins of moves and paths and a manifest, loaded back as decisions; disagreements shown ([0070](../adr/0070-several-patches-that-say-what-they-decide.md)). What the decisions mean is answered in one module for every page, and duel picks become decisions of the patches ([0081](../adr/0081-one-source-of-truth-for-decisions.md)).
- **2026-11-25** Preferences learned from the decisions, offered by Mal ([0086](../adr/0086-preferences-learned-from-decisions.md)).
- **2026-11-28** A move carries its paths into the patch's plugin of paths ([0096](../adr/0096-a-move-carries-its-paths.md)); the views read what is placed without Mod Mallet's plugins of moves and draw moves from the decisions ([0099](../adr/0099-what-a-place-up-close-leaves-out.md)); Mod Mallet's own plugins are no patch between two mods ([0100](../adr/0100-duplicates-by-model-and-own-plugins-are-no-patch.md)); Mal is always there and can be hidden ([0107](../adr/0107-mal-is-always-there-and-speaks-up-for-what-is-open.md)).
- **2026-11-28** The plugins of moves and paths copy cells only from versions without any of Mod Mallet's own plugins, after reading showed that a patch written anew could make its two plugins each other's masters.
- **2026-11-28** The old separate actions and commands that wrote `Mod Mallet - Moves.esp` and `Mod Mallet - Paths.esp` are removed; nothing in the window reached them any more.
- **2026-11-28** Renaming makes the name unique as an archive, and an installed patch keeps the name of its mod until that mod is gone.
- **2026-11-29** A door spot decided by a plugin choice that leaves one door is listed under the moves as doors merged, not as "kept X's objects"; the Paths page names and opens the patch that holds a repair, not the one being edited, and offers no writing for a patch somebody else made.
- **2026-11-29** The plugin of moves can take back an earlier version's placement of an object of the game, from the new `restore:` decisions made in passages and on the object card; a switched-off or deleted object comes back switched on ([0117](../adr/0117-objects-of-the-game-brought-back.md)).

Where the records and the code differ, the code is described above:

- [0025](../adr/0025-patches-through-base-object-swapper.md)'s "every new patch replaces the previous one" holds only for a patch of the same name; [0053](../adr/0053-shareable-patches-in-parts.md)'s swap files name plugins without their extension.
- [0060](../adr/0060-objects-moved-a-little-through-a-plugin.md)'s `Mod Mallet - Moves.esp` and its *Move a little* pad on the object card gave way to `<patch> - Mod Mallet Moves.esp` and the move mode ([0094](../adr/0094-picking-several-objects-and-moving-them-together.md)); Enderal SE is supported as well as Skyrim SE; "navigation meshes stay where they were" no longer holds ([0096](../adr/0096-a-move-carries-its-paths.md)).
- [0070](../adr/0070-several-patches-that-say-what-they-decide.md) says two patches repairing the same mesh are listed as disagreeing; they are not (see above). The `version:` keys it announced do not exist.
- [0081](../adr/0081-one-source-of-truth-for-decisions.md)'s table predates the keys `pathfix:`, `pathedit:` and the book's `leftOnPurpose` and `hiddenWith`.
- [0086](../adr/0086-preferences-learned-from-decisions.md)'s mallet in the corner that waits only while there is something to offer is now always there unless hidden ([0107](../adr/0107-mal-is-always-there-and-speaks-up-for-what-is-open.md)).
