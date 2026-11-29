# 0098 Small edits of the paths by hand, each checked and confirmed by the user

> **Archived.** This record is history: it says why something was decided
> on its date, not how the app works today, and parts of it may no longer
> hold. How it works now: [Paths characters walk](../features/paths.md). Where the two differ, the book is right
> ([ADR 0108](0108-feature-books-describe-the-app.md)).

- Status: accepted
- Date: 2026-11-28
- Changes: [ADR 0090](0090-the-vision-catches-up.md) and the non-goal "Not a
  navmesh generator" in [Vision and non-goals](../product/vision.md) (the
  user may also mend the paths by hand, one small checked edit at a time);
  [ADR 0058](0058-paths-repaired-on-the-ground-below.md) (door triangles for
  doors that had none are no longer out of reach; a new triangle taken out
  again leaves the search grid)

## Context

Mod Mallet repairs paths where its own decisions broke them (ADR 0058,
0088) and, where it is checked to be safe, between two mods (ADR 0093).
Everything else is sent to the Creation Kit. On the user's setup that is
most of it: ADR 0093 refuses 101 meshes because the winner changed the
paths too and 39 because several mods changed them, and doors stay cut off
there. Moves (ADR 0060, 0094) leave paths running through a building at its
new place and a hole where it stood. The user wants to mend such spots in
Mod Mallet, explicitly without real pathing work: no navmeshing of whole
cells, no cover or ledges, no finalizing as the Creation Kit does.

