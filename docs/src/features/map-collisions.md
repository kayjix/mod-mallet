# Map collisions

Scope: How collisions between mods' placed objects are found (boxes, models, touches, duplicates by model, stacked doors, passages, objects the game relies on), how they are worked through as a list of places, spots and passages, and how every object explains its state.

Decisions this book replaces as the place to read: [0023](../adr/0023-placed-objects-by-their-bounds.md), [0032](../adr/0032-objects-of-the-game-that-mods-move.md), [0039](../adr/0039-collisions-checked-with-the-models.md), [0040](../adr/0040-collisions-as-a-worklist.md), [0046](../adr/0046-why-the-game-relies-on-an-object.md), [0067](../adr/0067-stacked-doors-are-merged-into-one.md), [0072](../adr/0072-passages-where-two-mods-build-the-same.md), [0100](../adr/0100-duplicates-by-model-and-own-plugins-are-no-patch.md), [0102](../adr/0102-every-object-says-why.md), [0117](../adr/0117-objects-of-the-game-brought-back.md).

Related books: [Working in the 3D views](3d-interaction.md) (the wand, picking, moving, the object card), [Step by step](step-by-step.md) (the same collisions decided place by place), [Decisions, patches and the plugins Mod Mallet writes](patches-and-written-plugins.md) (what a choice turns into), [Paths characters walk](paths.md) (walkways, reach and repairs that the spot panel shows).

## What it is for

Two mods that change the same town often both put a building, a tree or a
door where the other already has one. The game shows both: the same house
twice, a tree through a roof, two doors flickering in one frame. Neither mod
is broken and no mod manager shows it, because the two mods change different
records. Map collisions finds every such spot, shows it in 3D, and lets the
user decide what stays; the patch then hides the rest while the game runs.

## How it works now

### What the scan compares

The scan finds collisions in `mallet-analysis`: `objects.rs` (pairs of
objects), `objects/passages.rs` (passages), `doors.rs` (stacked doors) and
`contact.rs` (the test on triangles). The facts come from the game adapter
(`mallet-game-bethesda`, `objects.rs`, `doors.rs`, `models.rs`).

- **What is read.** Of every placed object (`REFR`) whose base is a `STAT`,
  `MSTT`, `SCOL`, `TREE`, `FURN`, `CONT`, `DOOR` or `ACTI`, the version the
  game uses. Objects the winning version deletes or switches off are left
  out. Objects the game itself places are left out, unless a mod moves or
  swaps them (next point). Objects of the game that the winning version
  switches off or deletes are kept apart, with how the game has them
  (`ObjectFacts::removed_game_objects`). For every object of the game a mod
  moves, swaps, switches off or deletes, every plugin's version is kept in
  load order, the game's own first and the winner last (`Moved::versions`,
  `RemovedGameObject::versions`, `ObjectVersion`): the version the game
  would use without some plugins is the last one by none of them (ADR 0117).
- **Objects of the game that a mod moves or swaps** count as that mod's
  (`PlacedObject::owner`). Moved means at least 32 units (about 45 cm) away,
  turned by at least 0.1 radian about one axis, resized by at least a tenth,
  or put into another cell (`MOVED_DISTANCE`, `MOVED_TURN`, `MOVED_SCALE`).
  Swapped means the mod's version places another base object, another model,
  where the game has it (`Moved::base`, Lux Via's wooden bridges at
  Honningbrew). The game's own versions of those objects are read in a
  second pass. A duplicate or an overlap with a **moved** object is reported
  only if the move causes it (`caused_by_moving`); a touch only if the two
  did not already touch as the game has them (`touched_as_placed_by_the_game`).
  Both compare the game's version: its base where the mod swapped it, at the
  game's place; the game's model is read for that. A **swapped** object
  counts as the swapper's part for every clash it has now, also with what
  another mod built against the game's version (a guard tower standing on
  the game's stone bridge, where Lux Via made it a wooden one): the swap
  changed what the tower stands in (rule R7, `GameVersion::Placed`'s
  swapped flag). Before 2026-12-20 such a clash was dropped as "there as the
  game has it", and the bridge showed no collision under JK's towers.
- **Such an object keeps its record.** A spot or passage part names the
  object by its record, under the game's plugin (`Skyrim.esm:03AC46`), and
  the side it counts as separately (`SpotPart::plugin`, Lux Via). So hiding
  it names a record that exists, the views find it, and the window's rule
  for objects of the game holds: keeping the other side, a spot's or a
  pair's choice, and the suggestion never hide it (`goesWithSide`,
  `isChangedGameObject` in `patch.ts`). Before 2026-11-29 such a part was
  named under the mover (`Lux Via.esp:3AC46`), a record that does not exist:
  hiding it wrote a swap line that did nothing in the game, and the view did
  not hide it either.
- **Large references** of the game's worldspaces are read with the game's
  versions of objects (`Collector::add_game_versions`), never from the first
  reading of the game's plugins, which leaves the worldspaces out when the
  land comes from the cache. So a fresh and a cached scan agree on which
  moved objects of the game are large (not hideable); before 2026-11-29 a
  cached scan took them as hideable.
