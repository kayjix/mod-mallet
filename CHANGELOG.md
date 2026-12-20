# Changelog

What changed in each version of Mod Mallet, newest first. The app shows
its version and build under Settings → About. How versions are counted is
in [Releases](docs/src/contributing/releases.md).

## [Unreleased]

## [0.29.0] - 2026-12-20

From the hand test of 0.28.0: a run says what it does while it works and
is built once, and the room views keep their floors and tools. Nothing of
what Mod Mallet writes has been tried in the game yet.

### Changed

- A run shows its phase and counts while it works ("Reading back the
  paths: 12 of 43", "Vortex installs the patch"), a bar where a count is
  known and the time after ten seconds.
- Closing a run's panel lets it run on in the background, with a sign in
  the top bar that reopens it; Stop ends it after the step it is in.
  Clicking the tile again opens the run that works instead of starting
  another.
- In rooms, the objects above the cut fade to see-through instead of
  being cut away (a button on the slider switches back to cutting); with
  All floors, the floor looked at is drawn strongly and the others dimmed.
- A relay that leaves a floor of a room without paths says so on its row.

### Fixed

- A patch is built once per run: closing and reopening a tile started
  further runs, and each built the patch twice; the two read-backs of the
  paths now run side by side.
- The floor switch of a room is there whenever the room has two or more
  floors, whatever net is shown (it was missing at Windhelm Palace of the
  Kings).
- The height cut has its own button in the bar again, and the button for
  places to sit, lean and work is there once.
- The tools of each 3D view are listed in the book and checked by tests,
  so none disappears unnoticed.

## [0.28.0] - 2026-12-20

From the hand test of 0.27.0 at Honningbrew Meadery: a passage is decided
as a whole, the list follows what is really hidden, every decision has a
visible undo, the card speaks to people, and Lux Via's bridge under JK's
towers is a collision. Nothing of what Mod Mallet writes has been tried in
the game yet.

### Changed

- Keeping one side of a passage brings back every object of the game the
  other side changed there, always; the tick "Restore the game's objects
  too" is gone. Original game hides both sides and brings the game's
  objects back.
- A spot reads what is hidden in fact: after Both, hiding one side's parts
  by hand reads as that side going, or as custom.
- The passage head names its undo ("Undo: Keep JK's Whiterun's Outskirts");
  where the exact earlier state is not known it says "Reopen this passage".
- "Back to the game's version" on a card says in one line what comes back
  and how many objects it touches, with Highlight all; the objects are
  folded away and each one can be shown in the view.
- The versions of a mesh and its textures on a card only say which one the
  game uses and who decided; deciding happens in Asset collisions.

### Fixed

- A game object whose model a mod swapped collides as that mod's part:
  Lux Via's wooden bridges at Whiterun now collide with JK's towers. Swaps
  to a look-alike that only graze what the game touched too are left out.
- The wand of one mod's column no longer lights the other mod's objects.
- Missing ground in the 3D views is said in the view's foot instead of
  leaving silent holes; land blocks that failed to load are asked again.

## [0.27.0] - 2026-12-20

From the hand test of 0.24.0: passages decide every spot again, objects
hidden by hand count at once, the screen no longer jumps when pointing at
a choice, the object card is tidy, and Mal no longer counts paths already
laid anew. Nothing of what Mod Mallet writes has been tried in the game
yet.

### Fixed

- Keeping one side of a passage decides every spot of it; the parts the
  game relies on stay and are listed, and the list, the head and the view
  agree (Western Watchtower, Honningbrew Meadery).
- A spot whose parts of one side are all hidden, by any means, reads as
  decided at once; plugin names are compared without regard to case.
- Pointing at a choice shows its note over the view instead of in a new
  line that pushed the view down.
- A game object a mod changed can be hidden from its card in Map
  collisions, with the usual warnings; while the game's ties are unknown the
  button waits.
- The object card has its close button in its head, one status line, the
  actions in one row and the warnings as small chips.
- Mal, the Paths badge and the overview leave out places laid anew in the
  patch.

### Changed

- The rules a passage and a spot keep are written in the book (R1 to R5)
  and tested by name. Taking every suggestion follows them too.

## [0.26.0] - 2026-12-20

Plan 3, wave 5 (engine part): the rest of what the second check found
open in the engine, the readers and the path tools. Nothing of what Mod
Mallet writes has been tried in the game yet.

### Changed

- A repair between mods whose places could not be compared after writing
  is left out of the patch instead of written unproven; a place whose paths
  could not be read is refused as not read, not "nothing to repair".
- The path tools refuse a door that stands in another place and an empty
  selection, each with its own reason; a door close by gets its own
  triangle.
- Laying paths anew refuses when a moved part has no known shape instead of
  leaving it out.
- The ground around a hidden object is followed up to eight cells each way,
  and a cut-short reach is counted.
- A Vortex manifest that cannot be read is "unknown", not "no Vortex"; LOOT
  is ready only when its program is there; the settings file is written
  safely through a temporary file.
- The privacy shortener exempts only data that looks like data, so texts
  under such names are shortened too.
- Readers check navmesh versions, door triangles and mesh headers more
  strictly.

## [0.25.0] - 2026-12-20

Plan 3, wave 5 (desktop part): the open points a second read-only check
found in the pages are closed. The Rust part of this wave is not done yet.
Nothing of what Mod Mallet writes has been tried in the game yet.

### Changed

- Mal says when a place could not be looked at, with Try again, instead of
  offering nothing.
- Hiding objects on the Paths page asks again what is lost.
- A failed check of what a move carries along is not kept as "nothing";
  it is asked again.
- Meshes whose triangle list does not fit their corners are skipped
  instead of drawn.
- A stored path edit without a place no longer breaks the patch list.
- Where the game's ties could not be read, taking every suggestion and the
  object actions name the plugins too.
- The Automatic run says when the paths could not be repaired; places of a
  conflict between two patches are listed in full with Show more.
- Restarting Vortex from the toolbox and from a duel share one refresh
  that is not lost when the button goes away.

## [0.24.0] - 2026-12-20

Plan 3, wave 4: comments and books say what the code does, tests that
could not fail now can, and the last desktop gaps of wave 3 are closed.
Nothing of what Mod Mallet writes has been tried in the game yet.

### Changed

- Where the game's ties could not be read, the notice names the plugins
  that could not be read.
- Mesh pictures that could not be read are marked.
- The world module says when the first check after an update reads the
  world once more.
- Slits over roads are looked for by the area of a triangle instead of
  along every side, so large triangles are checked as closely at a fraction
  of the cost; open edges that were not looked at are counted and said on
  the place's card.
- Every corner the joining of paths leaves open has a reason and a count.
- The feature books state the limits that remain and describe stray and
  switched-off plugins, whole-mod suggestions and removal.

## [0.23.0] - 2026-12-20

Plan 3, wave 3: the silent caps in the path checks are gone, reach and
read-back are judged the same way everywhere, and the pages show what the
engine could not read. Nothing of what Mod Mallet writes has been tried in
the game yet.

### Changed

- Very large triangles and bodies are no longer left out of the checks for
  stacked paths, grafts, carried objects and touching groups; things on a
  very large deck now move along with it.
- A graft whose surroundings could not be read in full is refused with its
  own reason instead of being planned on a partial list.
- A region laid anew asks the objects where they stand after the patch, so
  objects moved into it count.
- A spot counts as reached where the main net lies within reach, not only
  through the single nearest triangle.
- A written mesh that could not be compared is shown as "not checked"
  instead of as proven; the finding of objects without paths says how
  many objects could not be measured.
- A changed mesh with the same name now makes the world module judge its
  cells again.
- Quiet signs show unreadable plugins, objects left out of a build, moves
  not found and builds that failed where those results are shown.
- At a spot of Map collisions, hiding waits while the walks or ties are not
  known.
- The generator's limits have names and one place, with where each comes
  from.

## [0.22.0] - 2026-12-20

Plan 3, wave 2: what Mod Mallet could not find out is now "unknown"
instead of "nothing", the automatic run and the patch list say what really
happened, and the engine and the plugin writer report what they leave out.
Nothing of what Mod Mallet writes has been tried in the game yet.

### Changed

- Where the game's ties, the walks of characters or what the game relies
  on could not be read, nothing is hidden or kept on that basis; the page
  says so and offers Try again (passages, the review, taking every
  suggestion, moves).
- Asset duels hold back file overrides while the files you chose in Assets
  cannot be read; a duel whose actions failed can be picked again.
- A failed patch install is no longer marked as done, and Undo says what is
  still in place; an answer Mod Mallet cannot read is not turned into a
  rule.
- The patch list shows decisions whose record was not found, and a keep-both
  is no longer shown as a win for the first side.
- Preferences are never saved over after they could not be read.
- A path build with a door or object it cannot shape is refused instead of
  quietly leaving it out; the plugin writer refuses text it cannot encode.
- Plugins that cannot be read for furniture and land textures, objects left
  out of a build and moves not found are carried in the results.
- The 3D views free their textures, check their shaders and stored inputs,
  and only plugins named like the games' own count as the game's.

## [0.21.0] - 2026-12-20

Plan 3, wave 1, from a read-only assessment of the whole code: failures
are said as failures instead of looking like success or like "nothing",
the readers report damage they used to clamp, and paths are laid the same
way every time. Nothing of what Mod Mallet writes has been tried in the
game yet.

### Changed

- A button whose action fails says so next to it and is usable again
  (asset duels, the ranking, taking every suggestion, doors, tasks, trouble
  panel, pair questions, the catalogue); "Path copied" only when it was.
- Places of assets that could not be read are counted and shown, not
  marked as read.
- The diagnostics copy keeps only Mod Mallet's own file names and replaces
  every other name; a user folder with spaces is hidden whole.
- Plugins cut off or with fields running past their record count as
  damaged; caps in mesh, collision and script readers count as damage
  instead of quietly stopping; a base object a later plugin deletes is no
  longer drawn.
- The level-of-detail and land-texture readers look through the folders a
  mod manager lays over the data directory.
- Mod Organizer profiles and mod folders that cannot be read are reported;
  one game table for both mod managers; a reply from the Vortex extension is
  read before it is removed.
- Installer rules that cannot be read no longer count as met; crash keys
  ignore case; archives are matched by their whole name.
- Sea-floor nets are never cut, also where a dead part reaches them; an
  unknown mesh is never approved for a cut.
- Paths are laid and repaired in the same order every time; an outline that
  cannot be kept refuses the region instead of losing it, and the Paths
  page says how many edges could not be kept.
- The world run stamps a place only when every cell of it was examined; a
  stop is no longer counted as a failure.

## [0.20.0] - 2026-12-20

Round 16, second part: free flight through the 3D views, paths on what a
patch moves, a world module that says what it has not judged, and a faster
Paths page. Nothing of what Mod Mallet writes has been tried in the game
yet.

### Added

- Free flight in the 3D views: switch it on in the view's bar, then WASD
  moves, Q/E go down and up, the mouse looks around, Shift is faster and
  the wheel sets the speed. The camera can go under water and under the
  land; the water and the land can be seen through from below.
- A height band for paths: only the paths between a lower and an upper
  height are drawn, outside and in rooms, so nets buried deep under a
  harbour drop out of sight.
- Display modes in the Paths view: all nets, only the repair or only the
  game's, and a switch to hide what a repair takes out, in one menu.
- What a patch moves gets paths on its top, with the step from the paths
  beside it where a character can step across (the moved longboat at the
  Solitude harbour).
- Mallet your world finds paths hanging in the air that a mod made, and
  shows under the run what was judged, repaired, not judged and cannot be
  repaired yet.

### Changed

- A lost place that a move takes along is judged and drawn where it then
  stands, and is not lost where characters reach it there.
- The generator's outlines lose the stairs along rims: a tenth to a third
  fewer triangles and far fewer slivers on the reference places.
- Nets near the sea floor are never cut, since something may swim there
  (Castle Volkihar); nets parked far under the sea floor still are.
- A place on the Paths page opens faster, with the same result.

## [0.19.0] - 2026-12-19

Round 16, from the user's hand test of 0.18.0: Mallet your world cuts
whole dead parts and lays anew where asked, and a passage decides like a
spot. Nothing of what Mod Mallet writes has been tried in the game yet.

### Added

- *Thorough* in Mallet your world: after the cut, paths are laid anew over
  dry walkable ground the cut leaves bare, only where no place characters
  reach today is lost. Mal gets a rung for it, and the list says *Laid
  anew*.
- A place laid anew in the patch says *Laid anew* in the Paths list instead
  of "Needs a patch".

### Changed

- Dead parts deep under ground or water are cut whole, also across cell
  borders (the Solitude harbour's buried nets go completely).
- Buried paths within 512 units under walkable ground that has no other
  paths are left alone (a Dwemer road in Blackreach); a mesh is never cut
  when the objects near it could not all be read.
- *Accept all the good ones* takes a region laid anew only when it is rated
  good.
- A passage in Map collisions decides in the bar at the top, like a spot;
  its parts are listed with an eye each in the side columns, and *Restore
  the game's objects too* sits under the bar.
- Stacked doors choose in the spot's bar too; the second bar is gone.

## [0.18.0] - 2026-12-19

Plan 2, round 15, from the user's hand test of 0.17.0: an Overview whose
tiles fix what they show, a calmer place page, mods' own paths taken back
at Riften Stables and the Rift Retreat, and moves that take along what
stands on them. Nothing of what Mod Mallet writes has been tried in the
game yet.

### Added

- The Overview shows what costs the score as tiles, two per row: an icon,
  a short name ("Character movement", "Choices to apply" …), the cost, what
  Mod Mallet can reach and the count. *Fix it now* asks first, then runs
  the one-click fixes for that kind only; *Fix it yourself* goes to the
  page where it is handled.
- "Show in 3D" next to "Show on map" for collisions, doors, moves and mesh
  choices on a place's page.
- The sign of a place or a character can be dragged in the move mode.
- Riften Stables and the Rift Retreat tower are reference places.

### Changed

- A place's page keeps a readable width, and its chosen sides are an
  orange outline instead of a full orange bar.
- Taking a mod's own paths back works where the later mod only carries the
  game's paths unchanged: Riften Stables gets JK's paths back (the door and
  the outhouse are reached again), the Rift Retreat tower its stair to the
  top floor.
- Paths laid anew are cut cleanly around what a mod built: triangles an
  object stands in go with the cut, and new paths are laid only where paths
  were cut, so fires and rocks stay holes.

### Fixed

- "Cut out buried paths" and a region laid anew no longer push each other
  out of the patch while the card says "Repaired"; the view keeps drawing
  the cut after "Do it".
- Places, markers and characters standing on a moved object move with it,
  also for moves decided by older versions, in the patch, in every 3D view
  and in the ways characters walk.

## [0.17.0] - 2026-12-19

Plan 2, round 14: roads without slits, a world check that keeps city
worlds apart and reads the game alone only where it must, a scan that uses
every core, steadier paths for stacked places, and paths laid anew after a
hand move. Nothing of what Mod Mallet writes has been tried in the game
yet.

### Added

- "Mallet your world" closes narrow slits (up to 160 units) in the paths
  over roads, and lists places that only have such slits. Holes in a road
  it leaves open (too wide, over water, at a door, near something
  characters use) are drawn as yellow rings in the 3D view.
- After you move objects by hand, the paths around them are laid anew, as
  after "Move apart"; good results are kept for you, and Mod Mallet says
  whether characters still reach the benches, beds and other places that
  went along.
- Settings has a default for how many cores "Mallet your world" uses: few,
  half (the default) or all.
- `cargo xtask reference-places --runs N` prints the median generator time
  per place.

### Changed

- A scan runs its checks side by side on all cores and reads the plugins
  once for the paths: about 60 % of the time before, with the same report
  and about 0.2 GB more memory at its peak.
- The selected card on the Paths page is short, one line for the problem
  and one for the suggestion; the rest sits behind an expand control, and
  "Show all" lists everything lost or broken there.
- Mal remembers "Another way" per place, even after a restart; "Don't ask
  here again" leaves a quiet "changed here" line when the place changes.
- "Mallet your world" reads the game's own files only for cells where it
  found damage, protects more anchors (what doors and markers link to,
  anchors switched off at the start that something switches on) and lists
  mods that lay paths of their own as not repairable, with the reason.
- "Move apart" looks for path conflicts along the whole pier or ship, and
  its reach line counts only the new paths.
- Roads are recognised by whole words in the ground texture's name.

### Fixed

- The paths of city worlds (Whiterun, Solitude, Windhelm, Riften,
  Markarth) were mixed into Tamriel's cells by cell number.
- A run of "Mallet your world" stopped half way no longer counts its cells
  as compared with the game alone; they are checked again next time.
- Paths for places where several navmeshes lie over each other are built
  the same way every time, and no new triangle lies over an old one that
  stays.
- The eye in the 3D view switches the drawn repair off, so the place shows
  as it is in the game today.
- The number of slits a place says it closes matches what is written to
  the patch.

## [0.16.0] - 2026-12-18

Plan 2, round 13: a faster scan, a world check that knows what the game
itself got wrong and keeps away from what characters need, clearer answers
for Mal, and a height cut for rooms. Nothing of what Mod Mallet writes has
been tried in the game yet.

### Added

- Rooms in the 3D view can be cut away from above: switch on "Cut away from
  above" and move the slider at the right edge in metres (arrow keys one
  metre, Shift five, the mouse wheel too). A double-click puts the cut just
  above the spot. What is cut away cannot be picked.
- Paths laid anew say in the tooltip of their quality chip how many corner
  gaps were joined and why the others stayed open (too steep, something
  solid in the way, too wide).

### Changed

- A scan of a large setup takes about half the time (74.6 s to 35.5 s on a
  setup with 379 plugins): string tables are read once and found through an
  index, duplicate-mod pairs are worked out once, and a faster memory
  allocator is used.
- Mal's proposals answer with *Show me*, *Do it* and, where there is another
  repair, *Another way*; a quiet *Don't ask here again* replaces the old
  wording, which read like "try again".
- "Mallet your world" leaves alone the ground near levers, buttons and
  trigger boxes, where characters start and markers, and says how many
  triangles it left alone and why. A graft refused because the later mod
  really changes the paths has its own explanation.
- The world check compares each flagged place with the game alone: damage
  the game itself has is no longer blamed on a mod or offered for repair.
- The voxel step of the path generator is faster with identical results.

### Fixed

- The world check never saw the land on a real setup, because a city's copy
  of the land hid the world's own; paths buried under the ground were
  therefore never found. A mod that only changes the land is now checked.
- The terrain heights and water of a few worlds no longer vary between two
  scans of the same setup.

## [0.15.0] - 2026-12-18

Plan 2, round 12: the first step of "Mallet your world". Mod Mallet can now
check the paths of every place your mods touched at once, on several cores,
and offer to tidy them. Nothing of what Mod Mallet writes has been tried in
the game yet.

### Added

- "Mallet your world" on the Paths page (no item of its own in the
  sidebar): choose which places (touched by mods, around here, the whole
  world), how far and how many cores, see how long it will take, then watch
  it, pause or stop it. Places come back in four groups: repairable, on
  purpose or protected, not judged, not repairable. Each place shows in the
  3D view what would be cut and what laid; "Take all good ones" puts them
  into the patch.
- The check behind it finds paths buried under the ground, paths inside
  objects and cut-off islands, keeps holes that are meant to be there, and
  never touches the triangles doors and markers rely on. It only reads, keeps
  its results per place and next time only looks again where something
  changed. It does not change the health score.
- Who placed what: for a place several mods change, Mod Mallet tells the mod
  whose paths really serve the place from a mod that only overrides them just
  in case, and only grafts paths back in the second case.
- Mal proposes a tidy-up on the place cards. Answer *Perfect*, *Nonsense,
  again* or *Not here any more*; a setting switches the proposals off.

### Changed

- Paths laid anew no longer leave pieces that touch the rest at a single
  corner: where the ground between is walkable a small triangle joins them.
  Rooms and houses are left as the game made them. Four benchmark places
  score a little better, none worse.

### Fixed

- Mal no longer redraws endlessly when showing a proposal on a stacked
  place, and a crashed run no longer blocks later ones.

## [0.14.0] - 2026-12-18

Plan 2, round 11: paths made from nothing reach more doors, and laying a
place anew is faster and says what it leans on. Nothing of what Mod Mallet
writes has been tried in the game yet.

### Changed

- Paths made from nothing cut steep slivers across stairs and ramps instead
  of dropping them, and bridge gaps of up to three columns between floors a
  step apart. The Dwemer ruin of the benchmark reaches 16 of 16 doors
  (before 7), Dragonsreach 6 of 9 and the plains 7 of 9. No score fell.
- Laying a place anew over a mod conflict keeps the old paths it puts back
  from lying under the new ones, now several times faster (well under half a
  second per place), and none of the 12 stacked reference places keeps such
  a pair.
- The quality chip of paths laid anew says in its tooltip when the result
  relies on old paths that were put back.
- The open paths legend in the 3D views is shorter and scrolls inside
  itself.

### Fixed

- In the Collisions list a place name keeps room beside a long status and a
  game-check mark.

## [0.13.3] - 2026-12-18

### Fixed

- On the Paths page, "Lay the paths of this place anew" on a place marked
  *Needs a patch*, or where paths lie over each other, now draws the new
  paths and what they replace in the view beside the list. Before, only the
  numbers showed.

## [0.13.2] - 2026-12-18

### Fixed

- In the paths legend of a repair, a click on "paths it brings back", "paths
  the repair takes away" or "what is lost" keeps that part lit, as a click on
  a mod does. The lit part stands out and everything else steps back, also
  while the repair is only proposed.

## [0.13.1] - 2026-12-18

### Fixed

- The window no longer goes blank right after it opens when the patch you
  edit has a check list or is in the game (0.13.0).
- An error inside the window now shows a short notice with a button that
  loads it again, and goes into the app's log, instead of leaving an
  empty window.

## [0.13.0] - 2026-12-18

Plan 2, round 10: doors inside, stacked paths and a smaller legend.
Nothing of what Mod Mallet writes has been tried in the game yet.

### Added

- The green "checked in the game" tick goes by place, as the not-fine sign
  does: a place checked fine as a whole shows it on the Collisions list,
  the report step and the Paths cards.

### Changed

- Closed doors inside buildings count as openings when Mod Mallet lays
  paths, so a doorway in a wall gets a path through it.
- Paths made from nothing reach doors on islands over longer, narrower
  ways, through a wood if there is no other way (Dragonsreach 5 of 9
  doors instead of 4). Some doors in big halls, ruins and cities are still
  cut off.
- Where paths are laid anew over a conflict, the old triangles given back
  no longer lie under new ones, and open edges that meet are joined. Fewer
  old triangles are given back (2,051 instead of 2,304 over the 12 stacked
  places), and all 12 still rate good.
- The paths legend in the 3D views is a small corner row with the
  "As in the game now / With the repair" switch always in sight. It opens
  with a click and remembers whether it is open.

## [0.12.0] - 2026-12-18

Plan 2, round 9: stacked places, an honest generator benchmark and the
rest of round 8. Nothing of what Mod Mallet writes has been tried in the
game yet.

### Added

- The check of a repair between mods also marks longer ways and cut-off
  places that characters reach only by swimming, not just doors.
- Trimming a mod says how many of its broken paths no safe repair covers;
  they stay with the Paths page.
- The generator benchmark has twelve places, seven of them new and never
  used for tuning (Windhelm, snowy hills, a pine wood, Markarth's
  outskirts, a snowy slope, a Dwemer ruin, Dragonsreach).

### Changed

- Paths laid anew over a conflict join parts of the old paths they would
  cut off (a tower's upper floor, a stable door, a chair) by giving back
  the way the old paths had. All 12 stacked places of the reference setup
  now rate good, JK's Rift Retreat tower included (6 before).
- A door or map marker the old paths did not reach either no longer keeps
  a repaired place from rating good; one only the new paths reach counts.
- The benchmark counts a door as reached only on the main net, for the
  game's meshes and the generated ones alike, so its numbers are honest
  (the old five places read 75.0, not 77.5).
- Paths made from nothing no longer leave out roofed regions or woods
  inside buildings.
- Assets list rows grow with the font size.

### Fixed

- The not-fine sign shows on every collision row whose place was not fine,
  also when the whole collision was decided.

## [0.11.0] - 2026-12-18

Plan 2, round 8: what round 7 left open. Nothing of what Mod Mallet writes
has been tried in the game yet.

### Added

- A door characters reach only by swimming after a repair between mods is
  marked "only by swimming", but only where the game's own paths reached
  it dry.
- A weekly Linux run fuzzes every reader of untrusted files for 60 s each;
  `cargo deny` also checks the fuzz crate.

### Changed

- Paths made from nothing leave out wooded ground and boulder fields, stand
  a floor under doors that had none and join stair wells and corridors to
  the rooms at their ends. The benchmark mean rises from 75.6 to 77.5, all
  nine doors of the plains are reached, and there are fewer triangles.
- The relay gives back old paths unless a solid the patch adds or moves
  stands in their way; cliffs and walls that were always there no longer
  block them. 6 of the 12 stacked places on the reference setup now rate
  good (was 2).
- The first read of the Assets catalogue is about 2.5 times faster (5.4 s
  to 2.1 s on a setup with 22,572 things), and the Assets list draws only
  the rows in view, so 25,000 things scroll smoothly.
- Step by step fits the window at 1280x720: the run result in two columns,
  the Collisions step with its views on the left and the decisions on the
  right; only lists scroll.
- The Patch page's clash line no longer reads unchanged written patches
  again.

### Fixed

- The report step and the Collisions page show the "not fine in the game"
  sign for places decided as a whole collision too.
- The Paths page's game view no longer shows an object displaced while you
  move it, if the patch itself does not move it.
- Gap fills between two mods' paths lay water over swimming ground, and a
  move that carries a swimming deck lays water where the deck stood.

## [0.10.0] - 2026-12-18

Plan 2, round 7: the points the last round left open. Nothing of what Mod
Mallet writes has been tried in the game yet.

### Added

- The Patch page shows, as a quiet line with an (i), where your other
  patches decide something differently from this one, before anything is
  written.
- The report step of Step by step marks places you found not fine in the
  game, like the other pages.
- `cargo xtask fuzz-smoke` feeds every reader of untrusted files 20,000
  damaged inputs and runs in `cargo xtask ci`; fuzz targets for cargo-fuzz
  live in `fuzz/`. No reader crashed.
- `cargo xtask catalogue-timing`: on a real setup the first read of the
  Assets catalogue takes about 5.3 s, a read from the kept cache about
  30 ms.

### Changed

- The Paths page switch "As in the game now / With the repair" now changes
  the 3D scene too: in the game view the objects the patch hides are drawn
  again and paths carried by a move are not shown.
- The Map page opens in the 3D relief until you choose the flat map, and
  remembers your choice. The tile you chose on the Patch page is remembered
  for the next start.
- Paths made from nothing score a mean of 75.6 against the game's own
  meshes (was 72.3): no ground inside closed buildings nobody can enter,
  stairs and doorways kept about two body widths wide.
- The hidden game's distances are tuned: a poor swing flies 10 to 30 m, a
  good one 40 to 80 m, and 100 m needs a good swing and some luck.
- The README describes 0.9.0.

### Fixed

- A relay of paths over a conflict no longer leaves holes: old paths
  nothing new is laid over stay, which brings back the foot of JK's Rift
  Retreat tower.
- Swimming paths keep their water flag when a move carries them, when you
  edit paths by hand and when a graft fills a gap over them.
- Night owl counts the first decision in an empty patch.
- Long names in the Map page's list of places wrap instead of pushing the
  column sideways; the greeting before any game is chosen no longer leaves
  a gap.

## [0.9.0] - 2026-12-18

Plan 2, phase 6 and what was left of phases 4 and 5: a few things just for
fun, a page for when something goes wrong, a list of places to look at in
the game, and better paths. Nothing of what Mod Mallet writes has been
tried in the game yet.

### Added

- Achievements: about two dozen small ones with funny titles. A quiet toast
  shows each one as you earn it, and a new Settings tab "Achievements"
  lists them. The first look at a setup you already worked on records what
  you have earned quietly, without a stack of toasts.
- Eight mallet skins, three free and five unlocked by achievements, chosen
  in the same tab. Mal, the logo, the loading mallet and the thrown mallet
  wear the chosen skin.
- An optional line on the overview with how many of the game's Steam
  achievements you have and which are left. It is off until you switch it
  on, reads only Steam's own files on this computer, and sends and unlocks
  nothing.
- A hidden game: click Mal ten times quickly, or search for "Hammerzeit".
  Hit a grumpy cabbage as far as you can across a snowy hill country and
  beat your own top 5.
- Settings → Debug: the ends of the app's log and the Vortex extension's
  log, the last warnings and errors, versions and the size of Mod Mallet's
  own cache. Buttons test the link to Vortex, read the catalogue anew,
  clear Mod Mallet's own cache (after asking; it never touches the game,
  mods or Vortex), and copy a diagnostics text in which names and home
  folders are replaced by placeholders.
- Check in the game: an optional group of five test places (Solitude
  harbour, Rift Retreat, Windhelm palace, Raven Rock, Honningbrew Meadery),
  each with a console command and what to look for. A place you mark as not
  fine becomes an open item: the overview counts it, and the place file,
  Map collisions and Paths show a mark with your note. A new docs page,
  "Tests in the game", lists the same places.
- A patch you write now warns when it decides something differently from
  another of your patches: the same decision with another value, a hidden
  object that the other patch moves, a move against a taken-back version,
  or a path repaired two ways.

### Changed

- The thrown logo mallet is stable: it only flies as fast as the last
  moments of your drag, stays inside the window and lies still when it
  rests.
- Paths: "As in the game now" is offered for every place, stacked places
  and places to build paths for too, and shows the place without the patch.
  The repair glow plays only when you newly choose a repair, and places
  still being worked on show the checked-in-game mark again.
- Paths laid over swimming stretches are water again, up to just above the
  old water line, so piers and hull tops stay dry. Moving objects apart asks
  the engine which nearby path conflicts to lay anew together.
- The path generator lays far fewer triangles (about twice the game's own
  meshes instead of three and a half times), no longer lays paths on land
  steeper than 36 degrees, and joins stairs to the floors above and below.
  On the reference places its mean quality score rose from 69 to 72 of 100.
- Overview: the share sheet copies only when you press its button. The
  "since your last scan" line keeps the counts, and the names of what
  changed are in "Everything that is open". The tiles of "What waits for
  you" stay inside their panel in a small window.
- The Automatic run starts at once; its forecast is finished in the
  background and no longer touches the screen of a run that has ended.
- The sidebar is a little wider in tall windows, so every page name fits.
- The README text matches the app again, including what the Vortex link
  reads and when actions need the extension.

### Fixed

- The map's tooltip no longer keeps the name of an object behind a place
  pin.
- Hiding a column of the Mods list hides its header too.
- The Patch page follows the entry it is asked to show.
- Script duels are worked out once per scan instead of twice.

## [0.8.1] - 2026-12-17

### Changed

- Map collisions: the decision is laid out as a duel. Each mod's choice
  stands on its own side as a wide button edged in the mod's colour, Both
  and the original game (its sign beside the word) stand between them, and
  undo is a small icon in the corner.
- Map collisions: both mod columns have fixed places from the top, the name
  top left, the menu top right and the locate mark under it, instead of a
  group centred in the column. The mod's colour is a dot before its name.

## [0.8.0] - 2026-12-17

Plan 2, phases 4 and 5: the pages feel calmer and say less, and moving a
harbour's boats and piers takes along what stands on them. Nothing of what
Mod Mallet writes has been tried in the game yet.

### Changed

- The overview is a greeting: the game's picture is large again, with a
  short line from Mal, a big health ring and a forecast of how far one click
  and your own help can get you ("after one click about 70 instead of 47").
  "Fix my Skyrim" and "Just fix one thing" are two large cards, and "What
  waits for you" shows a few tiles in plain words with no mod names. The
  lists with names sit behind "Everything that is open"; "What was read" and
  "Share report" are in the head's menu. After an automatic run the report
  shows the forecast next to the real health.
- Notices differ by form, not just colour: a quiet line for hints and done,
  an amber box for warnings, a red box only for real problems. Each is one
  sentence with at most one button; plugin and part names sit behind an ⓘ.
  This includes the warnings on the Step by step pages.
- Map collisions: the decision sits on one level, with one large segmented
  control (Keep A, Both, Keep B, the game's version) and the undo inside it.
  A decided spot can be pinned to look at again. A mod column's magic wand
  takes only that mod's objects, shows its count and keeps them outlined in
  the mod's colour in 3D. Fast forward moved to the list footer, and "From
  above" has a clearer icon. The spot container is three columns only: each
  side's notes sit in its own column, the pin and menu in the middle.
- Paths page: the counts are filter chips, closed cards are three lines,
  and an open card has one console line with Copy, a short cause and "All
  problems (N)". A repair is drawn green-striped and triangulated, glows
  briefly, and the card says "Repaired: comes into the game with the patch".
  One legend holds the repair too, with a switch "As in the game now / With
  the repair". Places that need a patch offer laying their paths anew first.
- Patch page: a status card on top (name, whether it is in the game, four
  numbers, one button), the notices as one line, tiles on the left and the
  chosen tile's list with its own search on the right.
- The names switch (T) has three states (off, places only, everything) and
  also works in the interior view and the comparison stage. With names off
  the name of what the pointer is on shows in a tooltip.
- The place file left the sidebar; it opens from the search, the map's
  cards, pins and object cards.
- Mods: the detail panel is wider and the dependency arcs can be pointed at
  and chosen. The Toolbox is an even table. Assets' version cards are one
  size. The Asset collisions tabs are called "Mod vs. mod" and "Favourites".

### Added

- Moving a boat, pier or other group takes along the furniture, idle
  markers, X markers and placed characters standing on it; a marker beside
  a wall stays. "Move one side apart" also says whether characters can
  still reach the places that went along, and lays the region's paths anew
  together with that cell's paths conflicts.
- Placed characters are read and drawn as figures in 3D, with a card that
  says who they are; the plugin of moves can carry them along.
- Paths: places with no safe repair get a proposal to lay the region anew,
  rated before it is offered. When a region is laid anew, paths inside a
  building whose collision was read (a tower's foundation) are cut out.
  The generator lays about 30 % fewer triangles at the same quality.
- Assets: the catalogue is kept on disk between runs while the setup stays
  the same, so the page opens fast after the first time.
- Asset collisions: a duel over a script is settled by the plugin that
  uses it, not only by the load order.
- Toolbox: a link that needs an update says why, and shows the version
  Vortex still runs when it differs from the installed one.
- Trimming a mod takes back every broken path mesh its plugin wins, and is
  offered for mods that only break paths.

### Fixed

- The Patch page's report no longer overlaps the page or makes the whole
  page scroll; only the lists scroll, and the chosen tile is remembered.
  "Only write the archive" keeps "What was written" open.
- Paths are no longer cut "inside a building" for objects whose model could
  not be read, so paths under arches and bridges stay.
- A move of an object from a game update plugin is no longer refused as
  "not found".
- "Just fix one thing" opens the search again, also in narrow windows.
- The Paths legend is no longer covered by the 3D view's bottom bar when
  the bar takes two rows.

## [0.7.1] - 2026-12-17

Fixes from a last check of everything built for 0.5.0 to 0.7.0. Nothing of
what Mod Mallet writes has been tried in the game yet.

### Fixed

- Fix my Skyrim and Repair all safe now lay conflict regions anew when the result is rated good and ask about okay ones; places set aside are no longer proposed.
- After *Move apart* the paths of the place are laid anew by itself (good results) or offered; *Put it all back* also takes back the decisions the move made.
- Taking suggestions in a batch no longer deletes decisions made meanwhile and leaves spots pinned for later alone; undoing a pair answer takes its rule back.
- Several rows of one place no longer share one *Kept* state for the region laid anew; a copied file path in the search is confirmed.
- *Fix my Skyrim* no longer stops when you leave its page: the run goes on
  in the background, its progress and report are kept, a step that fails is
  written into the journal instead of ending the run silently, and the run
  is read again in parts after each step.
- Paths built or laid anew: doors that were re-attached to new triangles
  are written, links to the game's own meshes survive, only the cells you
  asked for get new meshes, a build that would become too large is refused
  in words, and the written plugin is read back and compared with the plan
  before it is kept.
- Scanning again after a change: a change to the mod manager's files is
  read in full instead of in part, your own requests to Vortex are not
  mistaken for a mod being installed, and a failed deployment in Vortex is
  noticed (Vortex extension 0.13.1).
- Duels between files: a topic where mods win different files no longer
  gets one winner, byte-identical files are not picked, and a lost file is
  credited to the mod it really came from.
- A damaged piece of a model's collision no longer hides the pieces read
  before it.
- Map collisions, the place file and Step by step's 3D stage: the wand row
  wraps, labels are no longer cut off, the place file counts like the
  overview and can take back any decision, and *Names off* shows names on
  hover only.
- The first-run page fills the window, the sidebar scrolls only its list of
  pages, the Paths page no longer scrolls as a whole, the catalogue stays
  on show while it is read again, and notices about missing parts of the
  Vortex extension are merged into one.
- After *Put it all back* or a new collision, a late automatic laying of
  paths no longer comes back by itself.

### Added

- A few words (spot, passage, duel, patch, winner) explain themselves as a
  tooltip where they appear on the overview.
- The page of a patch shows the read-back proofs of every kind of repair,
  not only of paths.

### Changed

- The sidebar fits small windows: the game, Toolbox and Settings stay in
  view and only the list of pages scrolls.
- The footer of a work list fits in one row, and object names in the
  collision lists have more room.
- The documentation was brought up to date with 0.5.0 to 0.7.0: the
  feature books, the roadmap, the games page, the crate map and the decision
  log index.

## [0.7.0] - 2026-12-17

### Added

- Paths: where two mods' paths cannot be stitched together (two nets over
  each other, a place both changed), the button *Lay the paths of this place
  anew* works out new paths for a region from the world as your patch leaves it
  (winners, hidden things gone, moved things where they stand), joins them to
  the paths around, rates them *Good*, *Okay* or *Experimental*, proves them by
  reading the written patch back, and keeps them only when you say so. On the
  Paths page and in the place file.
- "Fix my Skyrim" goes the whole way in one run: it asks first about the
  mods that make the most trouble (remove, slim down, keep), then a few
  hard pairs with a picture, whether to bring back the game's own version
  where a kept mod stands on it, and where to move things apart. Then it
  runs every step with progress, shows the health score before and after
  and the check list for the game. Paths are taken only where the result
  is rated good; okay ones are asked, experimental ones never. One button
  takes the whole run back, including the rules it made for pairs.
- What you found in the game shows on the places themselves: Map
  collisions, the Paths page and the place file mark a place checked, and
  "not fine" offers to take that change back or to look again. The
  overview says how many places are still to check.

## [0.6.0] - 2026-12-17

### Added

- The game's map of paths (NAVI) is written for every mesh a patch
  changes or lays anew, proved byte for byte against the game's own.
- Search everywhere with Ctrl+K: places, mods, objects, files, findings.
  A place file shows everything going on at one place, each with its fix.
  "What is going on here?" on any object in 3D: which mod places it,
  which version of its model and textures wins, and the alternatives.
  Pinned spots have their own list.
- Overview: "Fix my Skyrim" and "Just fix one thing" as the two ways in,
  and "Next up" in place of the Tasks page, which is gone. Step by step is
  a guide with large cards.

- Map collisions: where two mods' objects stand inside each other, a third
  way beside hiding and keeping: *Move one side apart*. Mod Mallet takes the
  smaller side with what stands on it, looks for a free place around it (on
  water for what floats, on dry land for what stands, clear of doors, piers
  and roads), shows up to four variants in 3D before anything is recorded,
  and then records ordinary moves. Step by step's automatic run only asks
  about these.
- Moving objects by hand follows the ground now: what stands on the land
  goes up and down with a slope instead of floating or sinking (chip
  *Follow the ground* in the move panel).
- Paths for things a mod placed without any are now made by a generator of
  Mod Mallet's own: from the collision of the models and the land, with
  distance from walls, several floors, and door triangles. Where a cell has
  no paths at all it gets paths of its own, linked to the cells next to it;
  where it has, the new paths join the ones that are there. Each result is
  rated good, okay or experimental. Still an experiment: nothing of it has
  been tried in the game.

### Changed

- Map collisions: one compact decision area (mod A, the spot tinted by
  its kind, mod B) with the wand's level in reach, the bigger decision
  (passage, pair, whole mod) as one line, and the 3D view taking the rest.
  Filters in one button, grouping in one list, navigation under the list.
- The page name appears only in the top bar. Explanations moved into
  tooltips. No page scrolls as a whole; only lists scroll inside.
- The Patch page is compact: one main action, notices gathered in one
  line, entries grouped and folded. A mod on the Mods page opens in a
  side panel with tabs.
- Asset collisions: technical files (menu texts, settings, scripts) are
  folded and decided automatically where it is clear; the chosen version
  of an asset is marked; previews are faster.
- Places where a mod's things start switched off in the game (a quest or a
  script brings them in later) are no longer reported as unreadable when
  you ask for paths: they are named as such, and there is nothing to build.

## [0.5.0] - 2026-12-16

### Added

- Mod Mallet no longer scans everything again after each small change. It
  waits until your setup has been quiet for a few seconds and Vortex has
  finished deploying, and after its own requests to Vortex it only reads
  again what they changed. A change of the load order alone is read in
  part. While it updates, the page stays as it was, with a small
  "Updating …" line; new findings are marked. Settings → *Check again
  after changes*: automatically, ask first, or off. Needs Vortex extension
  0.13.0 to know when Vortex deploys.
- Each mod gets a trouble report on the Mods page: how many places and
  other mods it clashes with, how spread over the world, which paths it
  breaks, what it overrides and loses, with a grade and the places as a
  heat map. For a troublemaker there are three ways out, each with a
  preview: remove it, slim it down (keep only what clashes with nothing)
  or let it win. Answers like "Lux Via over JK's around Whiterun" are
  kept as rules for that area. Plugins lying in the game's Data folder
  that no mod manager put there are named.
- After writing a patch, a check list for the game: for each place one
  console command to copy, what to look for, and "fine" or "not fine".
  What you found is kept with the patch.
- Paths and walls now use the game's own collision of a model where it
  has one, not only what is drawn: an invisible wall blocks, a banner no
  longer does. Every kind of path repair is read back after writing and
  proved.
- A top bar with back and forward, where you are, the patch being edited
  and the scan state. One set of icons throughout, notes as slim lines.
  In the 3D views a "T" switch shows or hides the names over objects.

### Fixed

- About twenty smaller faults: the ring and the wand in 3D, small worlds
  without fine land, zoom limits, the link's wording, mods listed without
  a deployment manifest, a change deep inside a mod's folder going
  unnoticed, and others listed in the feature books.

## [0.4.0] - 2026-11-29

### Added

- Step by step first asks which patch to work on, the current one or a new
  one, and then how: Guided or Automatic. Guided asks one question per pair
  of mods and area, such as "Lux Via or JK's around Whiterun?", instead of
  one per place. Automatic, after a warning you tick, runs every step in
  order and takes only what is safe: plugins of mods you switched off, what
  the game already does, a sort with LOOT, face fixes, files of a mod made
  for another, places where one mod clearly builds more, and the patch. It
  lists what it left, shows the health score before and after, and one
  button takes the whole run back.
- Installing a patch switches it and its plugins on in Vortex. The patch
  page says when plugins load after the patch's own (*Load the patch last*)
  and when your setup changed since the patch was written (*Write it
  again*). Needs Vortex extension 0.12.0.
- The game's version as a choice. A passage between two mods has a small
  button with the game's icon that puts the place back as the game had
  it. Keeping one mod's side also brings back the game's objects it stands
  on that the other mod changed, such as the stone bridge at Honningbrew
  under JK's towers where Lux Via made it wooden; a tick turns this off.
  On a single changed object of the game, the wand puts it back as the
  game had it, together with what of its mod stands on it or in it, and
  warns of what would float or overlap.
- Paths are checked in the background after every scan. Each broken place
  says whether a repair is suggested, and *Repair all safe* takes every
  safe repair at once. Doors whose path was lost are attached to the path
  that lies there now. After the patch is written its paths are read back,
  and the Paths page shows what is reachable before and after.
- Mod Mallet finds places where a mod placed buildings or walls without
  paths for characters, and can build paths there on your click. This is
  an experiment: it is never ticked in advance and Automatic never does
  it.

## [0.3.0] - 2026-11-29

### Added

- Picking a side in Asset collisions now changes the game, not only Mod
  Mallet's notes. For textures and meshes, Vortex leaves the other mod's
  loose copies out or loads the plugin of the chosen mod's archive later,
  then deploys once. Before you pick, the page says what each side would
  change, or that a pick can only be recorded. Deciding by your ranking or
  by a favourite deploys once at the end. A version you put into the game
  in Assets stays as you chose it. Needs Vortex extension 0.11.0.
- "Deploy in Vortex now" where a mod you switched off is still in the game
  because Vortex has not deployed since.
- After removing or switching off a mod, the patches made for it are
  gathered in one place at the top of Tasks: "After removing ‹mod›", with
  one recommended step for each mod that is left behind (reinstall it
  without the patch, switch off a mod that is only a patch for it, or
  switch off only the plugin) and one button for all of them. A new check
  finds installer options you chose that no longer fit, and a reinstall
  from Mod Mallet unticks them for you (Vortex extension 0.10.0). Before you
  switch a mod off from inside the app, it says what that would leave
  behind. The dependencies on the Mods page open one mod at a time, two
  steps each way, with removed mods marked; the whole load order is one
  click away.
- Share the report: a button at the bottom of the overview puts the last
  scan on the clipboard as text, or saves it as a text or data file, for a
  forum post or for someone who helps you. Your user name and the folders
  of your computer are replaced, and it says what was removed. On the
  command line: `mallet report --share`.
- On the first-run page and in Settings → Places, every place has a
  "Browse…" button that opens the system's own dialog. The page of all games
  shows a score for every game you have scanned.
- Paths between mods: a Paths page shows where mods broke the paths
  characters walk (a door cut off, a bed, a place they can no longer
  reach), repairs them where that is checked to be safe, and lets you
  connect, block, fill or attach a door by hand in the 3D views, which now
  draw the ways characters walk.
- Working in the 3D views: pick several objects and move them together, a
  ring of tools at the mouse, a compass and step keys, small signs with
  counts in the toolbar, and every key of the app in one list under
  Settings → Keys, where each can be changed.
- Feature books in `docs/src/features/` say how each part of Mod Mallet
  works now; they replace the decision records as the place to read.
- Mal, the rubber mallet, is now always in the corner, and speaks up for what
  is still open: places that lost their way, a patch that is not in the game
  yet or lacks your latest decisions, a scan that is due. One short sentence
  each, with a button that takes you there and "Not now"; nothing ever blocks.
  In Mal's menu, "Hide Mal…" lets you choose to see Mal only when there is
  something to say, or not at all; Settings → General brings Mal back.
- When Skyrim itself rewrote your load order at its last start, Mod Mallet
  now says which plugins it switched off and why, usually a plugin they
  need that is missing or whose mod is switched off. On a click, Vortex
  switches those mods on or the plugins off. And when Vortex warns that
  another program changed your load order: that was the game, not Mod
  Mallet.
- Merging stacked doors now also re-attaches the paths of the characters
  to the door you keep: the door triangles of the hidden doors are written
  into the patch's plugin Mod Mallet - Paths, and the door's card checks
  that characters reach the kept door and walk through it.
- Mod Mallet notices when you keep choosing the same mod: for meshes,
  textures, faces, other files or buildings, or one mod over another. A
  small rubber mallet in the corner, Mal, counts the favourites waiting and
  now and then hops about; click Mal, and a panel says what it found ("you kept it
  14 of 15 times") and offers to prefer it in the conflicts still open,
  with a list of each and one undo for the whole batch. Where a preference covers a conflict, the collisions,
  the guided review and the asset collisions mark it "suggested: your
  preference". Settings → Preferences lists what was learned, lets you set
  your own preferences, and switches learning off. Decisions that only
  took a suggestion count little, and nothing leaves your computer.
- After a Steam update of Skyrim Special Edition, Mod Mallet says which
  script extender plugins no longer fit before you start the game: it reads
  the game's version from its program and what each plugin says about the
  game versions it was built for. Each finding says how bad it is and the
  way out: wait for the author's usual quick rebuild, install a newer
  version Vortex already knows, switch the mod off on a click, or roll the
  game back. The script extender, the Address Library, plugins made for the
  game before 1.6, plugins that need a newer script extender, patches whose
  masters were updated under them and LOOT's warnings about versions are
  checked too. The overview shows at the top what changed since your last
  scan ("the game updated from 1.6.1170 to 1.7.104; these 4 plugins no
  longer fit"), and the toolbox counts the plugins that fit and shows
  PapyrusUtil, powerofthree's Papyrus Extender and JContainers.
- A mod you switched off that the game still loads, because Vortex left an
  old copy of its plugin in the Data folder, now gets a way out: on a
  click, Vortex switches that plugin off in its list of plugins, together
  with the plugins that build on it (asked first), and shows you the list.
  The mod's page in Mods says first that its collisions stay until then,
  and a button shows the files in the Data folder for you to move out.
  Once the plugin is off, a note names the files still lying there. Needs
  Vortex link 0.9.0; update the link in the toolbox.
- The toolbox lists the modding tools Vortex knows for your game (SSEEdit and
  its variants, FNIS, Wrye Bash, BodySlide) with what each is for and whether
  it is still where Vortex expects it. Findings about plugins that need
  cleaning say which of them to use.
- Vortex link 0.8.0: a button in the toolbox adds Mod Mallet to the tools on
  Vortex's dashboard (and takes it off again), so you can start it from
  there. Nothing is added unless you press it. Update the link in the
  toolbox to get it.
- Oblivion Remastered is found and read: its plugins, load order and
  archives, with the checks that need only those. Its Unreal mods are
  listed with the mod each came from. Collisions, assets and the
  catalogue say why they stay empty for this game: it draws with Unreal
  Engine, not with the meshes and textures in its Data folder.
- A Vortex deployment of a game that was moved to another drive is read
  where it lies instead of stopping the scan.
- Where hiding an object takes away the paths characters walk on, Mod
  Mallet now says what they could no longer reach: a door, a bed, a
  forge, a place of the map, or a spot a quest sends them to, and where
  they would only get by a long way round. The collisions page draws the
  way before in grey, the way round in green, and marks in red where no
  way is left.
- A mod you switched off in Vortex that the game still loads is named in
  the tasks, with the files that keep it there and what to do; its
  collisions say so in the worklist.
- What you decided about a mod is kept when you switch it off. While the
  game no longer loads it, those decisions wait: they do not count and do
  not go into the patch, and the patch page says how many wait. They are
  back when you switch the mod on again.
- A mod that collides with very many others is shown where you work: first
  among the recommendations, on the mods page and on the collisions page.
  It says what relies on the mod before it suggests removing it, points to
  the clear suggestions where most of its places are clear, and switches it
  off in Vortex on a click.
- Objects can be moved a little to one side instead of hidden, so both
  mods' buildings stay: arrows, up and down and turning in the object card
  of the 3D views, alone or with the parts the magic wand took, with the
  overlap measured again as you go. Mod Mallet writes the moves into a
  small plugin, Mod Mallet - Moves, which Vortex installs on your click;
  remove it there to put everything back.
- Mod Organizer 2 as a second mod manager. Choose it on the first-run
  page or in Settings → Places; Mod Mallet finds global instances by
  itself and takes the folder of a portable one. It reads the profile in
  use, the mods' folders and the overwrite folder the way the game sees
  them, and never writes into Mod Organizer's files: where it would fix
  something in Vortex, it tells you what to click in Mod Organizer
  instead. On the command line: `--manager mo2`.
- Which plugin needs which: each mod's page shows what its plugins need
  and which plugins of which mods need them, on a strip of the whole load
  order. The tab "Dependencies" on the Mods page draws every active plugin
  and its links, with a search; pick a plugin to see both sides.
- Doors that mods stack on top of each other are found, the game's doors
  included: on the collisions page as the kind "doors", each shown with
  where it leads, whether characters walk through it, and which one to
  keep. "Merge into this one" hides the others and leads the doors on the
  other side to the kept one, through the plugin Mod Mallet - Moves.
  Re-attaching the characters' paths to it comes with the repair of the
  paths (ADR 0067).

### Changed

- Large objects of the distant view, such as big rocks, are no longer
  "needed, stays": they can be hidden anyway, with the warning that they
  may still show from afar until the distant view (LOD) is generated
  again with DynDOLOD or xLODGen. Doors with a way through and objects a
  quest needs stay locked (ADR 0046).
- The card of an object picked in a 3D view is much smaller: the number
  in its plugin is a small ID in the corner, every explanation sits behind
  a small ⓘ at its line, warnings keep their sign and a short line, and
  whether characters can get to a place is a sign and a few words. The
  actions stay in the same places (ADR 0105).
- A click on the sign of what is hidden without a conflict in the
  collisions' list makes those objects glow in the 3D view for a moment.

### Fixed

- When Vortex still runs an older Mod Mallet link, the answer now says to
  restart Vortex and offers the button, instead of asking to install the
  extension again.
- The ranking's confirmation no longer says it changes the load order for
  every pair: it counts the pairs the mod manager is asked to change.
- The health score and the Tasks page now tell the same story: a note
  about recent crashes, a mod that is only near a crash and meshes of
  another game are no longer counted as things that can crash the game
  while Tasks lists them under "Good to know" or as recommendations. The
  findings about script extender and game versions have weights and steps
  of their own. The number of things to do in the sidebar, on the overview
  and on the Tasks page no longer counts findings that belong to a duel of
  files a second time.
- A crash in a script extender plugin of Fallout 4 (and of every other game
  with an extender of its own) is now traced to its mod (it was looked up in
  Skyrim's folder),
  and the extender's own libraries are never blamed.
- For Oblivion Remastered the places page names the same list of deployed
  files the scan reads.
- A setup changed while Mod Mallet was closed is noticed when it starts: it
  scans again by itself, or Mal says a scan is due.
- Settings is no longer a button that does nothing on the first run, a
  failure to save or to read is no longer called "The scan could not be
  completed", "Share report" says when there is no scan to share yet, and
  the German About page has its tagline. The switches in Settings, the
  filters of Compare and the places of the map are switches like the rest
  instead of tick boxes.
- The scan's step "Checking collisions" is called "Checking your setup",
  since it runs every check, and Oblivion Remastered has its line while it
  scans.
- The legend of the paths in a 3D view no longer scrolls sideways or cuts
  its text: it had taken over a rule of the paths page's legend.
- With Mod Organizer 2, Mod Mallet now finds what lies in your mods' folders
  outside a scan too: its patch once you installed it, the plugins whose
  objects you move, the Address Library and Base Object Swapper in the
  toolbox, and each mod's version of a texture or file when you compare two
  mods. Plugins of mods you switched off are recognised, and a step you take
  in Mod Organizer yourself no longer counts as a change that did not work.
  The hint for plugins that need cleaning says how to start SSEEdit from
  Mod Organizer.
- Adding Mod Mallet to Vortex's tools now works for Enderal Special Edition
  and Oblivion Remastered too (Vortex link 0.9.1; update the link in the
  toolbox).
- When two mods are compared, the picture and the file comparison show the
  same version of each mod, and "the game's original" is the game's own file,
  never a third mod's. "Nothing to decide" is only offered when every file
  was compared. "Decide again" says that a plugin rule already given to the
  mod manager stays there.
- After you put a version of a thing into the game from the catalogue, its
  versions are read again, so "in the game" shows the new state.

## [0.2.2] - 2026-11-19

### Changed

- Fewer words on the pages: introductions and notes that only repeated
  what the page shows are gone. What still helps, such as how the score
  comes about or how to steer the 3D views, sits behind a small ⓘ beside
  the control it belongs to.

### Fixed

- The bar over a 3D view no longer jumps when the magic wand changes its
  level: it keeps room for the longest text.

## [0.2.1] - 2026-11-19

### Changed

- The hammer and gear also show wherever Mod Mallet waits for something:
  in the scan button in the sidebar, while the catalogue of things reads
  the plugins, while versions, pictures, interiors and objects up close
  load.

## [0.2.0] - 2026-11-19

### Added

- While Mod Mallet scans, the hammer of the logo drives the teeth of a gear
  in, one stroke at a time; the gear moves on by one tooth and its teeth
  grow out again. Large on the first scan, small beside "Scanning…" on
  every later one, and still for people who asked their system for less
  motion.

## [0.1.0] - 2026-11-19

The first counted version: everything built so far. Mod Mallet is in
development; this version is tested on one real setup of Skyrim Special
Edition with Vortex.

### Find

- One list of what is wrong, most severe first, and an overview with a
  health score and the things that lower it most.
- Missing masters, script extender plugins the game switched off, plugins
  LOOT warns about, generated plugins such as a Bashed Patch or DynDOLOD
  that are older than what they were made from.
- Installer options that would be ticked now but were never installed.
- Characters with dark faces, meshes made for another game or for the 2011
  Skyrim, missing textures, also when they sit in a switched-off mod.
- Objects of different mods that collide on the map, and things that
  several mods bring in different versions.
- Paths characters walk on that a later mod undoes, and doors it cuts off.
- Recent crash reports, with the mods they point at and how sure that is.
- Suggestions about whole mods: two that collide widely, one of which
  little is left, the same mod twice.
- The other Bethesda games are found and get the checks their shared file
  formats allow.

### Understand

- The map of a world on the game's own land and level of detail, in 3D,
  with the places of the game and of the mods.
- A place up close, with the objects as the game places them; interiors
  in 3D.
- Collisions one spot at a time: one column per mod and their shared
  choices in the middle, markings for what each mod brings and what a
  patch would hide, and a warning where characters walk.
- A magic wand that picks what belongs together, from the object alone up
  to the whole structure.
- Faces, meshes and textures of every mod side by side; a catalogue of the
  game's things with outfits as sets.
- Going through the setup step by step, and tasks ordered by what to do.

### Fix

- Vortex reinstalls a mod with the options it missed, switches a mod off,
  or puts one version of a thing into the game through its file
  overrides.
- A patch of Mod Mallet's own hides colliding objects. It comes in parts
  with an installer, so it can be shared.
- The toolbox says what the setup needs besides its mods: Vortex and the
  link to it, the script extender, LOOT and others, each with the one thing
  to do about it. Updating the link shows that it landed and asks for
  Vortex's restart.

[Unreleased]: https://github.com/kayjix/mod-mallet/compare/v0.29.0...HEAD
[0.29.0]: https://github.com/kayjix/mod-mallet/compare/v0.28.0...v0.29.0
[0.28.0]: https://github.com/kayjix/mod-mallet/compare/v0.27.0...v0.28.0
[0.27.0]: https://github.com/kayjix/mod-mallet/compare/v0.26.0...v0.27.0
[0.26.0]: https://github.com/kayjix/mod-mallet/compare/v0.25.0...v0.26.0
[0.25.0]: https://github.com/kayjix/mod-mallet/compare/v0.24.0...v0.25.0
[0.24.0]: https://github.com/kayjix/mod-mallet/compare/v0.23.0...v0.24.0
[0.23.0]: https://github.com/kayjix/mod-mallet/compare/v0.22.0...v0.23.0
[0.22.0]: https://github.com/kayjix/mod-mallet/compare/v0.21.0...v0.22.0
[0.21.0]: https://github.com/kayjix/mod-mallet/compare/v0.20.0...v0.21.0
[0.20.0]: https://github.com/kayjix/mod-mallet/compare/v0.19.0...v0.20.0
[0.19.0]: https://github.com/kayjix/mod-mallet/compare/v0.18.0...v0.19.0
[0.18.0]: https://github.com/kayjix/mod-mallet/compare/v0.17.0...v0.18.0
[0.17.0]: https://github.com/kayjix/mod-mallet/compare/v0.16.0...v0.17.0
[0.16.0]: https://github.com/kayjix/mod-mallet/compare/v0.15.0...v0.16.0
[0.15.0]: https://github.com/kayjix/mod-mallet/compare/v0.14.0...v0.15.0
[0.14.0]: https://github.com/kayjix/mod-mallet/compare/v0.13.3...v0.14.0
[0.13.3]: https://github.com/kayjix/mod-mallet/compare/v0.13.2...v0.13.3
[0.13.2]: https://github.com/kayjix/mod-mallet/compare/v0.13.1...v0.13.2
[0.13.1]: https://github.com/kayjix/mod-mallet/compare/v0.13.0...v0.13.1
[0.13.0]: https://github.com/kayjix/mod-mallet/compare/v0.12.0...v0.13.0
[0.12.0]: https://github.com/kayjix/mod-mallet/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/kayjix/mod-mallet/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/kayjix/mod-mallet/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/kayjix/mod-mallet/compare/v0.8.1...v0.9.0
[0.8.1]: https://github.com/kayjix/mod-mallet/compare/v0.8.0...v0.8.1
[0.8.0]: https://github.com/kayjix/mod-mallet/compare/v0.7.1...v0.8.0
[0.7.1]: https://github.com/kayjix/mod-mallet/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/kayjix/mod-mallet/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/kayjix/mod-mallet/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/kayjix/mod-mallet/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/kayjix/mod-mallet/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/kayjix/mod-mallet/compare/v0.2.2...v0.3.0
[0.2.2]: https://github.com/kayjix/mod-mallet/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/kayjix/mod-mallet/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/kayjix/mod-mallet/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/kayjix/mod-mallet/releases/tag/v0.1.0
