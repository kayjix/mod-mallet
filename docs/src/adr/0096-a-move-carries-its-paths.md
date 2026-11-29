# 0096 A move carries the paths characters walk on

> **Archived.** This record is history: it says why something was decided
> on its date, not how the app works today, and parts of it may no longer
> hold. How it works now: [Paths characters walk](../features/paths.md). Where the two differ, the book is right
> ([ADR 0108](0108-feature-books-describe-the-app.md)).

- Status: accepted
- Date: 2026-11-28
- Changes: [ADR 0060](0060-objects-moved-a-little-through-a-plugin.md) (its
  first limit, "navigation meshes", is lifted: a move takes its paths along);
  [ADR 0058](0058-paths-repaired-on-the-ground-below.md) (the repair also
  lays paths where a moved object stood and around where it now stands);
  [ADR 0094](0094-picking-several-objects-and-moving-them-together.md) (the
  move panel says what the move does to the paths); [ADR 0095](0095-signs-keys-a-ring-of-tools-and-edit-targets-in-3d.md)
  (a sign among the move panel's badges for the paths carried along)

## Context

Moving an object (ADR 0060, 0094) changes where the game draws it and where
it stops characters. The paths characters walk on, the triangles of the
navigation meshes, stayed where the Creation Kit laid them: moved sideways,
a deck's paths hang in the air beside it, and the ground's paths run into
the object where it now stands. ADR 0060 left this open.

The user put the goal so: if a character expects to walk onto a boat and
the boat is removed, the path must be cut (ADR 0052); if the boat is only
moved, the character must find the new way there. Nothing of this has been
tried in the game, so what is written has to hold together: edges and
links both ways, door triangles, the search grid, and it is read back in
the tests.

## Decision

A move carries its paths by itself, as part of the move decision: there is
no separate choice. When a patch with moves is written, its plugin of paths
(ADR 0058, 0070) takes every move its plugin of moves makes and works out,
in the versions the game uses of the meshes around, in one pass with the
repair over what the patch hides there:

1. **The triangles on a moved object go along.** Which triangles lie *on*
   the object is decided by its model's triangles, as for a hidden object
   (ADR 0051): a deck, a bridge, stairs, a platform. They keep their
   numbers, are moved and turned as the object is (about the upright axis
   through its origin, clockwise as the game counts), and still lead onto
   each other.
2. **Where they met the paths around**, a corner shared with them stays
   shared if the move shifts it by no more than 16 units (`TOUCH`, about
   23 cm), or slides it along that edge by no more than 72 units (`SLIDE`,
   about a metre): the carried triangle beside it leans a little instead.
   Farther, the carried triangles get corners of their own and the edge
   leads nowhere on both sides, until it is joined again: to an open edge
   the carried triangles now touch (both ends within 16 units), or by new
   triangles laid between, where both edges lie at the height of the
   ground. What cannot be joined stays connected only where it touches.
3. **Where a moved object now stands, the paths are laid anew around it.**
   A triangle of the paths around that the object stands on anywhere
   (tried every 32 units across it: the object reaches down to less than a
   character's height above it and up to more than a step) is taken out,
   as for a hidden object (ADR 0052). Its area is laid again with new
   triangles on its own plane, every 64 units, joined to the edges that led
   onto it, but not where the object stands: an arch keeps its passage, a
   column gets a hole its size, not that of the large triangle it stood on.
4. **Where a moved object stood on the ground, the ground is laid** as
   under a hidden object (ADR 0058): the hole the Creation Kit left around
   it is joined to the paths around.
5. **New paths stay where the move freed something.** They are laid only
   where a moved object stood (within 128 units), in the gap a move opened,
   or in an area taken out under it; they join only the edges the move
   opened and the edges around where it stood; and nowhere an object that
   stays stands (its model, read for every object within about 11 m of
   where the moved ones stood and stand). The repair over hidden objects
   keeps its own rules (ADR 0058), except that in a place with moves its
   new triangles too keep clear of what stays.
6. **Door triangles follow the door.** A moved door's entries that do not
   lie on carried triangles go to the triangle in front of where it now
   stands (the middle of its old triangle, moved as the door; within
   96 units). An entry on a carried triangle goes along with it. An object
   moved off a door's way frees the ground there as in 4.
7. **Removed objects keep today's behaviour**: the paths over them are cut
   out and laid on the ground below (ADR 0052, 0058). A triangle on both a
   hidden and a moved object is cut out. In a mesh the moves change, the
   paths over every object the patch hides near them are repaired in the
   same copy, even where the user turned the repair of that place off:
   one copy cannot leave them in the air beside carried ones.
8. **Written with the move.** The meshes the moves change are copies of the
   versions the game uses (ADR 0058), worked out from where the game has
   the objects as the area reader reads them without Mod Mallet's own
   plugins of moves (ADR 0099), and from meshes
   without its own plugins of paths. A carried triangle is listed again in
   the search grid where it now lies. Door entries that follow their door
   are taken out of the copy and added to the triangle in front, with the
   number the version copied writes before the door and the triangle's door
   flag (as ADR 0093 adds doors). A mesh the moves change keeps the repair
   over hidden objects in the same copy; the moves come first.
9. **The move panel shows it as a badge** of ADR 0095 (`moved_walkways`):
   once a move rests for 0.6 s, a path sign with the number of triangles
   carried along, marked as a warning where an edge leads nowhere or a
   place is lost; its words, also shown when it is clicked, say it in one
   line: "Paths: 2 pieces go along · 1 of their edges leads
   nowhere · 15 cut out where it now stands · 70 laid anew · 1 place no
   longer reached". Where characters go is followed before and after
   (ADR 0059) with the destinations that move standing where they now
   stand. With the paths mode on, the view draws where the carried paths
   were and what is cut out in red, where they now stand and what is laid
   in green.

Where a model cannot be read, the box its record gives (`OBND`) stands for
it, for statics, doors, furniture, containers and activators only: effects
such as fire and smoke, lights and trees fill their box with nothing solid.

## What was measured on the user's setup

Read-only, Skyrim SE with about 400 plugins. The active patch holds 37
recorded moves (the brief named 18; more were recorded since). The plugin
of moves writes 36; `Update.esm` 0x000F15 is not found where the move says.
Worked out in five groups:

| Where | Moves | Carried along | Cut out where it now stands | Laid | Where characters go (48 checked unless said) |
|---|---|---|---|---|---|
| Markarth outskirts, Tamriel −42,0 | 1 (JK's, 63 units north, 35°) | none | 7 of clockwork's version of `skyrim.esm:106500` | 0: the edges around are not at the land's height | nothing changes |
| Heljarchen gate, Tamriel 17,11 | 10 (JK's Nightgate Inn: arch, columns, skull, braziers, fire, smoke; about 20 m north, 30°) | none (as ADR 0094 found) | 15 of JK's `skyrim.esm:101205` | 70 | nothing changes |
| Nightgate Inn, Tamriel 17,10 and 18,10 | 9 (191 east, 397 south, 161 down) | none | 21 in two meshes | 128 | nothing changes |
| Whiterun outskirts, Tamriel 4,−3 and 4,−4 | 13 (JK's fence and gate pieces, the game's cart and its markers) | none | 28 in two meshes of JK's | 388 | 4 only by a much longer way, among them JK's fence gate door `WRFenceStrGate01Door01` |
| Midwood Isle, Tamriel −16,22 | 3 (about 16 m east-north-east) | 12 triangles of JK's Solitude Outskirts' `skyrim.esm:0F5D93` | 14 | 348 | of 20: the three Midwood Isle markers left behind on the old place (a sit ledge, two look-out spots) lose their way |

- Cutting a triangle a moved object stands on, without laying its area
  anew, first cut 2 large triangles under the Heljarchen gate's arch wall
  and columns: 21 places of Cutting Room Floor's farm were then reached only
  by a long way round. Laying the area anew around the parts (point 3)
  keeps every way.
- At Midwood Isle the carried deck lands 16 m away, its 6 edges to the
  paths around neither touch other paths nor lie at the land's height:
  they lead nowhere, and the markers that stayed behind on the old place
  have nothing to stand on. Taking the markers along in the move (ADR 0094
  takes only what has nothing to draw) would let them stand on the carried
  paths.
- The whole plugin of paths, built in memory: 9 meshes, 215 KB, light, 9
  masters (among them the patch's own plugin of moves, whose cell is the
  winning one, as ADR 0093 found), in 17 s, no mesh refused. Every written
  field reads back whole: each edge within a mesh is led back, every link,
  door and search grid entry names a triangle that is there, and the
  analyses' reader reads it.
- The panel's first ask on a setup reads every plugin's objects of the
  area, about 14 s; later asks take 2 to 4.5 s.

## What is refused, and why

- **A carried patch that lands along an edge of other paths** whose
  corners do not match (a pier moved along the shore by more than a
  metre) is not joined there: joining needs the triangles of the paths
  around split at the carried corners, which changes their numbers' areas
  and the links of neighbours that name them. It stays open; where
  characters go says what is lost.
- **Edges above the land** (a deck joined to a walkway on a wall) are kept
  only within `TOUCH` and `SLIDE`; moved farther they lead nowhere, since
  new paths are laid only at the height of the ground.
- **A door with no triangle within 96 units in front of where it now
  stands** keeps its entry where it was; the panel names it.
- Moves the plugin of moves does not make (not found, unknown fields)
  carry nothing.
- A repair between mods (ADR 0093) of a mesh the moves change is refused,
  told as for a mesh repaired over hidden objects: both cannot be one
  copy.
- As in ADR 0058: no cover for new triangles, no ledge links, the
  navigation info map (`NAVI`) is not written, no finalizing.

## Consequences

- Moving a deck, a bridge or stairs no longer leaves its paths hanging
  beside it; moving a column, a fence or a gate onto the paths cuts a hole
  its size. The plugin of paths now exists for every patch whose moves
  change a mesh, without a choice of its own; removing the patch's mod
  puts the paths back with the objects.
- Laying anew under a moved object adds many small triangles (64 units
  apart): at Whiterun 28 taken out, 388 laid. Meshes stay far below the
  limit of 65,535 triangles.
- A move that cuts a path through (the Whiterun fence) is told as a detour
  in the panel before it is recorded, and the user can move it again.
- The panel's check takes the move alone; the plugin of paths also repairs
  what the patch hides in the same meshes.
- A moved door's teleport, on the door at the other side, still lets the
  player arrive where the door stood (ADR 0067 changes teleports only for
  merged doors).

## What has to be tried in the game

1. Install the patch with its plugin of paths; `coc` into each changed cell
   (Tamriel −42,0; 17,11; 17,10; 18,10; 4,−3; 4,−4; −16,22) and wait: no
   crash on loading the meshes.
2. Heljarchen: tell a follower to wait beyond the moved gate and call them
   back through it; watch the farm's people go about their day. Nobody
   walks into the columns, the gate's passage is used, the old place of
   the gate is walkable.
3. Whiterun outskirts: follow a guard or the cart driver through JK's fence
   gate; the detour the panel names should be visible as a longer way.
4. Midwood Isle: order a follower onto the moved rock: as the panel says,
   no way leads up; the markers stay behind.
5. A deck nudged by 35 units along its pier (any small move): characters
   still step from the pier onto the deck.
6. Long ways through these cells (a follower sent across the map, a
   carriage) still find their way: the info map is not updated.
7. Remove the patch's mod: paths and objects are back as before.

## Alternatives considered

- **Shift only the vertices of the triangles on the object**, keeping every
  shared corner and edge (ADR 0060's sketch). Every move would stretch the
  triangles at the seam over the gap the move opens, over water or rock
  the Creation Kit kept free. Shared corners stay only within a hand's
  width, or a metre along the seam.
- **Cut whole triangles under where a moved object now stands.** A column
  on a large triangle of open ground would take out several square metres
  of paths; measured at Heljarchen, a farm then lost its short ways.
- **A separate decision "carry the paths"**: every move that touches paths
  needs it, and a move without it leaves paths in the air. It is part of
  the move.
- **Splitting the paths around where a carried edge lands along them**: it
  would join a pier moved along the shore. It renumbers the areas of
  triangles other meshes link to; left until a case in the game shows the
  open edge matters.