Four tools were agreed: connect two edges, or an edge and a door, with a
strip of triangles; block (take triangles out); fill an outline; attach a
door to the nearest triangle. The 3D views get an Objects | Paths switch
with picking of triangles and edges and a registry of tools (another
session's work); this record is the engine, the decisions and the API the
tools call.

What was found out for it, on the user's setup (Skyrim SE, 397 plugins):

- Every door entry of a navigation mesh writes the same number before the
  door: `0xE48B73F3`, in all 1,703 entries of `Skyrim.esm` and all 163 of
  `Dawnguard.esm`. Its meaning is not known. Nearly all door triangles
  carry the `Door` flag (`0x0400`).
- Everything else the writer needs is ADR 0058's: new triangles after the
  old ones, taken-out triangles kept but leading nowhere, links on both
  sides, the search grid, form IDs rewritten for the plugin's masters.

## Decision

1. **Four tools, each a small change of the meshes the game uses.**
   - *Connect*: an open edge (one that leads nowhere) to another open edge,
     with a strip of triangles in pieces of at most 256 units, or to a
     placed door: the strip ends in front of it (as wide as the edge, 64 to
     160 units), and characters step through the door on its last piece. On
     the land where both ends lie on it, else straight between them. At
     most 2,048 units (about 30 m).
   - *Block*: the picked triangles are taken out as ADR 0052 takes them
     out: they keep their numbers, nothing leads onto them or away from
     them, in their mesh or a neighbouring one, their doors are lost, and
     they leave the search grid and the cover list. At most 512.
   - *Fill*: an outline of 3 to 64 points, at most 2,048 units across, that
     does not cross itself. Its points move onto corners of the paths
     within 48 units; the open edges of the paths along and inside it are
     joined. Where every point lies on the land, the area is triangulated
     with points on the land every 128 units, as ADR 0058 lays paths;
     elsewhere (a deck, a floor) between the outline's own points, at the
     heights they were picked at. Triangles on paths that are there, or
     steeper than about 60 degrees, are left out, and so are parts that
     join no path. At most 512 triangles.
   - *Attach a door*: a placed door that no triangle the game uses names
     gets a door entry on the picked triangle or, unpicked, on the nearest
     one within 256 units (about 3.5 m) seen from above and 128 in height.
     The entry writes the number the mesh's own door entries write most,
     else `0xE48B73F3`; the triangle is flagged as a door.
   New triangles go into the mesh of the cell their middle lies in outside
   (one of those they join, if it lies there), into the mesh they join most
   inside. No mesh is made: where the cell has none, the edit is refused.
2. **Each edit is checked before it counts,** whole or not at all, and a
   refusal says why (`PathEditRefusal`): the triangle or edge is no longer
   there, already taken out, or not open; the edges do not face each other
   (the strip would twist); larger than a small repair; too steep; it would
   lie on paths that are there (seen from above, within 96 units in height);
   the outline is bad or joins nothing; no mesh in the cell; the door is
   not found, already used, or has no triangle near; too many triangles for
   a mesh (16-bit numbers); the result would not hold together (every edge
   that changed must lead onto a triangle that leads back over the same two
   corners, in the same mesh or by a link of the neighbour that names it;
   a guard against Mod Mallet's own mistakes); another repair of the patch
   changes the same mesh; or a mesh cannot be copied into a plugin.
3. **Edits build on the paths every repair starts from** (the meshes
   without Mod Mallet's own plugins of paths) and on each other, in the
   order they were made: a door can be attached to a strip just laid. An
   edit names triangles and edges by mesh and number and also by their
   corners; when the numbers change it finds them by their corners, else
   it is refused as no longer there.
4. **An edit is a decision** (ADR 0081): `pathedit:<id>` in the patch
   being edited, its value the JSON of the edit (`PathEdit`: id, order,
   location, tool) as the engine's check returned it. Taking the decision
   back undoes it; an edit that built on it is then refused when the plugin
   is written. The patch page lists each edit with the paths' decisions.
   The window asks first, with `path_edit(edit, earlier)`, where `earlier`
   are the patch's edits before it; the TS module `path-edits.ts` builds
   the tools, numbers new edits after the patch's others, asks the engine
   and keeps the result.
   In the 3D views the four tools take the places ADR 0095 kept for them
   (`paths.connect`, `paths.block`, `paths.fill`, `paths.door`), in the bar
   and the ring while clicks pick paths. Connect takes two picked open
   edges, or one and a chosen door; Block the picked triangles; Fill the
   area around the picked edges (their corners seen from above); Attach a
   door the chosen door and, if one triangle is picked, that triangle. A
   tool that cannot work says why in its tooltip. A panel in the view shows
   the engine's check before anything is kept: what it lays (green), takes
   out (red) and makes a door triangle (blue) drawn over the paths; badges
   for the triangles, each door (walked through or not) and the places
   lost or reached again, a click on those listing them; or why it is
   refused. "Keep" makes it a decision, "Discard" drops it. The doors to
   choose are those near what is picked that no path leads through
   (`path_doors`, nearest first). The edits kept in the place shown are
   listed with Undo. Where the page of paths (ADR 0097) has no safe repair
   for a broken place, "Fix with the path tools" switches its view to
   paths and offers the doors lost there.
5. **Edits are written into the plugin of paths with the other repairs.**
   Each mesh an edit changes, its neighbours whose links lead onto changed
   triangles included, is one copy of the version the game uses (ADR 0058).
   A mesh another repair of the patch writes (over hidden objects, re-
   attached doors, between mods) is not edited: that repair is kept and the
   edit refused. An edit whose meshes cannot all be copied is left out
   whole, and the others made again without it, so that no half of an edit
   (a link without its strip) is written. What is left out, and why, is in
   the result (`CreatedPaths::not_edited`) and the log.
6. **Where characters get to is checked before and after** (ADR 0059): the
   places the edit puts out of reach or makes much farther (`lost`), those
   it brings back within reach or makes much nearer (`gained`: what undoing
   it would lose), and for each door it attaches or takes the triangles of,
   whether characters reach it and step through it before and after.
7. **Still the Creation Kit's**: whole cells, new meshes, cover, ledges and
   jump links, the navigation info map (`NAVI`), and finalizing. Mod Mallet
   does not know the collision of what stands in a place: a strip can run
   through a wall that has no paths behind it. The 3D view shows the edit
   over the objects, and the user decides.

## Consequences

Tried on the user's setup, read-only (each check under a second; nothing
was written into the game, a mod or Mod Mallet's folder):

- **Doors ADR 0093 leaves cut off.** Of eight doors in meshes it refuses,
  attaching works for four: both doors of JK's The Bards College in
  Solitude's Bards College (Skyrim Sewers wins), and one of JK's Blue
  Palace, each reached and walked through afterwards. The manhole Skyrim
  Sewers adds in Windhelm attaches to a triangle that is itself cut off
  from the rest, so characters still do not reach it; the check says so.
  The other four have no triangle within 3.5 m; *connect* reaches them: the
  two doors of JK's Temple of the Divines from edges 550 and 620 units away
  (four triangles each), the three remaining Blue Palace doors only from
  edges 1,040 to 1,170 units away (eight to ten triangles), long enough
  that a wall may stand in the way. In the Temple, one strip passes close
  to chairs and a workbench, which then are nearest to it: the check
  reports eight "longer" ways there, which is the model of ADR 0059
  measuring from the nearest triangle rather than a real detour.
- **JK's Nightgate Inn, moved by the user's patch** about 1,400 units
  north (Tamriel 17,11). *Block* on the 7 triangles under one moved piece
  of the building: 29 places around get a longer way, as characters now go
  around it. *Fill* of the hole where it stood: a 600-unit square reaches
  no open edge and is refused; a 900-unit one lays 7 triangles on the land
  joined to the paths around, a 1,200-unit one 13. *Connect* of two open
  edges there closes a notch with one triangle.
- **Written and read back**: the two Bards College doors and the Nightgate
  fill make one plugin of paths of two meshes in about a second; the door
  entries carry `0xE48B73F3` and the door flag, and both fields read back
  and write again byte for byte. Its masters include the plugin of moves
  of the user's other patch, whose copy of the cell is the one the game
  uses (as ADR 0093 noted).
- A mesh another repair of the patch changes cannot be edited by hand yet;
  mending Mod Mallet's own repairs, or paths a move carries (being built
  beside this), needs the edits to apply on top of those repairs.
- Long strips and fills are limited to about 30 m; larger gaps stay with
  the Creation Kit. Undoing an edit another one built on leaves that one
  refused, and the patch page lists both.
- As every repair, a plugin loaded after the patch that changes the same
  mesh undoes the edits, and the navigation info map still knows the old
  doors and joins: a long way planned through a newly attached door may
  not be found until the info map knows it; inside the cell it works.

## Alternatives considered

- **A free navmesh editor** (moving corners, drawing triangles one by
  one). Without the collision of what is placed, free editing produces
  paths through walls and rocks that nothing can check; four narrow tools
  with checks keep each edit small and its effect visible.
- **Generating the paths of an area or a cell.** That is the Creation
  Kit's work (ADR 0090) and needs the collision Mod Mallet does not have.
- **Editing on top of Mod Mallet's own repairs.** Wanted later; refused
  for now so that two repairs never write different copies of one mesh.
- **Refusing strips that cross the edge of the paths** as walls. Any open
  edge that runs through a new triangle makes the triangle beside it
  overlap the strip, which is refused already; walls with no paths behind
  them leave no trace in the meshes either way.
