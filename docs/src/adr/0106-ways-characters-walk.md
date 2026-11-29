# 0106 The 3D views show the ways characters walk, the triangles only where paths are edited

> **Archived.** This record is history: it says why something was decided
> on its date, not how the app works today, and parts of it may no longer
> hold. How it works now: [Paths characters walk](../features/paths.md). Where the two differ, the book is right
> ([ADR 0108](0108-feature-books-describe-the-app.md)).

- Status: accepted
- Date: 2026-11-28
- Changes: [ADR 0071](0071-the-paths-mode-of-the-3d-views.md) (the switch
  "Paths" draws ways instead of triangles outside the edit target "Paths"
  and the page of paths); [ADR 0095](0095-signs-keys-a-ring-of-tools-and-edit-targets-in-3d.md)
  (the edit target "Paths" shows the triangles)

## Context

The switch "Paths" of the 3D views (ADR 0071) draws the navigation meshes:
thousands of see-through triangles, the game's in blue, the mods' striped.
The user finds them hard to read in the normal views and asked whether
Skyrim has walking routes to see instead: where people go from one place to
another, the way they would take.

Skyrim has no footpaths laid down. A character's routine (an AI package)
names where to go: a door, a bed, a seat, a forge, a spot nearby of a kind,
or the next marker of a chain linked one after the other (`XLKR`), as a
guard patrols. The character finds its way there over the triangles of the
meshes, through door triangles into other cells. So the ways characters
walk can be told from the places that matter and the meshes, which Mod
Mallet already reads (ADR 0059, 0069).

The triangles stay needed where paths are judged and edited: on the page of
paths, where repairs between mods are decided (ADR 0093, 0097), and while
clicks pick pieces of path (ADR 0095, 0098).

## Decision

1. **What a way is.** A way joins two places over the paths the game uses:
   - **between doors**: the doors that lead elsewhere (a gate in a fence or
     a door inside the same cell is passed, not walked to) and the places
     of the world map are hubs. Their ways are the fewest shortest ways
     that join every hub: a tree, which reads like the streets of a place;
   - **to a place**: each bed, seat, place to lean and place of work from
     the hub nearest to it along the paths, where characters come from.
     In a part of the paths without a hub, such as a camp in the wild, the
     places are hubs among themselves;
   - **patrols**: two places or markers in view, one naming the other as
     its linked reference, are walked one after the other.
   Places to stand and other furniture are many and say little: they count
   only on a chain.
2. **Found as characters walk.** `mallet_analysis::routes::ways` runs over
   the same graph of triangles as ADR 0059: one search from all hubs at
   once tells each triangle its nearest hub; the meeting points of their
   regions give the tree between hubs (Kruskal); the ways to places follow
   the same search back. Each way is pulled tight along the triangles it
   crosses (the funnel of string pulling) and laid on them, a point at
   least every two metres, so that it is drawn where a character walks
   and not from the middle of one triangle to the next. A way through a
   door is a line on each side.
3. **Before and after the choices.** With the objects the choices hide,
   the paths over them are cut out (ADR 0052), or repaired where the
   repair of the mesh is chosen (ADR 0058), and every way is found again:
   it stays, gets much longer (half as long again and 15 metres longer,
   as in ADR 0059), breaks, or is new where no way led before.
4. **The engine command.** `area_routes(world or cell, centre, radius,
   hidden, repaired)` takes the meshes from the reads the paths mode keeps
   (ADR 0071), reads the places in view (at most 400, the nearest to the
   point first) and their linked references from the pointers of ADR 0046
   (at most 128 chains), and keeps the last eight sets of places and the
   last eight answers, by place, cells and choices.
5. **The views draw the ways.** Outside the edit target "Paths", the
   switch "Paths" draws the ways as lines on the ground over a dark
   casing, coloured from the Okabe–Ito palette by what they lead to:
   between doors white and thicker; to beds sky blue; to seats yellow; to
   work orange; patrols reddish purple and dashed. A way the choices make
   much longer is drawn as it will be, its old line grey and dashed, with
   a badge of how many metres it grows; a broken way is vermilion and
   dashed with a cross in its middle; a new way has a bluish green casing.
   Doors, places of the map and markers of patrols are marked; places
   where characters do something keep their own switch. The lines are
   painted over everything on the canvas the views draw their signs on,
   like the ways of ADR 0059.
6. **The legend says what a way is** in one line, counts the ways of each
   kind (pointing at one lights it), counts those the choices change and
   names the first five, keeps the problems of ADR 0071, and says how to
   see the triangles.
7. **The triangles where paths are edited.** The triangles, their makers
   and their legend show while clicks pick paths (ADR 0095) and always on
   the page of paths (`usePathsMode({ mesh: true })`). The switch keeps
   its place, name and key; only its tooltip says which it shows.

## Consequences

- At Whiterun Stables (Tamriel around 18500, −10800, the cells within one
  cell, read only, about 320 plugins): 15 doors and 2 places of the map,
  8 seats and 26 places of work; 15 ways between doors and 33 to places.
  Hiding JK's Whiterun's Outskirts' 227 objects there breaks the way to a
  `LookFarMarker` 50 metres from the stables; the rest stays.
- In the Bannered Mare: 3 doors, 8 beds, 37 seats and 9 places of work;
  2 ways between doors and 54 to places.
- Time on that setup: the meshes of nine cells are read in 0.3 to 0.5
  seconds (shared with the triangles), the ways found in 0.5 to 0.6
  seconds; for the most cells read (36 cells, 24,000 triangles) 0.8 and
  0.8 seconds; afterwards from the kept answers in milliseconds. The
  first ask in a session reads the pointers of every plugin for the
  chains, 1.3 seconds, as the object card does (ADR 0046).
- The ways are the likely ones, not a character's own: which character
  sleeps in which bed or works at which forge is spread over routines,
  factions and scripts. A way is from the nearest hub, which is where most
  characters come from, not always where one does.
- The way is the shortest over the middles of the triangles, pulled
  tight; the game's own search cuts corners a little differently. Lengths
  are approximate, which is enough to tell a detour.
- Moving objects (ADR 0096) does not change the ways drawn yet; the move
  panel tells what a move does to the paths.
- The rules of the page of paths' own legend no longer reach the legend
  of the 3D views (they had added a square before every word of it).

## Alternatives considered

- **Every place to every place.** Tens of thousands of lines over a town,
  and as hard to read as the triangles.
- **Draw the triangles more faintly.** Still says nothing about where
  characters go, and hides what a choice breaks among the rest.
- **Follow the characters' routines.** Would name who walks where, but
  packages with locations "near" a reference, sandbox areas and scripts
  leave most routines without a single place; the places themselves are
  known.