- **Solid.** A base object counts only if it has a model, and the model is
  not under `markers\`, does not lie in an `effects\`, `plants\` or `water\`
  folder, and its file name does not contain `marker` (`is_solid`).
- **Natural.** A model in a `landscape` folder (anywhere in its path), or
  snow laid over other things, is a piece of landscape (`is_natural`): a
  folder or file of drifts, covers or piles of snow (`snowdrift`,
  `snowcover`, `snowpile`, `snowcube`, `snowshader`), or a file that is
  snow only (`…snow…only`). A snowy variant of something built (a house, a
  table, Dawnguard's Snow Elf ruins) is not natural. Two natural objects
  never collide; a natural object can stand inside another, but never
  touches it.
- **Size and turn.** An object's box is its base's bounds (`OBND`), scaled
  and turned as placed: clockwise about the world's z, then y, then x. The
  3D views and the test on models use the same order.
- **Pairs that know each other are left out** (`Owners::related`): two
  plugins of the same mod, a plugin and its master, and two plugins that a
  third plugin has both as masters. Mod Mallet's own plugins of moves and
  paths (`mallet_core::patch::is_own_plugin`) do not count as such a third
  plugin, so installing a patch never makes collisions vanish.
- **Neighbours.** Objects are sorted into squares of 1,024 units (a quarter
  cell) per place; an object whose box reaches into more than 256 squares is
  not compared at all. Each pair whose boxes meet is compared once.

### Kinds of collision

Each pair of objects of two plugins is at most one of these (`clash`):

| Kind | Rule | Finding | Confidence |
|---|---|---|---|
| Built twice (`duplicate`) | Same base record, or the same **family of models**; less than 32 units apart; each axis turned less than 0.1 radian from the other's; sizes differ by at most a tenth of the larger | `objects.duplicated` (or `plugins.contained`, below) | likely |
| Inside each other (`overlap`) | The smaller box's longest side is at least 100 units (about 1.5 m); at least half of the smaller box lies in the larger (measured at 5 × 5 × 5 = 125 points) and the overlap fills at least a tenth of the larger; where both models are read, they must also cross | `objects.overlapping` | hint |
| Touch (`touch`) | Boxes meet, not an overlap, neither object natural, the smaller at least 100 units long; both models are read and their surfaces cross over at least 16 units (about 25 cm) | `objects.touching` | hint |
| Doors (`door`) | Stacked doors, see below | `doors.stacked` | likely |

- **Family of models** (`model_family`): the model's path in lower case
  with backslashes, without a leading `meshes\` and `.nif`, and without an
  end that marks a snowy variant (`_heavysn`, `heavysn`, `_lightsn`,
  `lightsn`, `_snow`, `snow`). Names of base objects are not compared.
- **Boxes find candidates, models decide.** The engine asks for the models
  of the overlap and touch candidates (`models_to_check`), reads only those
  from the files the game uses, and hands their triangles to the analysis
  (`ModelFacts`). Every edge of one model is tested against the nearby
  triangles of the other in a grid of at most 24 cells per side; the length
  of the box around all crossing points is the spot's **depth**. A model
  with more than 200,000 triangles is not read (`models.rs`), and more than
  60,000 triangles of one model in the shared space count as "not known"
  (`contact.rs`); then the boxes decide an overlap, and no touch is
  reported. **Collision where both have one** (ADR 0119): where both
  models have a Havok collision, its triangles are the ones tested (what
  the game lets bump, `ModelMesh::solid`, `mesh_crossing` in `objects.rs`);
  otherwise both are tested as drawn, so a model with a collision is not
  weighed against one without.
- **One finding per pair of plugins and kind**, with the number of spots and
  up to five examples, subject `Subject::Pair` with the parties in the order
  of their names (independent of the load order).
- **Contained plugins.** Where at least 70 % of a plugin's solid objects
  (and at least 5) are built twice in the other plugin, the duplicates
  become one finding `plugins.contained` instead: the smaller plugin is
  inside the larger.
- **The copy to hide.** Of two copies, the part of the plugin that places
  fewer solid objects is marked `suggested`, if it can be hidden.
- A spot part is `hideable` in the scan when the object is neither
  persistent nor a large object of the worldspace. The window asks the
  game's ties (below) before it actually hides.

### Stacked doors

`doors.rs` reads every door, the game's included (a placed object whose base
is a `DOOR`, or one with a teleport `XTEL`), with its enable parent, whether
its base has a model, and the door triangles of the navigation meshes the
game uses. The game's own plugins are read once and kept in the cache
(`doors-3`).

- A door switched off at the start, or one whose base has no model, never
  stacks.
- Two doors stack when they lead to the same door or room (outside:
  destinations within 512 units, about 7 m), however each is turned, and
  stand at most 96 units (about 1.4 m) apart, or, for doors wider than
  that, within the narrower one's half width (at most 256 units): a city
  gate 7.5 m wide set a little further out and turned to fit a wall is one
  doorway with the other mod's gate. Or they stand at most 96 units apart,
  turned alike or turned round (within 262 thousandths of a radian, about
  15°), with their openings over each other: sideways within the narrower
  door's half width (32 units where a box is unknown), at most 48 units in
  depth and 32 in height. A door's width is the longer side of its box seen
  from above; a gate's model is often wider along y than along x.
- Two doors of the same plugin stack only as copies (same base, within 8
  units, turned the same about every axis) and not if both lead somewhere
  and back. Doors without a teleport stack only as such copies, whoever
  placed them. A group made of the game's doors alone is not reported.
- A group is one spot of kind `door` (`MapSpot.doors`, a `DoorGroup`) and
  one finding `doors.stacked` per pair of plugins. Pairs of objects in one
  door group are not also reported as collisions of two objects.
- Each door of a group says where it leads, whether the door there leads
  back, whether characters walk through it and its other side, how many
  things refer to it, whether it is in front, and how far it stands from
  the first. Doors within 2 units in depth flicker.
- **The other side.** Each plan names the door the kept one leads to
  where that door stands among stacked doors of its own (`DoorMerge.across`):
  the two groups are the two ends of one way. Where only one side stacks,
  the plan alone leads every door that led to a hidden door to the kept
  one, so no way ends at a hidden door.
- **Doors put together by hand.** The desktop app keeps pairs of doors
  the user merged by hand with the settings (`door_merges`); the scan reads
  them (`ScanOptions::door_merges`, `DoorFacts::by_hand`) and joins them
  into a group like stacked doors (`DoorGroup::by_hand`). A pair is
  refused, and then not joined, where the doors are the same, one has no
  model, they stand in different cells or worldspaces or more than 1024
  units (about 15 m) apart, lead to places apart, or one leads to the
  other (`DoorRefusal`). The command line keeps no such pairs. Each scan
  keeps its doors in the cache (`last-doors`) so that the window can show
  what merging two doors means at once (`door_merge`).
- **A merge by hand that no longer holds** (`doors.merge-refused`,
  warning, likely): where a pair kept with the settings is refused by a
  later scan (a mod moved a door away or made it lead elsewhere, or one is
  gone), it is no group, so nothing leads to the kept door any more and
  the door the merge hid stays hidden on its own. The scan says so, one
  finding per pair of plugins with the reason of the first pair, and lists
  each pair (`ScanReport::door_merges_refused`, `RefusedDoorMerge`). Its
  row in the overview's list of what is open offers *Take the merge apart*: it forgets the pairs, shows the doors
  they hid again, and scans again.
- **The plan per door** (`DoorMerge`): the others are hidden; doors
  elsewhere that led to a hidden door lead to the kept one
  (`RecordChange::Teleport`, the arrival moved where the doors stand more
  than 4 units apart); door triangles that named a hidden door name the
  kept one (`RecordChange::NavmeshDoor`). Where the doors lead to places
  apart (`DoorGroup::apart`), keeping one only hides the others, and their
  places are listed as lost.
- **The suggested door** is first one that no other door's plugin put aside
  (changed), then the highest score: leads back 4, characters walk through
  it 2, through its other side 2, plus the number of things referring to it
  up to 5; then the plan with the fewest changes and losses, then the door
  in front.
- The teleports go into `Mod Mallet - Moves.esp` with the moves; the door
  triangles into the plugin of paths (see the patches book). Both follow
  from the spot's decision when the patch is written; they are not choices
  of their own.

### Passages

A passage is where two mods build the same thing (`objects/passages.rs`), per
pair of plugins and worldspace or cell:

- It starts from the pair's collisions of every kind.
- Each side grows through its own non-natural parts whose boxes come within
  8 units (about 11 cm) of a part already in, never into a wide flat part
  under the one it comes from (at least 490 units wide and at most a sixth
  as tall).
- A grown part joins only where it comes within 64 units (about 90 cm) of
  the other side's parts, and no farther than 2,048 units (about 30 m) from
  a collision of the two. A side grows to 3,000 parts at most.
- What hangs together is one passage. Fewer than 2 spots, fewer than 2 parts
  on a side or fewer than 5 parts in all is no passage.
- **What would float comes along: take-along by support** (`attach`,
  `Support::goes_with`). Each side takes, link by link, its mod's parts
  that are held up **only** by what it takes, so that nothing of a version
  given up hangs in the air: a roof on its posts, a beam set into them, a
  shield on a railing, the bowls on a bookcase. A part is held up by what
  it is set into (a quarter or more inside), what it rests on (a point of
  its underside within 16 units and its middle at least a quarter of the
  holder's height higher) or what it hangs from (at most half the holder's
  length, beside its upper part without reaching above it or down to its
  foot, or right under it). Every holder counts, of any plugin, the game's
  moved objects and rocks included (`Grid::covering`), and the part goes
  only when all of them go: a part that also rests on the other side's
  version, on another mod or on a part of its own mod outside the passage
  stays. Being connected or alike is not enough: the next segment of a
  long wall stands on its own and stays.
  - **The ground keeps a part**: its lowest point within 96 units (about
    1.4 m) above the land under its box, or below it (the land is known
    every 512 units, `Land`); inside, or where no land is known, within
    105 units of the passage's lowest point. A rock, a wide flat part at
    the bottom (a floor, a slab, a road) the part rests on or is set into,
    and a part 490 units long or more and 8 times as long that it rests on
    are ground too. A banner on a long wall still hangs from it.
  - A part is at most 4 times as long as its longest holder unless shorter
    than 490 units; held by a single part it is at most twice as long when
    set into it, half as long when resting on it, half as long when
    hanging. Nothing farther than 420 units (about 6 m) from the passage's
    box comes along.
- **Summary** (`MapPassage`): both plugins, each side's parts, the spots,
  the twins (parts of the same family of models within 12 units), how much
  of each side's room lies in the other's parts (thousandths), the room of
  each side, and the severity: **built twice** (`Doubled`: at least 2 twins
  and at least one per five parts of the smaller side), **inside each
  other** (`Inside`: a quarter or more of the side with less room), else
  **across each other** (`Crossing`). Passages are sorted by severity, then
  by parts.
- **Objects of the game in or under it** (`MapPassage::game`,
  `objects/passages/game.rs`, ADR 0117): every object of the game that a
  side (its plugin, or one naming it as master) changed, and that is one of
  the passage's parts, that a side's parts are held up by as the game would
  have it without the other side (the rule of support above, the ground
  included: the game's `Bridge01` is a piece of landscape and still counts),
  or whose game version stands inside the passage's box. For each: who wins,
  where it stands now, which side changed it, which side's parts rely on it,
  and the version keeping each side takes back (without the other side) and
  the version keeping the game's takes back (without both), each with its
  plugin, base, model, pose and whether it is switched off (`TakenBack`);
  none where that is the version the game uses already.

### Why the game relies on an object

The game crate reads once per setup every pointer at placed objects
(`mallet_game_bethesda::anchors`): enable parents, linked references,
activate parents, teleports, location roles and script properties of placed
objects; forced aliases and script properties of quests; special objects of
locations; places and targets of AI packages; the large objects of each
worldspace (joined over all plugins). The engine keeps the index per setup
and answers `object_anchors(world_or_cell, objects)` with reasons and a
verdict (`mallet_core::anchors::ObjectAnchors`). The first question reads
every plugin (1.4 to 4 seconds on a setup of about 400 plugins); later ones
take no time.

- **Locked**: a door with a way through (`teleport-door`), or a quest's
  forced alias (`quest-alias`). Never hidden.
- **Careful**: activates or switches others, others link to it, a location
  role, an AI package, a script, drawn from afar, a large object of the
  worldspace (it may still show in the distant view until LOD is generated
  again), or persistent without anything found that uses it. May be hidden
  with a warning that names the ties.
- **Free**: nothing ties it.
- Ties to something deleted or switched off for good are listed but do not
  count.

### The window: one worklist and one stage

The page is `Collisions.tsx`, which holds the state and the decisions; the
rest is split by what it draws: `collisions-model.ts` (items, groups,
sortings and the rules that order them), `collisions-items.ts` (the scan's
spots as items), `collisions-list.tsx` (the worklist and its marks),
`collisions-spot.tsx` (the spot's panel), `collisions-stage.tsx` (the 3D
view) and `collisions-pair.tsx` (a pair of mods decided as a whole). It reads
the scan's spots and passages and the
shared decisions (`decisions.ts`, ADR 0081), and writes choices into the
patch being edited. Nothing changes in the game until the patch is created
and installed on the patch page.

- **Which spots are listed** (`useItems`): the spots of collision findings
  that are not set aside and that name their objects (a spot key). A spot
  that names no objects is not listed; its finding folds into "Also" below
  the list. Doors are their own kind.
- **Deep crossings** are a kind of the window, not of the scan: a touch
  whose depth is at least 140 units (2 m, `DEEP`).
- **Grouping**: by *Region* (default), *Mod pair* or *Passage*. A region is
  the nearest marker of the game's map in that world (or "Inside: cell");
  a city inside its walls (RiftenWorld) takes the markers of the world it
  is drawn on (`worldShowing`); without a marker, the world. Grouped by passage, each passage is a group,
  and the spots in none fall back to their region.
- **A passage's group is a checklist** (`work-rows.ts`): it lists every
  spot of the passage that the search and the pinned filter let through,
  decided or not; the open ones first, then the decided ones, each part in
  the group's order. Deciding a spot moves its row down, never out, and a
  passage decided in full stays listed. "Hide decided spots" leaves decided
  spots out of every other group only, and "Go to conflict" leaves it
  as it is for a spot whose passage lists it anyway. Previous and
  next keep the group's order, without the decided spots moved down.
- **Spots near each other without a passage.** Spots of the same finding
  and place within 600 units (about 8.6 m) of each other, chained, form a
  small passage of the window (`passagesOf`, `PASSAGE`) for "Hide it in
  this passage"; spots in a scanned passage use that. On a real setup of
  about 400 plugins almost every spot had a neighbour within 300 units,
  and 14 m (ADR 0040) joined groups that are apart.
- **Decisions** (`patch.ts`, `decisions.ts`):
  - a spot's own choice `spot:<finding>|<plugin:id,…>` (sorted object
    names, so it survives a new load order), value a plugin to hide, `null`
    to keep both, or `keep:<plugin>|<id>` for doors;
  - a pair's choice under the finding's id; choosing for a pair drops its
    spots' own choices;
  - `object:<plugin>|<id>` for an object hidden (value the plugin) or shown
    again on purpose (`null`);
  - `move:<plugin>|<id>` for a move; `pin:<spot key>` for a pin (kept in
    the book, in no patch).
  - **What decides a spot** (`decisionAt`): its own choice; else its
    finding's; else its objects hidden on their own: all hidden parts of
    one plugin with none of that plugin shown means that plugin, all parts
    but one hidden means keeping that one. Otherwise the spot is open.
- **Hiding with the wand.** Each mod's column offers to hide its part with
  what the magic wand above the view takes from it at its level
  (`objectsWithWand`, `wand-parts.ts` `takenWith`), not with a radius.
  Free objects go; tied objects go unless locked, and are counted "with
  care". The objects are hidden on their own with a note `around` the spot.
- **The game's icon** on *Original game* and on the card's *Back to the game's version* is read from the game's program on
  this machine (`game_icon`, the picture nearest 32 pixels of its first
  icon in the program's resources, `pe.rs`); a drawn sign of the game
  stands in where it cannot be read. Nothing of it ships with Mod Mallet.
- **Objects of the game brought back** (`restores.ts`, ADR 0117): keeping
  one side's version also takes back, as the decision `restore:<plugin>|<id>`,
  the other side's change of the objects of the game in the passage
  (`passageRestores`): the version the game would use without the other
  side (every object of the game the other side changed in the passage,
  needed or not, rule R7; there is no tick to turn it off: a passage is
  decided as a whole, and *Both* or *Undo* is the way out). Keeping **the
  game's version** (`keepPassage(..., "game")`)
  hides every part of both sides whose fate is *go*, gives every spot the
  second plugin, and takes every object of the game the passage names back
  to the version without both. Keeping both takes nothing back. A passage
  counts as kept as the game's when both sides' hideable parts are hidden
  and its versions are back (`keptAsTheGame`, `Collisions.tsx`). A
  decision made without asking may keep a side, never the game's version
  (`mayKeepWithoutAsking`).
- **Keeping a passage's version** (`keptVersion`, `passage-choices.ts`):
  one function makes both the view's preview of a version and the
  decision, so deciding hides exactly what the preview left out. The kept
  side's parts are shown again; the other side's parts are hidden on their
  own where their fate (`fateOf`, the same as in Step by step) is *go*:
  not the game's own, not needed (`locked`, or not hideable in the scan
  with no tie known), not walked on (`walked`: the paths over the
  passage's parts are asked with `useWalkedOn` as soon as it is open, and
  deciding waits for them as for the ties) and not tied in (`careful`);
  every spot of the passage gets the losing plugin as its choice (rule R1);
  a part of it that stays and that such a choice would hide is marked as
  standing on purpose (R3), so no choice hides it. Before 2026-12-20 such a
  spot was left open, and a passage kept stayed "partly decided". Objects of the kept side
  that the user had hidden by hand within the passage's box plus 210 units
  (3 m) are shown again, with an offer to hide them again. What of the
  other side stays is listed with its fate and ties (`staying`), from the
  result, so the list is what the patch really leaves.
- **What stays is named** (`passageStays` in `Collisions.tsx`): while a
  passage is decided against one side (wholly, or with every spot still
  open holding a part of that side that stays), the parts of that side the
  patch does not hide are listed under its head, grouped by name and reason,
  with *Hide them anyway* for the careful and walked-on ones. Picked in
  the view, such a part says it stays with the passage (provenance
  `held`), with *Hide anyway* and *Move…* on its card. While the walks or
  the ties are not known, nothing is said to stay or to go: the head shows
  "Checking what the game relies on…" while they are asked, and the notice
  with *Try again* (and the plugins that could not be read) where they
  could not be read; a walks answer that could not be read is never
  counted as every part walked on.
- **Taking every suggestion** (`takeSuggestions` in
  `take-suggestions.ts`, the same function as Step by step's): place by
  place, as Step by step goes through them (`collisionClusters`: passages,
  then spots of the same two mods close together). A place has a
  suggestion by size (`suggest.ts`: from its sections where Step by step
  measured it in this window, `measuredPlaces`, else from the scan's
  passage), or, where every spot is the same model placed twice, the side
  whose copies the scan does not suggest hiding. Before deciding, the game
  is asked what ties in the parts of the side given up and where characters
  walk on them (`takeEverySuggestion` in `take-suggestions-run.tsx`).
  Then, per place with an open spot: no suggestion, stacked doors still
  open (they are merged in the door panel, and such a place is not counted
  on the button), a part walked on, only tied parts or nothing that could
  go leave it open; otherwise the parts
  whose fate is *go* are hidden on their own and its open spots get the
  losing plugin, except a spot that holds a part that stays. Spots already
  decided keep their decision and their parts are left alone, so are
  parts hidden or shown again by hand, and a spot pinned to solve later by
  hand stays open with its parts; decisions made while the batch runs are
  kept; the game's own objects never go;
  the kept side's parts are not shown again. The result names the places
  decided and those left open by why; one *Undo* takes the batch back
  while nothing else has changed since (`sameChoices`).
- **Provenance** (`provenance.ts`, `provenanceOf`): for any object, whether
  the patch hides, moves or keeps it, and why: `spot`, `pair`, `door`,
  `passage`, `around`, `together`, `decision`, `hand`, `own`, `orphan`,
  `moved`, `kept`, `held` (left standing by its passage's decision, as the
  game relies on it), `none`. Where the window hides objects on their own for a
  reason it keeps a note per object in the book (`PatchBook.hiddenWith`:
  `hand`, `around`, `together`, `decision`, with the spot or object it went
  with and where it stands). An object hidden on its own without a note
  and named by no collision counts as hidden around the nearest spot within
  40 m (`NEAR_SPOT`, 2,800 units) whose decision hides its mod there ("close
  to"); otherwise "no conflict left" (`orphan`).

- **Other ways a decision gets here.** *Take suggestions*, Step by step
  (guided or automatic, so *Fix my Skyrim* too), a pair's rule that is offered
  again after a scan, trimming a mod or letting it win on the Mods page, the
  place file's *Take back* and the check list for the game all write the same
  decisions through the same functions, so this page shows them like any
  other decision, each with its provenance. Nothing of them is decided by
  looking at a page.

### Moving one side apart

A third way out beside hiding and keeping, for a spot of kind *inside each
other* or *cross deeply* outside (`Collisions.tsx` with `apart-panel.tsx`,
the pure part in `apart.ts`; the engine in
`mallet-analysis/src/separation.rs`, asked through `separation_proposals`).
The middle column has a *Move one side apart* choice; its panel under the
columns shows the variants. Nothing is recorded until *Move it apart*.

- **Two groups.** Each side is grown into a group (`separation/group.rs`):
  the parts of the collision, the objects the magic wand takes with them at
  its level (the window sends them), and, link by link, the objects of the
  same mod that are held up only by what is in the group, by the support
  of passages (ADR 0117: set into it a quarter or more, resting on it
  within 16 units, hanging from it). What the land keeps (the lowest point
  within 96 units above it), a piece of landscape and another mod's objects
  never go along. A holder of another mod that only stands inside the group
  does not count as holding: where two mods build into each other, what one
  mod put on its own boat is also inside the other's hull and goes with its
  own. A group holding an object the game relies on stays; of two that may
  move, the one with fewer objects plus twice the other things it touches
  (the less tied in), then the shorter, moves; if it finds no place the
  other is tried.
- **What it stands on.** A group *floats* where the land under every part
  lies below the water's surface (the cell's water, else the worldspace's:
  the area read now carries both) and its lowest point is near it, and
  nothing of it stands on the land under the water; else it stands on
  *land*; where the land is not known it only slides. A floating group is
  set down only where the water has the same height, with the land below
  it; a group on land follows the land (below), and may not stand in water
  more than a quarter of its footprint more than before: a house stays on
  dry land, a pier on its piles at the shore.
- **Places tried.** Rings around the original place at 0.2 to 2.8 times
  the group's length (at least 96 and at most 4,000 units), 16 directions
  each, with turns about the upright axis of 0, 15, −15, 45, −45, 90, −90
  and 180 degrees (also in place), turning the group about its middle with
  every object going round it. Each place is weighed: dry or wet ground and
  the height the land asks for (the mean change of the land under the
  parts' footprints; it may not depart from it by more than 150 units, and
  from 40 the variant says "uneven"); boxes first (turned boxes tested on
  all fifteen axes, 12 units deep allowed), then, where both objects have
  a model, the surfaces of the models (the Havok collision where both have
  one, as the scan reads it; surfaces may cross over at most 12 units; a
  box only up to 40 units in is a thing standing on or against another);
  nothing may stand in the free space of a door (120 units around) or over
  or beside a pier or road (a thin flat part 200 to 1,500 units long: 40
  beside, 200 above) that the group did not already stand in. The score
  (0 to 100) takes off for distance, turn, ground that is uneven and 30 for
  a place in another cell (the game may not load it with the cell it
  belongs to), and the variant says so.
- **Variants.** The best place is *Nearest*; then the best to the left and
  to the right of the line from the other group, and the best turned by at
  least 45 degrees, each at least 192 units or 45 degrees from the others;
  at most four. The answer is one move per object (`ObjectMove`: where it
  stood, how far it goes, how far it turns), before and after as headings,
  with how many places were tried and what stopped the rest (ground,
  objects, doors and ways) for the words "no free place". With `withPaths`
  each variant also carries what the move does to the paths (ADR 0096,
  `moved_walkways`); one that cuts paths loses 15 points and says so.
- **In the window.** The chosen variant is drawn in the 3D view without
  being recorded (`previewMoves` of `MapView3D`), the moved group lit, and
  *Show where it stands now* switches back to where it stands; no copy of
  both is drawn at once. *Move it apart* records one move per object
  through `Decisions.move` like the move mode (the spots of the moved
  objects are set to keep both), which also carries their paths into the
  plugin of paths when the patch is written (ADR 0096).
- **What stands on the group goes along** (package 16; `mallet-analysis/src/carry.rs`, `separation/carried.rs`, the same rule as `carry.ts` of the window). Furniture, idle markers, X markers and spawn markers, and placed characters (`ACHR`) are no solid part of a group (`is_solid_model` leaves the markers out of the search), yet a boat's deck is full of them. A thing comes along when its foot point lies at most 32 units above a level surface of a moved model (at most 8 below it; a surface whose normal is at least half upright, whichever way its triangle winds) and no closer surface of something that stays, nor the land, lies between: the highest surface under the foot decides, the moved one on a tie. A marker to lean on beside a wall stays, a chair on the deck comes, and what stands on the other boat's deck over the group's box stays. Where nothing at all lies within reach under the foot, a link (`XLKR`) to a moved object decides. The surfaces are the collision of each model where it has one, else what it draws, as placed in the world; only feet over the group's box (16 units to the sides) are asked. What is carried gets one move per thing in every variant, by the same turn about the group's middle and the same shift and height as the parts (`ProposedMove`, after the group's own), so the preview draws it moving and accepting records it. Things that are themselves parts of the group (a chair with a model the wand took) move as parts, once.
- **Does it reach, on the new paths?** Once a move is accepted and the paths of the place are laid anew (or offered), the places that went along are asked again, now on the paths the region lays (`spots_reach_relaid` in `crates/mallet-engine/src/separation.rs`, the command `spots_reach_relaid`, `api.spotsReachRelaid`; the build is the one the window asks for, with the moves, so a place on the moved deck is asked over what the generator made there). The line over the buttons then says "All N places that went along are reached on the new paths" (the paths were taken by themselves), or "would be reached on the paths laid anew" (they are only offered), or "K of N ... out of reach" as a warning. The reach is only told: whether the paths are taken by themselves is decided as before by the rating alone (*good* with nothing lost), so places that went along and are out of reach do not stop the paths being taken, they show as the warning. If the paths could not be laid (refused, or the engine could not answer) the line over the buttons is left out: after accepting, the reach of *today's* paths is not shown, as it would describe paths that are no longer the ones that count. The engine keeps the region it laid for the last check for a minute (`path_build::last_relay`), so the reach check does not read and lay the same region a second time. The same flow serves the hand move mode (`relay-after.ts`, see [3D interaction](3d-interaction.md)).
- **Does it reach?** After the variants are shown, the places where characters do something that the chosen variant moves are asked at their new spots (`useSpotsReach`, `movedSpots`): one line over the buttons says "All N places that go along are reached there", or "K of N would be out of reach there" (a warning). The paths asked are those of today plus what the move carries; a place on the moved deck is reached where its paths go along (ADR 0096) or the paths laid anew join.
- **Laying the paths of the place anew, by itself** (`apart-panel.tsx`, `paths-relay.ts`, `path-builds.ts`). Once a move is recorded the window asks the engine for the paths of the place around it, laid anew from the world as the patch would leave it (`relayBuild`, `pathBuild`; see [Paths characters walk](paths.md)). If the result is rated *good* and loses nothing (no door, marker or way that was reached before), it is kept at once as a decision of its own (`pathbuild:` in the patch's choices, `mergedRelay`) and the line over the buttons says so. Otherwise nothing is kept and the *Lay the paths of this place anew* row (`RelayPaths`) under the buttons offers it with its quality chip, for the user to look at. The answer is dropped when the moves were put back or another collision was opened while the engine worked (a generation guard), so no kept region is left without its moves.
- **The region takes in the paths conflicts of the cell** (package 16, `conflictPoints` in `paths-relay.ts`). Besides the moved objects and the middle of the collision, the region of the paths laid anew has the places lost on the cell's broken meshes and the corners of its stacked triangles that lie within 2,048 units of the collision's middle or of a corner of the box around the moved group (where it stood and where it stands, `groupPoints`; the points are asked one by one and joined, points within 32 units of one kept count once, `distinctPoints`), so a conflict along the whole length of a pier or a ship counts (only for the same cell; the two mods' paths laid over each other beside a moved pier are the case). The generator then joins what the two mods laid there, not only what lies under the objects, and the triangles under the moved objects (at their new places, from the patch) are cut out as always. The tier rules are as before: kept by itself only where *good* with nothing lost, else offered; a region the engine finds too large (more than 12,000 triangles) is refused and offered as before.
- **What *Put it all back* takes back**: every move recorded by this panel; the *keep both* decisions the move made on the spots of the moved objects (only those that still hold what the move put there, a decision the user changed since stays); and the laid region, if it was kept by itself. A region the user laid by hand from the row is not taken back by it (its own *Undo* does that).
- **Step by step, automatic.** `listApartQuestions` (`apart.ts`) lists the
  collisions that can be moved apart with their best variant, as questions;
  nothing in it records a move, and the automatic run never applies one
  by itself.

## What the user sees

The sidebar calls the page *Map collisions* (German *Karten-Kollisionen*),
with the number of open spots. It opens at a spot, a passage or a pair from
the map, the search (Ctrl+K), a place file, the overview's *Next up*, an object
card's "Go to conflict" or Step by step's "Open in Map collisions"; each is
a place in the window's history. What is decided here is shown in the place
file of the same place, and a place that a visit in the game found fine is
marked as such here, in the place file and on the Paths page.
Games whose world is not drawn (Unreal) see a note instead.

**Top of the list.** There is no page title (the name is in the top bar). Two
small buttons stand above the progress bar: *Take suggestions* (a sparkle and
the number of open places with a clear suggestion, the same number as in
Step by step; shown only while there is one; its tooltip says what it hides
and what it leaves) and *To the patch* (the number of objects the patch hides;
the full text is the tooltip). After taking suggestions, a line says how many
places were decided and how many were left for the user and why, with *Undo*,
the places left open because characters walk on what would go, and the places
where parts tied into the game were left standing, each a button that goes
there. A mod that collides in very many places gets its advice (remove it, take
the clear suggestions, keep it) as a notice at the top, with its tooltip text.

**Left: the worklist.**

- **Progress** is a thin bar at the head of the list (only the kinds
  switched on count; its figures are its tooltip and its name for a screen
  reader). Where kinds switched off have open spots, a line under it says
  "+ K open spots of kinds switched off (touch 600), counted in the
  sidebar", so the sidebar's number is the open spots of the bar plus those.
- **One *Filter* button** (`ui/filter-menu.tsx`) opens a panel of
  checkboxes: the kinds, each with its colour and count (*duplicate* (red),
  *doors* (violet), *inside each other* (orange), *cross deeply* (yellow),
  *touch* (grey); all but *touch* are on at first, remembered), and below them
  "Hide decided spots" and "Pinned only (N)" (shown once something is
  pinned; the pins are also listed in the sidebar, the top bar and on the
  Overview, see [The app around it](app-shell.md)). A badge on the button
  counts what narrows the list: kinds switched off, decided spots hidden,
  only the pinned.
- **Group by** is a dropdown (*Region*, *Mod pair*, *Passage*) with the
  sentence of the chosen way as its tooltip; then a search over places, mods
  and objects with the sort as one button (most open spots first by default).
- **Below the list**, where the objects are: *‹ Previous*, *Next ›* and
  *Next open »*, with the keys in their tooltips.
- The current spot is the highlighted row of the list.
- **Pinned spots** ([ADR 0050](../adr/0050-a-guided-review-through-the-homes.md), `PatchBook.pins`). The pushpin in a spot's head (and a row's pushpin) keeps the spot for later; the pins belong to the patch being edited. They are one list shown in three places (`pinned-list.tsx`, `pinned.ts`): the page *Pinned* the sidebar opens, the top bar's pin button (a short list, each entry opened with one click) and a section of *Next up* on the overview. *Pinned only* in the filter narrows this page to them, and opening the collisions from one of those lists switches it on. *Take suggestions* leaves a pinned spot open. A pin is no decision and the patch reads none; a spot that is decided stops needing its pin, so when choices are saved the pins of decided spots are cleared (`withoutDecidedPins`, with a note of how many). The exception is a pin set on a spot that is *already* decided ("Pin to look at again later"): it is stored with a second marker entry (`pin:~<key>`, `lookAgainOf`) and stays until the user unpins it. The pin button of a spot is never disabled.
- **Check marks from the game** (`checked-marks.ts`, `useCheckedInGame`). Where the user stood in the game and told the patch's check list *Fine* for a place ([the patch book](patches-and-written-plugins.md)), the spots decided there carry a tick with the day in its tooltip: on the list's row, in the head of the spot and of the passage, and on the place's card on the Paths page. Nothing is written from the marks, and they exist only for a patch that has results; *Not fine* shows no tick and offers to look again.
- Groups come in this order: passages, groups with open spots, then by the
  sort, the worst kind, the spots that are not touches, all spots and the
  name. Inside a group: by kind, a passage's spots together, deepest first.
- A group's head: its name, a chip per kind with its count, decided of all.
  Clicking a passage's name frames the passage in the view and opens its
  head on the right.
- A row: the kind's sign, the first part's name of each side, the plugins,
  a pushpin when pinned, a tick when a visit in the game found the place
  fine (its tooltip says the day), and its state ("open", "both kept", "X hidden",
  for doors which one is kept).
- Grouped by passage, a passage keeps all its rows while it is worked
  through: a decided row moves below the open ones and is drawn faint, with
  its state; "Hide decided spots" does not take it away. Grouped by region
  or by mod pair, a passage's spots are rows like any other.
- Grouped by region, a place where the patch hides objects that no
  collision names carries a badge (a closed eye and the count, "Hidden
  without a conflict"); a click makes them glow in the view. A folded group
  "Hidden without a conflict" lists them, each with a locate button and
  "Show it again".
- "Also" at the bottom: collision findings that name no spot to look at.

**Right: the spot.**

- **The head**: the kind, where it is, how deep the models cross, "checked
  in the game on `<date>`" where the in-game check list holds a visit that
  found the place fine ([the patch book](patches-and-written-plugins.md):
  `checkedDecisions`, worked out only for a patch that has checks), a
  pushpin as an icon button (*Pin to solve later*, a tooltip; it and the ⋯ menu sit in the top left corner of the middle column, not in a column of their own), and a ⋯ menu
  with *Show on the map* (outside), *Show notes* (notes as text instead of
  badges, off at first) and *Fast forward* (go on to the next open spot
  after deciding, off at first). Where the spot is part of a passage, one
  slim line under it: "Part of the passage Sky Haven Forge · Decide the
  whole passage".
- **The decision bar** (`decision-bar.tsx`, the one bar of every page that
  asks a decision): *Keep A* · *Both* · the game's icon with *Original game*
  · *Keep B*. At a spot and a passage it is laid out as a duel: the two mods'
  buttons stand outside, wide and edged in the mod's colour (blue A, green B,
  the colour of the dot before the mod's name in its column), *Both* and
  *Original game* (its sign beside the word) stand between them, smaller;
  taking the decision back is a small icon in the middle column's top right
  corner. Elsewhere the bar is one segmented row (for more than two mods *Hide X* for
  each, then *Both*). *Original game* at a spot of two mods hides both
  mods' parts: B's with the spot's choice, A's that may go one by one (as a
  passage kept as the game has it does); any other choice takes the one by
  one back. It is disabled where a part may not be hidden. *Keep A* hides B's
  part, so it is the choice the digit that hides B makes: the keys are as
  they were (0 keep both, 1 hides the left mod's part, 2 the right one's),
  named in the tooltips and, over the whole bar, in the hint. The suggested
  side's segment carries *Suggested*; a segment is disabled where the part
  to hide is needed by the game ("Other things refer to it, …"). *Undecide*
  is a small link beside it where the spot has a choice of its own. Under
  it, the objects the choices touch, a card per mod: its plugin, an eye
  that leaves its part out of the view without deciding, the part's name;
  where the game needs it *Why it is needed* with what can be hidden anyway;
  notes where characters walk on it, what the hiding does to the ways
  characters walk, and the places to sit, lean or work that lose their
  footing (*Onto the ground*, *Hide too*); a repair of the paths and the
  note on moving a part aside. These notes sit at the foot of their mod's
  column; there is no row of notes under the three columns. Both columns
  read the same, from the top: the mod's dot and name top left, its ⋯ menu
  top right, the objects with the eye and the locate mark under it, the wand,
  the notes. Each mod's column also carries the ways
  around the choice: the **wand knob** (− and + beside the wand and its
  level, "Take fewer/more objects with the magic wand"); from level 1 on,
  an eye to look first and *Hide N*, which hides what the wand takes with
  the part (the long sentence, such as "Hide it with the whole building:
  14 objects", is its tooltip), with a warning where some of it is needed
  by the game. *Hide it in this passage (N spots)* is in the column's ⋯
  menu. Under the bar: a
  note where both parts are needed, and, where the pair collides at more
  than one spot, "A and B collide at N spots" with *Decide this pair as a
  whole* (a warning from 20 spots on). The pair's panel opens below: *Hide
  X everywhere*, *Keep both everywhere*, *Compare their files* where their
  files duel too.
- **One line that escalates** (`spot-up`, in the middle column under the bar), beside the
  *Move one side apart* button: this spot is part of a passage (*Decide the
  whole passage*), or its pair collides at several spots (*Decide this pair as
  a whole*), or one of the mods is a troublemaker of grade *notable* or worse
  in the trouble report (*Ways out*, which opens remove, slim down and let it
  win with their previews, see [Overview](overview-and-tasks.md)). What the
  list is grouped by says which of the three comes first. The pair's panel, the
  move panel and the ways out open as a popover over the view.
- **Doors** replace the cards of the mods with the same decision bar,
  *Keep `<mod>`* for each door of a mod, *Keep all of them* and *Original game*
  (the merge into the game's own door; disabled where the game has none
  there), and a card per door
  side by side: plugin and number, *Suggested*, a locate mark (the door
  blinks and the view turns to it), an eye (this door alone, the others as
  ghosts), where it leads and whether the door there leads back, whether
  characters walk through it. *Keep `<mod>`* merges the doors into that one
  (or keeps only that one where the doors lead apart). What keeping it means is said in sentences, starting with where
  it then leads. The panel's first line says in short how many doors stand
  there and where the kept door leads ("Door of A kept: It leads to X and
  back."); pointing at another door's segment shows that door's line
  instead. Every door's line is laid out in the same place and only one
  shows, so the line is as tall as the longest and pointing never moves the
  bar or the cards. Under the cards *Everything A and B collide at* (the pair of the spot's
  finding: the plugins that placed the doors, also where a third plugin's
  version of a door wins), and whether characters
  reach the kept door (`doorReach`, with the paths re-attached).
  - **Door pairs follow each other, as a suggestion only.** Deciding the
    doors on one side of a way never decides the other side (`mergeDoors`):
    one mod may change a house outside and another its inside, or a mod
    opens a city or makes a dungeon part of the world, and each side may
    keep another mod's door. The panel finds the other side (`acrossOf`)
    and, while it is open, quietly asks "Also keep the door of A on the
    other side, in X?" (*Keep it there too*); where only the other side is
    decided, "Keep its partner here too?" (*Keep it here too*). Where both
    keep the matching doors it says so; where the other side keeps another
    mod's door it says that this works, the two kept doors being led to
    each other. The one hard rule: no kept door leads to a hidden door;
    every plan leads the doors that led to the doors it hides to the kept
    one. A choice that hides one plugin's doors so that one door is left
    (a pair's "wins everywhere", say) counts as keeping that door, with its
    plan (`mergedBy`). Where the kept door leads to a door the user's
    decisions hide otherwise than by merging doors, the panel warns.
  - A group the user put together by hand says so, with *Take apart
    again* (forgets the pair, shows the doors again, scans again).
  - The worklist's mark of a spot (the kept door's plugin and number)
    and the patch page (under the moves, "doors merged into …") read the
    choice the same way (`mergedBy`): a plugin choice that leaves one door
    counts as keeping it there too, not as "kept X's objects".
- **Merge with another door…** On the object card of a door that leads
  somewhere (its ties name a teleport), the user picks the other door in
  the view (*Now pick the other door in the view*, *Cancel*). The card of
  the second door then shows the door panel for the two (with the doors
  already stacked with them): where each leads, what keeping each changes
  on both sides, the door triangles, whether characters reach it. Keeping
  one keeps the pair with the settings, hides the others on their own
  until the scan that starts at once groups them, and that group reads the
  hidden doors as its decision. Refused with the reason: doors of
  different places or leading apart, the two ends of one way, a door
  without a model, doors farther than 15 m apart; a plan that would hide a
  door a quest names (ADR 0046) is refused with "A quest names it".
- **A passage** replaces the spot panel with its head, laid out as a spot's
  (`PassageHead`, `passage-view.tsx`): its kind ("Built twice", "Inside each
  other", "Across each other") and place, its state, the day of a visit in
  the game that found it fine, and the one decision bar at the top of the
  middle column: *Keep A* · *Both* · *Keep B* · the game's icon with
  *Original game* (the place as the game had it), with *Undo: Keep Lux Via*
  (named after what is decided, `undoOf`) as a visible link beside it where
  something is decided. It takes back exactly what the last decision of the
  passage changed (rule R8, `undoDecision` in `undo-decision.ts`, kept per
  passage while the window is open); where none is known (decided in an
  earlier visit) it opens the passage's spots and the parts decided with it
  again, and what it brought back goes. There is no
  second place for the decision: the view's bar has no switch of versions,
  and *Decide this pair as a whole* is not offered at a passage, because
  deciding the passage is the pair's decision here. Pointing at a choice
  (or focusing it) shows the place exactly as keeping that choice would
  leave it, as the door choices do (the decision's own rule,
  `keptVersion`; *Both* shows nothing hidden): the objects of the game it
  brings back are drawn as that version has them (the game's stone bridge
  in place of the wooden one), with a line "Brings back the game's Bridge01,
  which Lux Via had changed.", and with what would stay of the other side
  named under the head ("Keeping this version leaves 6 parts of Lux Via
  standing, as the game relies on them: LuxVia_WRJorvaskr01BackPorch01 ×2 ·
  drawn from afar, …", each with a locate mark); looking decides nothing.
  **The gist first.** What a decision did is one line (how many objects of
  the game are back, how many parts of the other side are hidden, what
  stays) with *Highlight all* beside it; the entries are folded under
  *Details (N)*, which never opens by itself, each with a locate mark that
  shows that object in the view (a model's file name stands for it, not a
  record's editor ID). The line of a pointed-at choice names at most three
  of the objects it would bring back and counts the rest.
  **The side columns** are a spot's: the mod's name, one row for all its
  parts here, then its parts grouped by name (*Plank ×7*) in a list that
  scrolls inside the column. Every row has an eye and a locate mark. The eye
  leaves those parts out of the view for a look (nothing is decided; kept
  until the passage is decided or another is opened); where the patch hides
  them it is drawn shut, the name struck through, and a click shows them
  again for real (an exception to the decision, so the state reads "decided,
  with exceptions"). The sections, once measured, are in the ⋯ menu in the
  middle column's corner (*Sections (N)*, *Measuring…* while they are
  measured). After deciding, the line "Kept
  A's version here: N parts of B hidden" and, as long as the decision
  holds, the list of what stays with *Hide them anyway* (careful and
  walked-on parts only; what the game needs and its own stay). A spot that lies in a passage
  says so in its head, with *Decide the whole passage*. *Hide it in this
  passage* on a spot hides the mod's parts that no spot of the passage names
  too (`unnamedParts`), as deciding the passage does; and keeping the other
  version afterwards leaves no part of "shown again" behind, so the state
  does not read "decided, with exceptions" (`forgetShown`).
- **The 3D view** under it (map relief outside, interior inside) flies to
  the spot with its objects lit and what the patch would hide drawn red and
  see-through. *Markings* off shows the place as the game would. Its bar,
  the wand, picking and the object card are in
  [Working in the 3D views](3d-interaction.md).

**The object card** of any object starts with why it is as it is
(provenance) and a "Go to conflict" sign that picks its spot or passage
here (switching on its kind and clearing filters and a search that would
hide it) and frames it; from another page it opens Map collisions there.
Below, one action undoes the hiding: *Show it again*, or *Show only this
one* where a pair's or a passage's decision hid it (that decision is taken
back for this object alone, the others stay hidden with `decision` notes).

**Keys** (bound in the settings, group "Map collisions"; an action has up to
three): ← ↑ or K previous spot, → ↓ or J next, N next open, 0 keep both, 1 and 2 hide the left or the
right mod's part, V markings, F fast forward. They do nothing in a field,
while a passage is open or while a move mode is open. Previous and next
follow the filters; next open ignores the search and the pinned filter.

**Move one side apart.** For a spot inside each other or crossing deeply outside, the middle column has a third choice beside keeping both and hiding. It opens a panel with the variants (*Nearest*, *To the left*, *To the right*, *Turned*) with how far each goes, how it turns and how well it fits, slim notes where there is something to mind (a border of a cell crossed, uneven ground, ground not known, near a door or a way, paths cut), the view showing the chosen one lit in its new place, *Show where it stands now*, and *Move it apart* (then *Put it all back*). Where no place is free, it says how many of the places tried were stopped by the ground, other objects or a way. Details in "Moving one side apart".

**On the maps** duplicates are red, overlaps orange, deep crossings yellow,
touches grey and smaller, doors violet, pinned spots carry a pushpin; a
collision on the map opens here.

## Rules a passage and a spot keep

These hold whichever way a part is hidden and whichever list, head or view
asks; tests carry the number (`test/map-collision-rules.test.ts`; R7 and R8 also in `test/passage-whole.test.ts`).

- **R1. Keeping a side of a passage decides every spot of it.** The spots
  of the passage all get the other side as their choice, also a spot that
  holds a part which stays (R3). The list, the passage's head and the 3D view
  then agree: no spot of a decided passage reads "open".
- **R2. An object hidden by any means counts for the spots it is in, at
  once.** A keep, the wand, *Hide anyway*, a passage or a hand-made choice
  all end in the same state of the objects; a spot reads as decided for a
  mod when every part of that mod there that the patch may hide is hidden
  (`decisionAt`, the one reading the list, the health count, the passage's
  head, the decisions snapshot, the patch book and the suggestions all use;
  plugin names compared without regard to case, parts standing on purpose
  not counting against it). Reading is never later than the hiding and
  needs no click on *Keep*. *Take every suggestion* follows R1 and R3 too.
- **R3. What the game relies on stays, and is listed.** A part of the side
  given up that the game ties in, or characters walk on, is marked as
  standing on purpose (shown again, `standingKeysOf`): no spot's or pair's
  choice hides it (`hiddenAt` takes the set), it is no exception to the
  passage's decision, and the head lists it with *Hide them anyway*. *Hide
  anyway*, *Hide it here* (`chooseSpotHiding`) and keeping the other side
  take the mark off again. What the scan says may not go, and the game's own
  objects, are never hidden by a side's choice.
- **R4. Pointing never changes the layout.** What a pointed-at choice would
  do (the game's objects it brings back, what would stay) is drawn in an
  overlay over the view (`.passage-preview`), not in the flow under the bar;
  the notes that stay (what stays now, the outcome) are not hidden while
  pointing. The same holds for the door panel's lines (history 2026-11-28).
- **R5. Looking and deciding follow one rule.** The preview of a version
  and the decision are the same function (`keptVersion`), so what the view
  leaves out is what the patch hides.

- **R6. The reading follows what is hidden, at every single change.** A spot
  reads as decided for a plugin when every part of that plugin there that
  the patch may hide is hidden or stands on purpose, and as both kept when
  none is hidden (`decisionAt` in `patch.ts`; what the patch does is
  `choiceAt`, hiding never follows the reading). An explicit *Both*
  followed by hiding a side's parts by hand reads as that side going when
  all of them are hidden, else as *custom*: neither open nor decided (the
  passage's head says "decided, with exceptions", the spot counts as open
  in the lists). A spot decided against one plugin with the other side hidden
  in part reads as custom too; both sides hidden entirely stays the
  decision (the game's version is made so). A passage reads as the game's
  version only when every part that may go and nothing keeps standing is
  hidden (`keptAsTheGame` in `passage-choices.ts`), not when half of
  each side is.
- **R7. A passage is decided as a whole.** *Keep A*: everything of B in the
  passage goes and what B took from or changed in the game comes back (A
  plus the original game: `passageRestores`, every game object B changed
  in it, A's own version where A changed it too). *Keep B* the same
  mirrored. *Original game*: both mods' parts go and every game object
  either changed comes back. *Both*: nothing is hidden and nothing is taken
  back. What the game relies on stays and is named (R3). A game object whose
  base a mod swapped counts for collisions as that mod's part, so the
  passage names it and *Keep B* brings its stone back.
- **R8. Every decision can be undone, exactly.** The head of a decided
  passage carries a visible *Undo: …* named after the decision, and the
  outcome note one too. It puts back every choice the decision changed
  (hidden parts shown again, versions taken back) and nothing else that
  changed since (`undoDecision`, `canUndoDecision`). A game object brought
  back one by one is taken back to the mod's version by
  `useModVersionAgain` (the card's *Use Lux Via's version again*, package
  E2 draws the button).
  Where the exact undo is not available (the decision was made in an
  earlier visit, or a choice it changed was changed since), the button
  says *Reopen this passage* and does what it says: every spot is open
  again and the choices of its parts are forgotten.
  A spot that reads *custom* (decided, then hand-hidden: `decisionAt`
  undefined) is still decided: Take every suggestion, the pairs' rules and
  the count of open spots read `choiceAt` and leave it alone.
- **R9. A column's wand takes and lights only that mod's objects.** What a
  mod's wand takes is filtered by the column's plugin (`objectsWithWand`:
  "a mod's wand takes only that mod's objects, matching the plugin without
  case"), and the outline and the pulse of the objects it took are drawn for
  the column whose knob was turned last only (`glowGroups`: "only the column
  whose knob was turned glows, never the other mod's"). Where no knob was
  turned yet (a level left over from another spot) the first column that takes
  something glows (`glowSide`: "a level left over from elsewhere glows the
  first column that takes something"), so a count never stands without an
  outline; the count of the column that does not glow is shown faint. The level
  is one for both columns, so before this both columns lit up at once and a
  person taking one mod's objects saw the other mod's objects light as well.
  Not covered: the place where a mod's changed copy of a game object (the
  game's id, a swapped model) stands is neither counted nor outlined for that
  mod; it is not told apart in the view yet (see open points).

## Rules and limits

- A box is not a model. Where a model cannot be read (missing, over 200,000
  triangles, over 60,000 in the shared space), an overlap is decided by the
  boxes and touches are not reported.
- The depth is the length of the crossing, not how far one object sinks
  into the other: a rug lying a little into a floor crosses it along its
  whole edge.
- Objects smaller than 100 units on their longest side never overlap or
  touch; they can still be built twice.
- Within one mod, contacts are taken as intended and never reported; so are
  pairs whose authors knew of each other.
- The game's objects as shipped are not compared with mods' objects; only
  what a mod moved or swapped counts (a swapped one for all its clashes, a
  moved one only where the move causes it).
- A symmetric model turned by half a turn is not called built twice.
- Door thresholds are a heuristic: a door moved more than 70 cm or turned
  across is not found unless both lead to the same place; then it is
  found within 1.4 m, or within the narrower door's half width for wide
  gates. Two doors farther apart can be merged by hand.
- Merging by hand is offered only on the object card, not in the ring of
  tools; it needs a scan made by this version (its doors in the cache).
- A pair's choice that hides one plugin everywhere leads the ways of door
  spots on only where one door is left there.
- The passage thresholds are a first guess. The scan measures with the base
  objects' bounds, the 3D views with the models' boxes; the two can differ
  a little.
- Take-along by support sees only placed objects of mods (and the game's
  objects a mod moved or swapped) and the land at 512 units: a part that rests on an
  object of the game as shipped, or on land between two samples that rises
  more than about 1.4 m, may be taken as floating. It sees no models, only
  boxes: a thin part lying flat against another counts as set into it.
- Objects the game relies on: locked ones are never offered; careful ones
  are offered with their reasons; objects of the game itself are offered
  one by one with the warning "Part of the game itself". Keeping a
  passage's version, or a side in Step by step, never hides an object of
  the game, whether or not a mod moved it (`isTheGamesOwn`). Keeping a
  passage's version leaves careful and walked-on parts standing and names
  them, with *Hide them anyway*; hiding with the wand lets careful parts go
  (counted "with care"). A spot holding such a part is decided with the
  passage all the same: the part is marked as standing (R3).
- **Objects of the game brought back** (ADR 0117): a passage names only the
  objects of the game that one of its two sides, or a plugin naming it as
  master, changed; one a third mod changed is left as it is. Keeping a side
  brings back what its parts are held up by and what was the other side's
  own part there, not an object the other side switched off nearby that
  nothing of the kept side needs: that comes back only with the game's
  version. Paths are not repaired around what comes back. The distant view
  keeps what generated level of detail drew. A version is written as it was
  when the patch was written; another load order needs it written anew.
- Hiding never removes an object: Base Object Swapper swaps its look for an
  invisible marker while the game runs; its links, quest roles and scripts
  stay. What goes is its look, its collision and what its base does.
- Not read for ties: scripts of base objects, dialogue, scenes, condition
  functions, and after Skyrim quest fragments and alias scripts. Persistence
  covers them by keeping the object careful.
- Not a plugin editor: Mod Mallet never changes another mod's plugin; it
  hides through Base Object Swapper and writes only its own plugins of moves
  and paths (vision, non-goals).

## Not tried yet, and open

Nothing in this book has been tried in the game: every number comes from
read-only runs on the user's setup and from the app with sample data. What is
not known to be right, or not built yet:

- **Regressions seen in screenshots, not reproduced** (2026-12-20): at Honningbrew "buildings not recognised" and bridge parts not taken away properly (the passage left 7 parts standing, drawn from afar or part of the game; they are marked and listed now, tested with that shape, but whether buildings are recognised was not examined), and at Markarth Stables a cart hidden by hand reading open (cart parts in several spots each read decided once that spot's parts of the mod are hidden; the one part of a cart in a spot with another part of the same mod still shown reads open; only a plugin spelt in another case and parts left standing were found to read wrong, and are fixed). To be checked with the user's setup.
- **Bringing back the game's object** is said in the hover text of *Keep A/B*; the wish is that it belongs with *Original game*. Not done yet; needs a decision.
- **The hover preview** is `pointer-events: none` (so it cannot move the pointer off the bar): its locate marks cannot be clicked; the same list is under the head once decided. Layout stability is checked in source and by hand in the browser preview, not measured by a test.

- **Moving one side apart** was probed read-only on the user's setup, never in the game: 20 collisions of kind *inside each other* outside, taken from the last scan (Markarth, Whiterun, Windhelm, Sky Haven, Solitude, the Bards College), gave variants for 13, no free place for 5 (an arch or a bridge in Markarth, a wall of Markarth's, a scaffold in Whiterun: the places around are steep, or full of other objects, or doors and roads) and nothing to move for 2 (an object whose model or place is not read); none was moved in the game. A search takes 7 to 12 seconds, most of it reading the plugins the first time. Nothing of what it moves is tilted, only lifted; ground checks use the land every 128 units. The search stops at what is read around the collision (3,072 units), and a place is tried against the models of the objects there, not against the navigation meshes. The Solitude harbour of the plan has no two boats inside each other in the setup it was probed on (the mods' longboat and rowboat stand apart), so its reference case is a dock of Midwood Isle against one of JK's Solitude Outskirts (it proposes setting the Midwood dock 1.8 m aside, turned 45 degrees, the paths of 3 pieces going along and one edge opening) and the scene tests (two boats in each other on water, a house on a slope, a door and a pier kept free).
- **The Solitude harbour** (package 16): read-only on the user's setup, `cargo xtask reference-places` has the place (Tamriel -16,22) and says what the rule carries: of 36 things that can go along there (10 places for characters, 4 placed characters, 22 markers), the longboat of Midwood Isle (`meshes/ships/animated/mishiplongboat01.nif`) carries 4 places, 3 characters and 1 marker, all 19 ship parts together 5, 3 and 1; the rowboat, the stairs, anchor chains and doors of the JK ships nothing. The rule counts what lies on collision or drawn surfaces; a deck that has neither under the foot (a mesh the library cannot read) carries nothing but what is linked to it. A placed character is moved by a move of its reference like an object; the plugin of moves copies an `ACHR` with the fields it knows from placed objects (`XHRS` added) and refuses one with a field it does not know, listed as refused. That has been tested on made-up plugins only: not read back from a real plugin, not tried in the game, and the characters of interior cells are not read at all. The characters' names come from the base character's own `FULL` where the plugin spells it out, else its internal name; what it does is the internal name of its first package (`PKID`).
- **Objects of the game brought back** (ADR 0117) were checked read-only on
  the user's setup and in the dev preview with sample data, never in the
  game: the plugin of moves taking back a version, an object a save already
  holds switched off, and a deleted object coming back switched on are
  untried. The provenance line of a card does not name a version taken
  back yet ("Not changed by the patch"); the card's button reads *Use X's
  version again* instead. The card's way takes back the game's own plugins'
  version, a passage's *Original game* the version without both mods,
  which keeps a third plugin's fix. The finding "a mod relies on an
  object of the game another mod removed" outside passages is not built.
- Take-along by support and naming what stays (2026-11-28) were measured
  read-only on the user's setup, not tried in the game. At Honningbrew
  Meadery (JK's Whiterun's Outskirts ⟷ Lux Via, `cow Tamriel 8 -4`) Lux
  Via's side went from 99 to 95 parts (four rail end posts on the land
  stay); keeping JK's version leaves its two porch roofs (a large
  reference the scan marks not hideable) and four `WRWallCap01` (drawn from
  afar) standing, now named. Lux Via's gate frames at both ends of the
  bridge (lantern posts on the land, a cross beam and a shield on them) are
  no parts of the passage and stay. At the Whiterun stables gate
  (`cow Tamriel 4 -4`) the sides stay 10 and 31. Elsewhere the rule takes
  less than the old majority rule: at `cow Tamriel 2 -4` JK's side went
  from 81 to 49 parts, at `cow Tamriel -41 0` from 34 to 20, as floors,
  barrels and columns stand on the land.
- The merged doors' teleports in `Mod Mallet - Moves.esp` and their door
  triangles in the plugin of paths have not been tried in the game.
- Quests, packages and scripts that name a hidden door are not changed;
  the card only tells them.
- The merged gates of Mistveil Keep (below) and the suggestion of the
  other side have not been tried in the game; doors merged by hand have
  not been tried with the real app.
- Objects hidden on their own before notes existed (ADR 0102), far from a
  decided spot of their mod and outside the open view, have no place the
  window knows; the list cannot group them until a view holds them.
- Collision findings without named objects (older readings) cannot be
  looked at; they only show under "Also".
- Which models are snow covers is read from folder and file names; a mod's
  snow cover named otherwise counts as built and may be reported as
  touching what it lies on.
- An object of the game that a mod moved stays where the mod put it when
  the other mod is kept; putting it back where the game had it would be a
  move, which no decision offers yet.
- Keeping a side at a **spot** (not a whole passage) hides the other side's
  parts and brings no game object back; that is done for a whole passage,
  or on the object's card (ADR 0117, rule R7). Objects of the game a mod switched off are known to
  the scan but not shown.
- Decisions made before 2026-11-29 that hid an object of the game under
  its mover's name (`object:lux via.esp|…`) name no part any more and hide
  nothing; they show among the objects hidden without a conflict.
- The two bugs seen on 2026-11-28 (*Hide it in this passage* leaving parts no spot names; a switched passage staying "decided, with exceptions") were fixed with the passage rework (see the history of 2026-12-16).

## How it came to be

- 2026-11-15: Placed objects compared by their bounds; duplicates of the
  same base within 32 units, overlaps by share of the boxes, one finding
  per pair of plugins, known pairs left out ([0023](../adr/0023-placed-objects-by-their-bounds.md)).
- 2026-11-16: Objects of the game that a mod moves count as that mod's,
  reported only where the move causes the clash ([0032](../adr/0032-objects-of-the-game-that-mods-move.md)).
- 2026-11-17: Boxes find candidates and models decide; touches of at least
  16 units counted; spots carry a kind and a depth ([0039](../adr/0039-collisions-checked-with-the-models.md)).
- 2026-11-17: Collisions became a worklist decided spot by spot, with two
  tabs *Spots* and *Mod against mod*, spot choices, objects hidden on their
  own, and the corrected order of turning ([0040](../adr/0040-collisions-as-a-worklist.md)).
  Its "passage" of spots within 14 m lives on only as the window's grouping
  of spots in no scanned passage, at 600 units (about 8.6 m); 14 m was
  checked on a real setup and kept groups apart less well.
- 2026-11-18: The game's ties of each object read once per setup, with a
  verdict locked, careful or free ([0046](../adr/0046-why-the-game-relies-on-an-object.md));
  amended 2026-11-25 so that large objects of the worldspace are careful,
  not locked.
- 2026-11-21: Stacked doors found, the game's included, and merged into
  one ([0067](../adr/0067-stacked-doors-are-merged-into-one.md)). Its
  door triangles "waiting for the writer" were overtaken on 2026-11-25:
  they go into the plugin of paths ([0088](../adr/0088-door-paths-re-attached-to-the-kept-door.md));
  the window no longer says "later".
- 2026-11-22: Passages where two mods build the same thing, decided as one
  ([0072](../adr/0072-passages-where-two-mods-build-the-same.md)); amended
  the same day so that Map collisions groups by passage in its one view
  instead of listing passages above the spots with three views.
- 2026-11-25: The *Mod against mod* tab was removed; a pair is decided below
  the spot's panel ([0077](../adr/0077-one-ui-kit-for-every-page.md),
  amendment). ADR 0040's two tabs no longer hold.
- 2026-11-28: Built twice found by the family of models, and Mod Mallet's
  own plugins no longer make a pair known ([0100](../adr/0100-duplicates-by-model-and-own-plugins-are-no-patch.md)).
- 2026-11-28: Every object says why it is hidden, moved or kept, with notes
  beside the decisions and "Go to conflict" ([0102](../adr/0102-every-object-says-why.md)).
- 2026-11-28: The "Around" radius went; each column hides its part with
  what the magic wand takes ([0103](../adr/0103-the-wand-decides-what-goes-with-a-part.md)).
  The objects hidden without a conflict glow on a click ([0105](../adr/0105-a-small-object-card.md)).
  The window's kinds now include doors and deep crossings, four of five on
  at first, where ADR 0040 named three.
- 2026-11-28: Fixes after this book was written: only landscape and snow
  covers are natural, no longer every model with `snow` in its path, so
  Dawnguard's Snow Elf ruins and snowy houses touch again; spots in walled
  cities get their nearest place's name; a door spot's pair opens the pair
  that placed the doors; the grouping distance stays 600 units and its
  comment says so; an object of the game is never hidden by keeping a
  side, the same rule as for passages.
- 2026-11-28: A passage's group in the worklist is a checklist: decided
  spots move below the open ones instead of dropping out under "Hide
  decided spots", so the rows the user picks from stay put.
- 2026-11-28: A door spot's first line is shorter, and pointing at a card no
  longer makes it wrap and the panel jump up and down in a loop: every
  door's line takes the same place, only the one pointed at shows.
- 2026-11-28: A passage's preview and its decision follow one function
  (`keptVersion`), so deciding hides exactly what the preview left out;
  what stays of the side given up is named with *Hide them anyway* and on
  the card (`held`); take-along by support replaces "more than half of
  what holds it goes": a part goes only when all that holds it goes, and
  hanging parts and the land count.
- 2026-11-28: Two mods' doors to the same place stack within the narrower
  door's half width, however each is turned, and a door's width is the
  longer side of its box. Measured read-only on the user's setup: at
  Mistveil Keep (Riften, Tamriel 42,-25) Cutting Room Floor's gate
  `RTMainGate01` (01F65C) and JK's Skyrim's (000DC5, turned 14°, 1.3 m
  further out) stood 96.2 units apart, past the 96 of the rule, so they were
  a collision both sides of which the game needs; their other sides in
  RiftenWorld (31 units apart) were already a door group. Now both are
  groups (6 → 7 door spots, one touch fewer), each suggesting Cutting Room
  Floor's gate and naming the other side; no other door pair of that setup
  is newly grouped. The other side is suggested, never decided by itself
  (the leaves of a cabinet, two cabinet doors side by side, a gate of two
  wings and a door behind a door stay no group, with tests); a plugin
  choice that leaves one door merges, and doors can be merged by hand from
  the object card.
- 2026-11-29: *Take every suggestion* decided whole collision findings by
  the scan's suggested parts, without asking the game's ties or the paths,
  and dropped every spot decision made by hand of the pairs it touched.
  It is now *Take suggestions (N)*, the same function as Step by step's,
  place by place (see *Taking every suggestion*), with one undo. Deciding a
  passage now asks where characters walk on its parts and leaves those
  standing, as the book already said; a spot whose choice would hide a
  part that stays is left open.
- 2026-11-29: The head names the open spots of the kinds switched off,
  which the sidebar's number counts and the head's did not.
- 2026-11-29: An object of the game that a mod moved keeps its record in
  spots and passages (`Skyrim.esm:03AC46`, no longer `Lux Via.esp:3AC46`),
  with the side it counts as beside it; no side's choice hides it. A mod
  that swaps an object's base counts as changing it, so Lux Via's wooden
  bridge at Honningbrew joins its passage; the card says "The game's own
  object, changed by …". Large references come from the game's worldspaces
  whether or not its land is cached.
- 2026-11-29: A pair of doors merged by hand that a later scan refuses is
  no longer left out silently: a new finding `doors.merge-refused` names
  it, with *Take the merge apart* on its task. The worklist's mark and the
  patch page read a plugin choice that leaves one door as a merge, as the
  panel and the patch's plugins already did.
- 2026-11-29: Objects of the game brought back (ADR 0117). A passage names
  the objects of the game in or under it that either side changed, with the
  version each choice takes back; keeping one side brings back what its
  parts stand on (a tick turns it off), and a small *Original game* button
  keeps the place as the game had it. The view's switch has *The game's*.
  The views draw a version taken back, the patch writes it.
- 2026-12-16: Where both models of a pair have a Havok collision, the overlap and the touch are measured on it instead of on what is drawn ([0119](../adr/0119-the-navmesh-non-goal-opened-further.md)).
- 2026-12-16: bug round: the note for an exterior spot whose land could not be read says so, instead of "inside a building or cave".
- 2026-12-16: not examined in the bug round, and not known to be wrong: ADR 0046's ties not being checked for objects brought back, and a city cell's console command naming the host world.
- 2026-12-16: The one bar has its fourth segment *Original game* on a spot, on stacked doors and in Step by step (it was only on a passage); with the game's icon.
- 2026-12-16: Page redesign (plan 7.3 and 7.4). The passage banner is one slim line in the spot's head; "N of M spots decided" and "Spot i of n" are gone, progress is a thin bar in the list head and the current spot is highlighted; *Previous*, *Next*, *Next open* sit below the list (J, K, N); the pin is an icon button and *Show on the map*, *Show notes* and *Fast forward* are in a ⋯ menu; the six chips are one *Filter* button with a badge; *Group by* is a dropdown with a sentence; one decision bar (`decision-bar.tsx`) is used for spots, passages, stacked doors and Step by step; "checked in the game on `<date>`" shows on spots, rows and passages. Bugs: *Hide it in this passage* leaves no part that no spot names; switching a passage's version no longer ends in "decided, with exceptions"; the card of an object whose version is taken back names the version drawn. (The note for an exterior without land had been fixed before.)
- 2026-12-16: Trimming a mod or letting it win (Mods page, see [Overview and next up](overview-and-tasks.md)) write the same spot and object decisions as *Take suggestions*, through the same function with the side to keep given; the collisions list shows them like any other decision.
- 2026-12-16: *Move one side apart*, a third way beside hiding and keeping for collisions inside each other or crossing deeply: the engine groups what belongs together (support, ADR 0117), searches free places in rings with turns, weighs them on boxes, models, ground (water or land, following the slope), doors and ways, and gives up to four variants as ordinary moves, shown in the view before they are recorded; the automatic mode only lists them as questions. Moves follow the ground now ([3D views](3d-interaction.md)).
- 2026-12-16: The decision area of a spot is one compact container, about half as high: a left strip (the kind's colour mark, the pin, the ⋯ menu), mod A with its objects, the eye and the wand's level knob (− / +, `useWandLevel`) with *Hide N*, the spot's title in the middle (tinted by the kind, shown once there) with the decision bar and one escalation line under the columns by *Group by* (passage, pair, or a troublemaker's *Ways out* from the trouble report), and mod B mirrored. *Move one side apart* is a small button in that line and its panel, the pair panel and the ways out open as a popover over the view. The page title is gone, *Take suggestions* and *To the patch* sit at the top of the list column, the *Group by* sentence and the unmoved-part hint are tooltips or gone; the page never scrolls and the 3D view takes the freed space.
- 2026-12-16: A passage open and a spot with stacked doors use the same one compact container: the passage gets the strip (kind mark, ⋯ with its sections), the two mods with their part counts, its title with the decision bar and the escalation line (pair or troublemaker), and its notes (stays, outcome) in one capped row; the stacked doors sit inside the container under the columns with an inner scroll. The old tall panel with its `max-height: 40vh` scroll box is gone.
- 2026-12-17: The decision container holds at 1280 px: the three columns share the width (`minmax(0, …)`, the mod columns have a floor of 7.5 rem), names and objects ellipsise, the segmented decision stays in one row (the suggestion mark is a dot with a tooltip), the locate button sits with the object row, and the list column is 230 to 270 px below 1500 px. *Take suggestions* and *To the patch* are an icon or short word with a count and the full text in the tooltip. The 3D view toolbar uses tighter gaps and stays one row at 1280 px.
- 2026-12-17: final audit: *Put it all back* also takes back the "keep both" decisions the move made on the spots of the moved objects; after a move the region's paths are laid anew by themselves where rated good, else offered; a file without a mod found in the search copies its path and says so in the palette; *Take suggestions* of the page keeps decisions made while it ran.
- 2026-12-17: final audit: laying the paths anew after an accepted move is dropped when the moves were put back or another collision was opened meanwhile (a generation guard), so no kept region without moves remains.
- 2026-12-17: audit fixes: the wand row wraps inside its own column, so *Hide N* never covers the decision bar; decision labels and a passage's title wrap instead of being cut; with *Names* off only the object under the pointer is named, also in a passage; the pair panel says "N of M spots decided"; the pin's tooltip names the filter *Pinned only* as appearing once a spot is pinned; a spot's list row names a mod's object once where both sides share the name; *Also here* and the objects hidden without a conflict are `Disclosure`s, as is the pair report; *Bring back what it stands on* is a `ToggleChip`.
- 2026-12-17: "Go to conflict" stopped switching off *Hide decided spots* for a spot whose passage lists it anyway (earlier text of the worklist said so in its rules).
- 2026-12-17: brought up to date with 0.7.x: the top of the list, the filter and the escalation line are described as built (the head and the filter text had been left twice); *Take suggestions* leaves pinned spots open and keeps decisions made while it runs; the other ways a decision gets here and the pages that open this one (search, place file, *Next up*) are named; the Tasks page is no longer mentioned as a way in.
- 2026-12-17: books checked against the code after 0.7.1: the wand knob, eye and *Hide N* in each mod's column, and the passage's ⋯ menu, as built.
- 2026-12-17: the harbour package (P10): moving one side apart carries what stands on the group (furniture, idle markers, X markers and placed characters, by the rule "within 32 units above a level surface of a moved model, no closer surface that stays between"), checks that characters reach the carried places at their new spots, and lays the paths of the region anew with the cell's paths conflicts. On the reference setup the Midwood Isle longboat carries 4 places, 3 characters and 1 marker. Not tried in the game.
- 2026-12-17: the rule that takes the paths conflicts of the cell near a move into the region laid anew is now owned by the engine (`conflict_points`, `relay_build_around`, `CONFLICT_REACH` 2,048 units in `relay_proposal.rs`); the window asks the engine for the points through the command `relay_conflict_points` and keeps no copy (the sample-data server has a stand-in in `dev/conflict-points.ts`, tested against the same file of cases as the engine). Details in [Paths](paths.md).
- 2026-12-17: Map collisions polish (package 12). The decision container is no upside-down T: the line that escalates ("Part of the passage X" / the pair / the troublemaker, with *Move one side apart*) sits in the middle column right under the decision, the coloured bar and the row under the three columns are gone, the side columns are a little wider and taller. The middle column shows the kind as small text above the centred title (no pill); the kind's tint is only in the middle column and as dots in the list, never on a button. The decision is one segmented control across the middle, 44 px high, equal fields *Keep A*, *Both*, *Keep B* and the game's version with icon and word; *Undecide* is a small icon inside the control (`DecisionBar` `undecide.inside`; the passage head uses the same). The pin works on decided spots too (see *Pinned spots*). *Fast forward* moved from the ⋯ menu to the list footer next to previous, next and next open. A mod column's magic wand takes only that mod's objects (filtered by the column's plugin in `objectsWithWand`), shows the count at its knob in the mod's colour and makes what it takes glow for a moment when the knob is turned. What it took also stays outlined in the 3D view in that mod's colour (blue for the first mod, green for the second) while the knob is above 0: the page draws the objects' boxes through the view's `paint` hook (`wand-glow.ts`; the interior view got the same hook), so the shared layer needed no change. The outline is a wire box, not a tint of the object itself. The *From above* camera button has the eye-in-a-frame icon (`ScanEye`) instead of the download arrow. At the top of the list the suggestions star and *To the patch* share a row with the progress bar; the open spots of kinds switched off are a small `+N` with an ⓘ.
- 2026-12-17: the spot container is three columns and nothing else: the notes of a side (characters walk here, ways change, repair the paths, moved parts) moved from a row under the columns to the foot of that side's column, and the pin and ⋯ menu from a strip column of their own into the middle column's top left corner (every column has a fixed grid cell). The user found the extra row and strip made the container look pieced together.
- 2026-12-17: the decision as a duel: the mods' buttons outside and wide with their colour edge, *Both* and *Original game* (sign beside the word, no longer above it) between them, undo in the corner; both side columns have fixed places from the top (name top left, menu top right, locate under it) instead of a group centred in the column, and the mod's colour is a dot before its name instead of an underline. The user found equal fields and centred columns looked empty and out of place.
- 2026-12-17: leftovers of the collisions (package 24): what a mod's wand takes lives in `wand-objects.ts` (`objectsWithWand`) and is tested, including the case-insensitive plugin match; the *Pinned spots* paragraph names ADR 0050.
- 2026-12-18: the relay behind the spot's path repair gives back the cut paths that nothing new is laid over (a tower's foot level, a swimming stretch), so a region laid anew leaves no hole where the generator made nothing; see the paths book.
- 2026-12-18 (P10): a move that carries a swimming deck gives water to the paths laid where the deck stood; end-to-end tests of the carry and of the repair over a hidden object with water (see the book of paths).
- 2026-12-18: a spot in the list shows its not-fine sign also where the whole collision was decided under another key (the sign was only drawn for a decision under the spot's own key); checked live with the sample.
- 2026-12-18: a spot in the list, the spot's card and a passage show the green *checked in the game* tick also where the whole collision was checked fine as a place (the tick looked a decision up by the spots' keys only): `useCheckedPlaces`, `checkedPlaces` and `reportChecked` in `review-report-marks.ts` (pure, tested) work as the not-fine sign does, with the same rule that a place the patch leaves alone shows none. The Paths cards use the same lookup by the mesh's place. The map's collision view and the place file show no such tick of their own (the place file reads its own check by place). The pure lookup is unit-tested; the sample setup got a game check later (see below), so the tick was seen live. The list computes the tick and the sign once per row; `laterMark` picks the newer mark of key and place.
- 2026-12-18: the sample setup has a game check list now (`dev/sample-book.ts`, synthetic places), so the tick and the not-fine sign were seen live: in the Collisions list rows (beside the status; a long status gives way, so the name keeps at least 84 px at 1280x720, where it kept about 46 before), in the spot card's title and in the whole-passage card's title (16 px, beside the status, nothing overlapping), in the Paths cards and in the place file's results (*Nicht in Ordnung* badge with the day and note); none of them makes the page scroll at 1280x720 or 1920x1080.
- 2026-12-18 (harbour, reach on the new paths): after accepting *Move apart* the places that went along are asked over the paths the region lays anew, not over today's (`spots_reach_relaid`), with their own line (reached on the new paths, would be reached on the paths laid anew, out of reach); the region takes in the conflicts along the whole moved group (the corners of its box, before and after), not only within 2,048 units of the collision's middle; test of the reach over a region laid anew in `tests/path_build.rs`, a probe of the harbour in `tests/relay_probe.rs`. Also: the reach line after accepting shows only the reach on the paths laid anew (never today's), the region of the reach check is not laid twice (`last_relay`), near-equal conflict points count once, and the flow is shared with the hand move mode (`relay-after.ts`). Not tried in the window or the game.
- 2026-12-19: places, markers and characters that an earlier move left where a boat had stood are drawn where the boat now is, and the ways lead there (see [3D interaction](3d-interaction.md) and [Paths](paths.md)); the sign of a place can be dragged in the move mode.
- 2026-12-19 (doors in the one bar): a spot of doors decides in the spot's own bar, as every other spot does (*Keep* one door per mod, *Keep all of them*, *Original game*); the panel of doors below lost its second bar and its link to all of the pair's collisions (the bar offers *Decide this pair as a whole*), and with one mod its door cards no longer repeat the notes of the mod's column. Pointing at a choice still shows that door's outcome. Where the middle column is narrow the door choices take a second row.
- 2026-12-19 (passage in the one bar): a passage decides the way a spot does, in the bar at the top of its middle column; the view's switch *Now / A's version / B's version / The game's* is gone, pointing at a choice previews it instead (also *Both*). The side columns list the passage's parts by name with an eye and a locate mark each (look without them, or show a part the patch hides again), the second strip of *Decide this pair as a whole* is no longer offered at a passage, and the tick *Bring back what it stands on* is *Restore the game's objects too*, directly under the bar, with its meaning in the tooltip. Seen in the browser preview at 1280x720 (sample passage Old Town Mill); not tried in the game or on a real passage such as the Whiterun bridge.
- 2026-12-20 (D3): nothing is too large to be found. A surface of more than 64 squares of 128 units either way (a long deck or quay modelled as a few large triangles) carries what stands on it, in the engine and in the window alike (`carry.rs`, `carry.ts`: it used to be left out of the search, so its chairs and markers stayed behind); a body larger than 64 squares of 512 units is compared with every other when what belongs to a group is looked for (`separation/group.rs`: it used to be found from its low corner only). The rings of places tried for a group to be set apart are tried once each: a small or a very large group has several rings held to the same least or greatest distance, which used to be counted and checked again (`separation::candidates`), so the count of places tried is smaller for such groups and the 600 checks against the models go further.
- 2026-12-20 (P1): a failed pick of a duel side, a failed ranking, *Take suggestions* (Collisions, Review, the pairs' questions and rules, the trouble panel's ways), keeping one door of a merge and taking a by-hand merge apart now end with their busy state cleared and the reason shown; nothing is hidden or decided for the step that failed, and a half-removed merge is not reported as undone (the scan is read again). The ranking keeps what was decided before the failure. Level of detail that cannot be read falls back to the land.
- 2026-12-20 (P2, review): while where characters walk at a spot is asked or could not be read, the choices that take parts away (keep one side, the original game, hide here, hide near) are held back, with the reason in their tip and a notice with a retry.
- 2026-12-20 (P2): what the game ties in and where characters walk are never read as "nothing" where they could not be read. For a whole passage, the one bar's *Keep* hides nothing then and a line under the head says so with *Try again* (the failed asking is not remembered for the passage); the same line shows at a spot where the walks could not be read, in the guided review where the keep buttons stay off until both are known, and where the wand's tied objects could not be asked. *Take every suggestion* leaves a place open as *the game's ties could not be read* where the ties or walks failed or the place has no spot to ask about, and the room rule no longer suggests a side when no room was measured on either side (0 against 0), or when only one side has any. Walks that failed are not cached and not shown as zero. Moving apart and the hand move mode say that the paths around a move could not be laid anew (the move stands). The kinds of collision on a mod's page include doors.
- 2026-12-20 (P12a): `Collisions.tsx` is split into the modules above without a change in what it does. At a spot the hold-back while where characters walk is not known now also covers the *hide in this passage* entry of a side's menu and the keys that hide a side (they cannot go round the disabled buttons), and the wand's *hide near* button is held back, with the reason in its tip, while the ties of the objects it takes could not be read. The preview of a passage's version is not drawn from ties or walks that are not known, and a walks answer that could not be read counts every part as walked on instead of none. The preview of what stays at a passage no longer turns an unknown walks answer into "not asked". One list of the kinds, worst first (the ranking is derived from it), one cell size and one set of name helpers are shared by the pages.
- 2026-12-20 (P15): the head of an opened passage (`collisions-passage-head.tsx`) and the worklist toolbar (`collisions-toolbar.tsx`) are modules of their own, without a change of behaviour; the rule of when the hide keys, the menu entry, the decision bar and the hide-near button hold back is one pure function (`hide-gate.ts`, tested): walks unknown holds back all of them, ties unknown also the hide-near button. While the walks or the ties of an opened passage are not known, the list of what stays is empty (the head says which could not be read) instead of counting every part as walked on. The notice of unknown ties names the plugins that could not be read (`AnchorsAnswer`) at the spot, the wand, the move pane, Review and the passage head (`tiedIn` returns them). While they are only being asked, the head shows the checking line instead of an empty list. Keeping one door of a merge is refused, with the notice, where the ties of its doors could not be read (they were read as "no quest names a door"). Take every suggestion and the single-object lookup of the object card still count an unknown lookup without naming plugins.
- 2026-12-20 (P16): the moves of what goes along with a moved object are not remembered where the call failed (the next view asks again; nothing is drawn as carried meanwhile); the things of an earlier area or scan are forgotten when another area is shown or the view goes. A model shape whose indices point past its own corners, or are not whole triangles, is skipped and not drawn with corner 0; the occupancy grid of a model samples each triangle at half a cell per axis, so thin or long triangles in flat boxes are no longer missed. The check lists of the checked marks are made once per report, ignored set and patch. The notice of unreadable ties after *Take every suggestion* names the plugins that could not be read (`take-every.ts` uses the anchors answer), and the object card of a place to sit or work says so instead of "found by its kind". The tab of dependencies of a mod is offered only where the mod has a plugin in the load order. The key of a duel is built in one place (`duelKey`).
- 2026-12-20 (E1): a passage is decided as a whole (R6 to R8). A spot's reading follows what is hidden in fact (`decisionAt` over `choiceAt`): an explicit *Both* followed by hand-hiding no longer reads "both kept". The tick *Restore the game's objects too* is gone: keeping a side brings back every game object the other side changed in the passage, and *Original game* reads only when every part that may go is hidden. The passage head has a visible, named *Undo* that takes back exactly the decision; the line of a decision says the gist with *Highlight all* and folds its entries. A swapped game object counts for collisions as the swapper's part also against what was built on the game's version (the Lux Via bridge under JK's towers).
- 2026-12-20 (E1, review): a spot that reads *custom* is not open: what decides for the user (Take every suggestion, the questions, the pairs' rules, the open count, pins) reads `choiceAt`, only displays read `decisionAt`. The passage's undo button says *Reopen this passage* where it cannot take back exactly. Not measured: how many spots the swapped-object rule adds on the real setup (a mod swapping many bases, e.g. retextures, may add some; to be read from `reference-places`). A decision at a single spot still brings no game object back; the bridge comes back through the passage decision. The names in the list of what comes back are model or game names, not human names.
- 2026-12-20 (C1): the rules a passage and a spot keep are written down (R1 to R5) and tested. Keeping a side of a passage decides every spot of it, also those holding a part the game relies on (it used to leave them open, so a passage of ten spots read 2 of 10 decided after *Keep*): such a part is marked as standing on purpose and no choice hides it. A spot reads as decided from its parts hidden by any means (`decisionAt`, one reading for every page: list, health, head, patch book), with plugin names compared without regard to case. The notes of what a pointed-at choice would do are an overlay over the view, not lines under the bar, so pointing no longer moves the view. The sample has a passage of four spots, one with a part the game ties in (`dev/sample-api.ts`). The hover preview lists at most six entries and counts the rest. *Take every suggestion* decides spots holding a part that stays too (it left them open). Not reproduced: the Honningbrew buildings not recognised and the hand-hidden cart at Markarth Stables (see open points).
- 2026-12-20 (coordinator): a touch with a game object whose base a mod swapped is the swapping mod's doing even where the game's own model touched there too (the Lux Via bridge under JK's towers at Honningbrew Meadery was still left out by the check of touches as the game has them). Where the game's own model touched too, the swapped one must cut in 128 units or more (`SWAPPED_TOUCH`): on the user's setup this keeps the two Whiterun bridges (447 to 524) and drops the look-alike swaps of the unofficial patch and SMIM (17 to 112).
- 2026-12-20 (E3): the wand's outline and pulse follow the column whose knob was turned last, else the first column that takes something (R9); the other column's objects no longer light up with the shared level, and its count is shown faint. The count at each knob is still each column's own. A game object a mod only changed (its id is the game's) is still left out of that mod's wand, as before.
