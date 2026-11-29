# 0093 Paths between mods are repaired where it is safe, on the user's word

> **Archived.** This record is history: it says why something was decided
> on its date, not how the app works today, and parts of it may no longer
> hold. How it works now: [Paths characters walk](../features/paths.md). Where the two differ, the book is right
> ([ADR 0108](0108-feature-books-describe-the-app.md)).

- Status: accepted; changed by [ADR 0097](0097-paths-between-mods-diagnosed-by-what-is-lost.md): the page is a diagnosis, and only places where characters lose something count; and by [ADR 0114](0114-an-earlier-mods-paths-grafted-into-the-winners.md): changed versions are joined where they do not overlap
- Date: 2026-11-27
- Changes: [ADR 0090](0090-the-vision-catches-up.md) and the non-goal "Not a
  navmesh generator" in [Vision and non-goals](../product/vision.md) (paths
  are also repaired where two mods' paths no longer meet);
  [ADR 0058](0058-paths-repaired-on-the-ground-below.md) (the plugin of paths
  also carries another mod's version of a mesh, and door triangles added to
  the winning one)

## Context

Two findings report paths of characters that mods break for each other
(`crates/mallet-analysis/src/navmeshes.rs`): `navmeshes.door-cut-off` (a
later plugin's navigation mesh no longer connects a door an earlier mod
added; a warning) and `navmeshes.changes-undone` (a later plugin's mesh
undoes an earlier one's; a note). Their remedy sent the user to the Creation
Kit. The user wants these repaired inside Mod Mallet, aimed at the problems
Mod Mallet finds and built so that the result works in the game. Not
navmeshing whole cells or repairing a mod by hand: that works badly and is
not the goal. ADR 0090 drew the line at "paths are repaired only where Mod
Mallet's own decisions broke them".

### What was measured on the user's setup

Skyrim SE with 397 active plugins and 41,511 navigation meshes, every
version of every mesh read, Mod Mallet's own plugins of paths left out:

- The scan reports 26 `door-cut-off` and 72 `changes-undone` findings, one
  per pair of plugins. Three of them name Mod Mallet's own installed plugin
  of paths as the winner: a copy written before the load order changed.
- Behind them lie 283 cases of a mesh, the version the game uses (the
  winner) and an earlier version of a plugin the winner was not made with
  (a loser), in 229 meshes. Comparing each with the version both were made
  from (the *base*, the last version of a plugin both build on), triangle by
  triangle by their three corners:
  - 72: the winner already has every triangle the loser added and none it
    took out. Nothing is lost there; the finding over-reports.
  - 101: what the loser changed and what the winner changed overlap seen
    from above. Joining them means deciding which building stands there: a
    question for someone who looks at it.
  - 110: the two changes lie apart. In 61 of them the loser's triangles
    have links into neighbouring meshes. Of the 675 such links, 481 are
    answered by the neighbour the game uses at the loser's triangle
    numbers: a merged mesh that numbers those triangles anew breaks them.
- Per mesh (229), with the loser that has every other loser's change (in 39
  meshes several losers changed it independently of each other):
  - 20: the winner's version has exactly the base's triangles, connections
    and doors (it carries an unchanged copy), and every link of the loser's
    version is answered by the neighbour the game uses;
  - 14: the same copy, but some of the loser's links would not be answered;
  - 3: the same triangles, other links;
  - 19: the same triangles, other door triangles: Open Cities, for
    example, takes the city gates' doors out of the city's meshes;
  - 134: the winner changed the paths itself.
- Of the 50 door entries a loser added and the winner lacks, 15 lie on a
  triangle the winner still has, with the same three corners, leading on.
- The navigation info map (`NAVI`): every mod's override holds only the
  entries (`NVMI`) of the meshes it changed (Skyrim.esm 15,462, JK's Skyrim
  293, clockwork 202), so the game merges them by mesh. In all 52 meshes of
  the first four groups the winner carries the entry the game uses. Every
  override also carries a whole copy of a block of about 25 KB (`NVPP`)
  whose layout and merging are not known here.

## Decision

1. **Two repairs, each for one mesh, each only where it is checked to be
   safe.** Everything else keeps the Creation Kit advice, now with the
   reason Mod Mallet does not repair it.
