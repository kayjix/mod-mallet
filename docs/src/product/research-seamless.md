# Research: a seamless Skyrim

Status: research, 2026-11-29; **paused** the same day (see
[Decision](#decision-paused)). Nothing described here is built. This page
records what exists, what it needs, and what Mod Mallet could do about it,
so that a later decision starts from facts.

## The wish

Walk from the world into a building or a dungeon without a loading screen,
not only for the game's own doors but also for the buildings, doors and
interiors that mods add. Most such projects are made and tested against
the game alone. Mod Mallet knows which mods a setup has, which doors they
add or move, and where they conflict, so it might fill the gap between a
seamless mod and a modded game. The preference is to support the authors
who had the idea, not to rebuild their work.

## In short

- **SeamlessSkyrim** by OneManMonkeySquad is released (Nexus, 0.8.0 of
  28 November 2026), open source under GPL-3.0-or-later, and works at
  runtime on every load door of every mod. It needs no generated data. A
  small per-door file holds tunings (a turn, a shift, a door switched off),
  and the plugin's own code already expects "a patcher's list for a whole
  load order".
- **Seamless Studio** by Mad38 is not released: demo videos only, no
  repository, no tool, no licence found.
- **Recommendation:** use SeamlessSkyrim as it is; let Mod Mallet check a
  setup for it (option a) and, once its author agrees to read a door list
  from a file of another mod, write that list from the user's decisions
  (option b), contributing the small change upstream (option c). Do not
  bundle it (d) and do not rewrite it (e).
- **First step:** play SeamlessSkyrim 0.8.0 on the reference setup at a few
  modded doors and write down what goes wrong, and ask its author whether
  a door list from another mod would be welcome.

## SeamlessSkyrim

- Source: <https://github.com/OneManMonkeySquad/SeamlessSkyrim> (read at
  commit `2d51f7c`, "Release 0.8.0"). Public since 21 November 2026, 2
  stars, no GitHub issues and no GitHub releases.
- Nexus: [Seamless Skyrim - Open World, Skyrim SE mod 199801](https://www.nexusmods.com/skyrimspecialedition/mods/199801),
  read in the app's browser on 2026-11-29: version 0.8.0, first uploaded
  21 November 2026, about 860 unique downloads, 111 posts, 9 bug reports.
  Tagged *AI-Generated* by its author.
- The patched shader mods:
  <https://github.com/OneManMonkeySquad/CommunityShaders-Seamless>, a fork
  of Community Shaders, branches `seamless-portal` (Community Shaders
  1.9.1), `seamless-portal-2.0` (2.0.0-rc.2), `seamless-portal-bs-2.0`
  (Bottled Shaders 2.0.3) and `seamless-portal-os-2.23` (Open Shaders
  2.23.1).

### What it does

An SKSE plugin (C++, about 28,000 lines) for Skyrim SE 1.5.97 and AE
1.6.353, 1.6.1170 and 1.7.104, Steam only. Near a load door the space
behind it is loaded and shown through the open doorway; walking into the
doorway crosses without a loading screen. It works in both directions
(street to room, room to street), between two interiors, and through city
gates into a city worldspace.

How, from its `docs/APPROACHES.md`:

- **Looking in:** the room's cell is loaded and its 3D hung into the world
  scene, moved by the mapping between the two doors, and drawn by the
  game's own renderer. A per-pixel mask at the door plane keeps each space
  on its side. Up to four rooms can be active at once
  (`iShownRooms`, default 2).
- **Looking out:** the street's cells, the distant level of detail and the
  sky are hung into the interior's scene in the same way.
- **Crossing:** the game's own door teleport, with its loading screen, its
  waits and the autosave skipped; the street and neighbouring rooms stay
  loaded across the crossing.
- **Before a room has loaded** the doorway shows a picture of what was last
  seen through it (kept on disk per door), or a plain colour.
- **People:** an NPC that walks through a door is placed where it would
  have been had it kept walking, mapped through the pair, instead of
  jumping to the far marker. Doors open when the player or an NPC uses
  them and shut after a few seconds.
- **Rendering backends:** the game's own shaders (also under ENB), or one
  of the patched shader mods, which the installer offers. With a stock
  Community Shaders the doorways are not drawn right; the installer asks
  which shader mod is in use.

What it deliberately does **not** do: it moves no interior into the world,
edits no record, no navmesh and no worldspace, and ships no plugin. Its
author tried that first ("Sectors": a generator moving an interior's
references, navmesh and lights into the exterior) and dropped it, for
reasons worth knowing before anyone tries again:

- Houses do not fit their shells: of 154 single-cell interiors with two or
  more outdoor doors, 4 fit within 64 units at every door; Whiterun's shops
  are 290 to 410 units off.
- "Where is the player" is wrong everywhere once the player is outdoors in
  a moved room: quest conditions, location, ownership, music.
- An "open cities by merge" generator worked for Whiterun but left broken
  geometry along the walls, which Open Cities fixes by hand.

### Runtime only, with an optional door file

Which doors become doorways is decided at runtime, from the records as the
load order leaves them (`SpaceLink` and `PortalLink` in
`src/Portal/PortalManager.cpp`). A door is a doorway when:

- its base is a door, not a marker and not an automatic door (cave mouths
  keep the engine's own fade);
- it is enabled, has 3D, and is not locked (a locked door stays a door);
- its teleport leads into another space: an interior, or another
  worldspace (city gates); doors within one worldspace are not portals;
- neither end lies in a floor or ceiling, judged from the base object's
  bounds and the reference's angles (trapdoors and hatches keep their
  loading screen).

The door mapping is measured from the door meshes themselves (the panel,
from the animated leaves), not from the bounds or the teleport markers.
None of this needs data per door, so a door added by a mod is a doorway
like any other.

On top of that, two files tune single doors, keyed as `Plugin.esp|localID`
so that a key does not depend on the load order (light plugins included):

- `SKSE\Plugins\SeamlessSkyrim_Doors.ini`, shipped with the mod, never
  written by it. In 0.8.0 it holds 5 turns, 36 shifts, 24 swing angles,
  6 doors opening inward, 10 portals switched off and 49 doors that always
  stand open, all for `Skyrim.esm` doors.
- `SKSE\Plugins\SeamlessSkyrim_Doors_User.ini`, written by the in-game
  menu (SKSE Menu Framework, F1, "Save door settings"). A door listed here
  takes none of the shipped settings.

Sections: `[DoorTurn]` (degrees the inside is turned around its door),
`[DoorOffset]` (x, y, z shift of the inside), `[DoorSwing]` (how far the
leaves open), `[DoorPortal]` (0 switches the pair's portal off),
`[DoorOpensIn]`, `[DoorAlwaysOpen]`, `[DoorFarPicture]` (a city gate shows
a picture from afar). A tuning belongs to the pair and is stored under one
of its doors, the outdoor one where there is one. The reader was written
by hand because the system's INI reader cuts a section at 32,767
characters, and its comment gives the reason: "A patcher's list for a
whole load order is longer than that." The author's own requirements
(`CLAUDE.md` in that repository) say the same: no hand-made patch per
location mod, but "a patcher the user runs on their own load order is
fine".

The Nexus page puts the gap plainly: the author cannot support every
location mod, so users switch portals off for single doors themselves.

The other files it writes at runtime: `SeamlessSkyrim.ini` (the menu writes
its settings into the shipped file, a known issue), the doorway pictures in
`SKSE\Plugins\SeamlessSkyrim_Doorways\`, and its log in
`Documents\My Games\Skyrim Special Edition\SKSE\SeamlessSkyrim.log`.

### Frontend, installer

- The in-game menu through SKSE Menu Framework (optional requirement):
  every setting, and per door the turn, shift, swing and switches, tried
  live and kept on "Save for this door".
- A FOMOD installer that asks which shader mod is used and installs the
  matching patched `CommunityShaders.dll` over it (Vortex then reports a
  file conflict that must go to SeamlessSkyrim).
- Requirements on Nexus: Address Library for SKSE Plugins (v13);
  optional Faster Objects and SKSE Menu Framework.
- A developer bridge (an MCP server and stored places and routes for
  testing in the game) is in the repository but off for players.

### What modded doors, interiors and cities mean for it

From the code, its known issues and the bug list:

| Situation | What happens | Could Mod Mallet tell? |
|---|---|---|
| A new building with a new load door | A doorway like any other, untuned. Usually fine; a room turned or shifted against its door shows a step at the doorway until tuned in the menu. | Yes: list the doorways that come from mods, with the plugin that adds each. |
| A mod moves a vanilla door or replaces its model | The mapping follows the new door, since it is measured at runtime. A shipped tuning for that door (keyed to `Skyrim.esm`) was made for the vanilla placement and may now be wrong. | Yes: a shipped tuning on a door that a later plugin moves or rebuilds, or whose interior cell a mod changes. |
| A mod changes an interior (JK's interiors, for example) | Drawn as the load order leaves it. The kept doorway picture is stale until the room is seen again (looks only). Shipped tunings may no longer fit. | Yes, the same check on the interior's cell. |
| Two mods' load doors stacked at one spot | Two portals compete; one of them wins the doorway, the other's door stays (seen at Riften's north gate with two vanilla doors into one cell). | Already: stacked doors (`doors.stacked`). A door hidden by Mod Mallet's patch is swapped to a marker, and a marker is never a doorway, so a merge leaves one clean doorway. |
| Doors that are climbed, not walked (wells, holes, chains) but stand upright | Taken for doorways; using them can do nothing. | Partly: door bounds and the far side's ladder; a heuristic. |
| A door pair placed at two sizes | Evened out only from inside. | Yes: the two doors' scales and models. |
| Open Cities Skyrim | Not listed as compatible or incompatible. City shop doors stand in Tamriel and lead into interiors, so they are doorways by the rules above; whether its doors are the vanilla references or new ones (and so whether the shipped tunings apply) was not checked. | Yes: which door references Open Cities places, and whether shipped tunings reach them. |
| Navmeshes | Untouched. NPCs still go through doors by the navmesh door triangles; a link a mod broke is as broken as before, only now visible through an open door. | Already: paths at doors (door triangles re-attached, diagnosis of what characters lose). |
| NPC AI across the door | The engine's own door travel, re-placed. Known issues: one NPC vanishing a step past the plane, followers moved in from too far, quest scenes replayed once. | No: runtime behaviour. |

The Nexus bug list on 2026-11-29 has one report that names a modded setup
("Unable to complete transition in whiterun heavily modified game",
0.7.1, new); the others are crashes, trapdoors (fixed), shader versions and
script hangs (fixed).

### Licences

SeamlessSkyrim is **GPL-3.0-or-later** (`LICENSE`, `README.md`), the same
as Mod Mallet. Its libraries, each checked at its source:

| Library | Licence | Fits GPL-3.0-or-later |
|---|---|---|
| [CommonLibSSE NG, alandtse's fork](https://github.com/alandtse/CommonLibVR) (submodule) | GPL-3.0-or-later with a Modding Exception and a GPL-3.0 Linking Exception (`EXCEPTIONS.md`), parts MIT and hde64 (`licenses/`) | Yes |
| [SKSE Menu Framework](https://github.com/Thiago099/SKSE-Menu-Framework) (header in `extern/`) | MIT | Yes |
| [DirectXMath](https://github.com/microsoft/DirectXMath), [DirectXTK](https://github.com/microsoft/DirectXTK) | MIT | Yes |
| [fmt](https://github.com/fmtlib/fmt), [nlohmann/json](https://github.com/nlohmann/json), [spdlog](https://github.com/gabime/spdlog) | MIT | Yes |
| [rapidcsv](https://github.com/d99kris/rapidcsv), [xbyak](https://github.com/herumi/xbyak) | BSD-3-Clause | Yes |
| [Community Shaders](https://github.com/community-shaders/skyrim-community-shaders) (the patched fork) | GPL-3.0 with the same two exceptions; the name and logo are trademarks under a [policy](https://github.com/community-shaders/skyrim-community-shaders/blob/dev/TRADEMARKS.md) that asks permission before builds are redistributed under that name | Yes for the code; the name needs care |

Needed at runtime but not part of the source: SKSE and Address Library for
SKSE Plugins, each under its own terms on its own page.

Beyond the licence, the Nexus page sets permissions that the GPL does not
take away but that a good neighbour respects: credit the author; ask
before making forks or parallel versions; ask before modifying the files
with generative AI. Mod Mallet is written with AI assistants, so any
contribution starts with asking.

## Seamless Studio (Mad38)

- Channel: [MadThirtyAte on YouTube](https://www.youtube.com/@MadThirtyAte/videos),
  read through its public feed on 2026-11-29 (the channel page itself sits
  behind a consent page). Demos since October 2026: Riverwood ("through
  wormholes", 19 October), Bleak Falls Barrow (21 October), Whiterun,
  Windhelm, Solitude, Riften (14 November), "The FPS Wars in Open Skyrim"
  ("Goodbye, Old Portal", 10 November), and "The NeXT Level of Seamless
  Skyrim" (28 November). The descriptions link a Discord, nothing else.
- Coverage: [NoobFeed, 1 November 2026](https://www.noobfeed.com/news/bethesda-modding-community-studio)
  describes Seamless Studio as a program that detects doors, cuts the
  needed holes and hooks up the game's systems (day and night, NPCs,
  interior music, weather kept outside). A [RadxRoamer video](https://www.youtube.com/watch?v=uVVCRyNkN7k)
  (30 October) calls it an ongoing project, not publicly released.
- **Status:** not released; no repository (GitHub searched), no Nexus
  page, no tool and no licence found. "Cut holes" suggests that it edits
  the world, unlike SeamlessSkyrim. Nothing can be built on it until it is
  published under a licence.

## Options for Mod Mallet

Measured against the [vision and its non-goals](vision.md). Effort is a
rough guess in working days of one person with an assistant.

### (a) Detect it and check the setup for it

Mod Mallet recognises SeamlessSkyrim (its DLL and INI files) and reports,
as findings:

- the game build or a store version it does not support (Steam 1.5.97,
  1.6.353, 1.6.1170, 1.7.104), Address Library missing;
- a shader mod in a version it has no patch for, or the stock
  `CommunityShaders.dll` winning over the patched one;
- shipped or user tunings on doors that a later plugin moves, rebuilds or
  whose interior it changes (the tuning may be off), and tunings on doors
  that no longer exist;
- doorways from mods that are likely to misbehave: upright doors that are
  climbed, pairs at two sizes, two mods' load doors into one cell at one
  spot (already `doors.stacked`);
- the list of doorways the plugin will make from the user's mods, by mod,
  on the map: information, not a problem;
- in crash reports, `SeamlessSkyrim.dll` named as a suspect with the way
  to its log and bug page; its doorway pictures recognised as the plugin's
  own output, not stray files.

Fits the vision as it is: explain, use the data that is already there,
findings with stated confidence (most of these are *likely* or *hint*).
A scan only reads. New finding kinds and texts in every language; a parser
for its INI files with a property test; a section in the feature books.
**Effort:** 4 to 6 days. **Risk:** low; the heuristics are untested in the
game until someone plays them.

### (b) Write the per-door data for the user's mods

SeamlessSkyrim needs no data to work, so there is nothing to generate in
bulk. What Mod Mallet could write is the door file entries that follow
from decisions the user made where they can see them: switch the doorway
off at this mod's door, let this modded gate stand open, take over a
tuning when two doors are merged into one (a tuning stored under the
hidden door is lost), reset a shipped tuning that no longer fits.

- It is not possible today without touching files that are not Mod
  Mallet's: the plugin reads only its shipped file (which an update
  replaces) and the user's file (which its menu writes). A third source is
  needed, for example every `SeamlessSkyrim_Doors_*.ini`, read after the
  shipped file and before the user's, the way Base Object Swapper reads
  every `*_SWAP.ini`. That is a change of about a hundred lines in
  `LoadCorrections` (`src/Portal/DoorPair.cpp`), see (c).
- Then the file goes into Mod Mallet's patch like the swap files, installed
  by the mod manager and switched off with it.
- Computing turns and shifts without the game is not realistic: they are
  found by eye in the game, where the menu already does it live.

Fits the vision if every entry follows from a decision ("The user decides;
Mod Mallet remembers", "Show, then ask") and the file is Mod Mallet's own
output. It is a new kind of file Mod Mallet writes, so it needs a decision
record. No non-goal changes: it is a settings file for another mod, not a
plugin, and changes no record. **Effort:** 3 to 5 days after (c).
**Risk:** medium: depends on upstream; a wrong entry is harmless and
switched off with the patch.

### (c) Contribute upstream

Small, useful changes, each to be offered and agreed first:

- read door lists from other mods' files (above);
- report which doors became doorways and which were refused, and why, in
  a form another tool can read (the log already says much of it);
- a rule for upright doors that are climbed (its known issues name the
  wells and holes);
- write the menu's settings to a user file of their own, as the door
  tunings already are (a known issue).

C++ against CommonLib, built with CMake and vcpkg, tested in the game on
the author's machine; the author's repository has its own conventions and
test routes. **Effort:** 1 to 3 days per change, plus waiting. **Risk:**
the author may decline, or ask that AI not be used (the Nexus
permissions). Nothing in the vision is touched; contributing to another
mod is outside Mod Mallet's code base altogether.

### (d) Bundle or ship it

The GPL would allow shipping the DLL with its source, but:

- Mod Mallet does not install mods ("Not a mod manager"); shipping a
  game plugin and a patched shader DLL is exactly that.
- "Reuse before building": SeamlessSkyrim is on Nexus and installs
  through Vortex with its own installer, which picks the matching shader
  patch.
- The author asks to be asked before parallel versions, and Community
  Shaders' trademark policy asks permission before builds are shipped
  under its name.

What fits instead: a finding that names it with a link to its page, and
the same for its requirements. **Not recommended.** It would need the
"Not a mod manager" non-goal to change.

### (e) A Rust rewrite

Not sensible, and not only because of the effort.

- **Where C++ is unavoidable:** everything in the game. An SKSE plugin
  works through CommonLibSSE NG, which describes thousands of the game's
  classes, their layouts and virtual functions, found by reverse
  engineering and kept for four game builds through Address Library IDs;
  hooks are written with xbyak trampolines; the renderer work patches
  Direct3D 11 state and the HLSL shaders of Community Shaders. There is no
  maintained Rust counterpart to CommonLib, so a Rust plugin would first
  have to redeclare that layer, and then follow every game update the C++
  community already follows.
- **Where Rust can sit:** outside the game, which is Mod Mallet's place:
  reading the load order, the doors and their interiors, deciding with the
  user, writing the door file (b). That is the same split as today, where
  Base Object Swapper does the work in the game and Mod Mallet writes its
  files.
- A generator in the style of the dropped "Sectors" (moving interiors into
  the world) could be written in Rust, but it would write records,
  navmeshes and worldspace edits for whole cells: against "Not a plugin
  editor" and "Not a navmesh generator", and its own author dropped the
  approach for reasons that are not about the language.

**Not recommended.** It would need the non-goals "Not a plugin editor"
and "Not a navmesh generator" to change if it went the generator way.

### Overview

| Option | Effort | Risk | Non-goal to change |
|---|---|---|---|
| (a) Detect and check | 4–6 days | Low | None |
| (b) Door file from decisions | 3–5 days after (c) | Medium (upstream) | None; a decision record for the new file |
| (c) Contribute upstream | 1–3 days per change | Author's agreement | None |
| (d) Bundle | Small to build, large to keep | Permissions, trademark | Not a mod manager |
| (e) Rust rewrite | Months, then every game update | Very high | Not a plugin editor, not a navmesh generator (generator way) |

## Recommendation

Support SeamlessSkyrim rather than build anything like it: it is released,
GPL-3.0-or-later like Mod Mallet, works with modded doors by design, and
its author has already left the door open for a patcher. Seamless Studio
cannot be supported until it is published.

Do (a) first: it is useful on its own and shows which of the possible
problems actually occur. Ask the author about (c), and do (b) only if they
agree to read door lists from other mods. Leave (d) and (e).

## First step

1. On the reference setup (Steam 1.7.104, no Community Shaders, JK's
   interiors and Open Cities Skyrim installed), install SeamlessSkyrim
   0.8.0 through Vortex and walk through a handful of modded doors: a JK's
   shop in Whiterun, a city with Open Cities, a door Mod Mallet's patch
   merged. Write down each problem with the door and the mod. These become
   the reference cases of (a), the way the project's other milestones
   started from real problems.
2. With the user's word, write to the author (a Nexus post or GitHub
   issue) asking whether a door list read from other mods' files would be
   welcome, and how they feel about AI-assisted contributions.

## Decision: paused

On 2026-11-29 the user decided not to pursue the topic for now. Nothing
is built, SeamlessSkyrim was not tried in the game, and the author was
not contacted.

The circumstances at that point:

- SeamlessSkyrim had been public for eight days (0.8.0, released almost
  daily since 0.5.0) and was still changing fast; Seamless Studio was
  unreleased.
- Every useful option beyond a read-only check (a) depends on the author:
  the door-file hook (c) before any door entries (b), and their agreement to
  AI-assisted contributions.
- A message to the author was drafted (asking about a
  `SeamlessSkyrim_Doors_*.ini` hook and about AI-assisted contributions)
  but not sent. The draft lived in the working notes of the session that
  wrote this page, outside the repository; its content is summarised in
  the first step below and can be written again from it.

When the topic comes back:

1. Check what changed since: SeamlessSkyrim's version, changelog and known
   issues (does it read door files of other mods by now?), its Nexus
   permissions, and whether Seamless Studio was released and under which
   licence.
2. Then take the [first step](#first-step) below: try it on the reference
   setup, and with the user's word ask the author.
3. A decision to build (a) or (b) goes into a feature book; (b) also needs
   a decision record for the new kind of file.

## Sources

- SeamlessSkyrim source, read at `2d51f7c`: `README.md`, `CLAUDE.md`,
  `docs/APPROACHES.md`, `docs/ENGINE.md`, `docs/KNOWN-ISSUES.md`,
  `src/Portal/PortalManager.cpp`, `src/Portal/DoorPair.cpp`,
  `package/SKSE/Plugins/*.ini`, `package/fomod/ModuleConfig.xml`:
  <https://github.com/OneManMonkeySquad/SeamlessSkyrim>
- The shader fork: <https://github.com/OneManMonkeySquad/CommunityShaders-Seamless>
- Nexus page, description, requirements, permissions and bug list:
  <https://www.nexusmods.com/skyrimspecialedition/mods/199801>
- Licences: [CommonLibSSE NG exceptions](https://github.com/alandtse/CommonLibVR/blob/ng/EXCEPTIONS.md),
  [Community Shaders licence and trademark policy](https://github.com/community-shaders/skyrim-community-shaders),
  and each library's repository linked in the table.
- Mad38: [YouTube channel](https://www.youtube.com/@MadThirtyAte/videos),
  [NoobFeed article](https://www.noobfeed.com/news/bethesda-modding-community-studio),
  [RadxRoamer video](https://www.youtube.com/watch?v=uVVCRyNkN7k).