2. **The earlier mod's paths taken back.** Where the winner's version
   carries the paths both were made from unchanged, the loser's version is
   written into the plugin of paths, as the loser made it (ADR 0058's copy
   of a record, form IDs rewritten for the plugin's masters). It is refused
   unless every condition holds:
   - the loser has every other loser's change (it builds on them), so that
     taking it back loses no third mod's;
   - a base is found, and the winner's version has the base's triangles
     (by corners), the same connections among them, and the same links to
     neighbouring meshes;
   - the winner added no door triangle. Door triangles it took out of the
     base (Open Cities' gates) are taken out of the loser's version as well
     where it has the same triangle;
   - every link between the mesh and its neighbours that holds today (each
     side names the other) still holds with the loser's version, the
     neighbours as the game uses them;
   - its cell and worldspace can be copied, and the game is one whose
     plugins Mod Mallet writes (Skyrim).
3. **A door re-attached in the winning mesh.** Where taking back is
   refused and a door that the loser added (no base version has it), that no
   mesh the game uses connects, lies on a triangle the winner has with the
   same three corners, and that triangle leads on, the door entry is added
   to that triangle in a copy of the winner's version, as ADR 0088 renames
   one. Nothing else of the winner's mesh changes.
4. **What is not repaired, and why**, is said for each mesh: the changes
   overlap; the winner changed the paths there itself; several mods changed
   it without each other; links to a neighbour would break; Mod Mallet's own
   repair over hidden objects changes the same mesh in this patch (that
   repair is kept); or the record cannot be copied. A merge of two changed
   versions is not built: it numbers triangles anew and breaks the links
   neighbours name by number, and those neighbours are often contested too.
   Laying paths for new land or buildings and finalizing meshes stay the
   Creation Kit's.
5. **The navigation info map is not written.** The entry the game uses for a
   repaired mesh stays the winner's, which may lack a door the loser added
   or list another mesh's joins. Writing `NAVI` needs its `NVPP` block,
   which every override carries whole; that waits until its layout is read
   and an entry's effect has been seen in the game.
6. **The user decides each one.** A page of its own, *Paths*, beside Map
   collisions and Asset collisions, lists the meshes behind the two findings:
   where, which mods, what the game does now, and what the repair would do,
   in one line. Picking one draws the place in 3D with the paths mode: the
   winner's triangles the repair takes away in red, the loser's it brings
   back in green. "Repair" and "Leave" are decisions like any other (ADR
   0081), kept under `pathfix:<navmesh>` in the patch being edited and
   carried into its plugin of paths when it is written. The repair is
   checked again when the plugin is written, and refused there if the setup
   changed. The finding's remedy points to the page where a repair is
   possible.
7. **Where characters get to is checked before and after** (ADR 0059) on
   the meshes around: which doors and places are reached with the winner's
   version and with the repair, so that the page can say "characters reach
   the door of X again".
8. **The scan lists the meshes** behind the two findings in the report
   (`pathConflicts`): the mesh, its place, the winner and the losers, and the
   doors cut off. The checks of points 2 and 3 run when the page asks, on
   the cells of that mesh and those around it.

## Consequences

- On the user's setup the scan lists 225 meshes (Mod Mallet's own copies
  left out). The check offers a repair for 18: 16 taken back, mostly where
  clockwork, Open Cities and moonandstar carry the game's old paths over JK's
  Skyrim, JK's city mods and the unofficial patch, and 2 doors re-attached.
  It refuses 101 because the winner changed the paths there too, 50 because
  nothing is lost, 39 because several mods changed them without each other,
  and 17 because links to the paths around would break. Of the 47 doors
  the losers connected and nothing the game uses does, 5 are used again:
  the entrances of the two Hammet's Dungeons (on Solstheim and near
  Goblands), the cave door rkung-zel leaves behind, Vigilant's door in the
  Windhelm Bloodworks and quest_pitfighter's door in Windhelm. Checking one
  mesh takes under a second; written together, the 18 make one plugin in
  about 7 seconds, and read back each mesh has exactly the loser's
  vertices, triangles and links.
- The check is the one the writer makes: a mesh is offered only where its
  record, cell and worldspace can be copied. Solstheim's worldspace carries
  the model of its clouds (`MODL`, `MODT`), a path and numbers without
  references, which the copy now takes as they are.
- A taken-back mesh undoes nothing of the winner's paths, because the winner
  had changed none; the doors it took out stay out. Flags and cover of the
  winner's triangles are not compared: a flag the winner set on the game's
  own triangles and nothing else would be lost with them.
- Most door findings stay with the Creation Kit: the winner changed the
  paths there (Open Cities, Skyrim Sewers and JK's mods over each other), or
  several mods changed the same place.
- The plugin of paths names more masters: the losers whose versions it
  carries.
- The info map stays the winner's for these meshes. A character planning a
  long way through a door brought back may not find it until the map knows
  it; inside the cell the door works. This is what the first test in the
  game has to show.
- A plugin loaded after the patch that changes the same mesh undoes the
  repair, as for every repair (ADR 0052).
- The finding's over-reporting (the meshes where nothing is lost) and the
  stale copy of Mod Mallet's own plugin are visible on the page and left for
  the analysis to learn later.
- As for the repairs over hidden objects, a copied cell is the version the
  game uses, which can be Mod Mallet's own plugin of moves of another
  patch; that plugin then becomes a master of this patch's plugin of paths.

## Alternatives considered

- **Merge both versions** into the winner's numbering, adding the loser's
  triangles where they do not overlap. It fits 110 cases on paper, but
  breaks the neighbours' links to the loser's triangles (481 of 675), so
  the neighbours would have to be written too, and they are contested in
  turn. Not built until a case shows it is needed and can be checked.
- **Let the user pick any version** of a mesh. Without the checks above it
  loses the winner's own paths or breaks links; with them it is point 2.
- **Write the info map entry of the loser too.** Every override carries a
  whole `NVPP` block; a written one that is wrong could break long ways in
  the whole world. Left until it is understood.
- **Generate the missing paths** as the Creation Kit does. Not Mod Mallet's
  work (ADR 0090).
