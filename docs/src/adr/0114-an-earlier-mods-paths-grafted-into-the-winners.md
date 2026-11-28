# 0114 An earlier mod's paths grafted into the winner's

- Status: accepted
- Date: 2026-11-28
- Read now: [Paths characters walk](../features/paths.md) describes how this works today ([ADR 0108](0108-feature-books-describe-the-app.md))
- Changes: [ADR 0093](0093-paths-between-mods-repaired-where-it-is-safe.md) (a third repair between mods: changed versions are joined where they do not overlap) and the non-goal "Not a navmesh generator" in [Vision and non-goals](../product/vision.md) (which said changed versions are not merged); [ADR 0058](0058-paths-repaired-on-the-ground-below.md) (the plugin of paths may also carry neighbouring meshes whose links it renumbers, and name meshes of plugins the copied one does not know)

## Context

ADR 0093 repairs a mesh between mods only where the winner carries the
paths both started from unchanged (take the loser back) or where a lost door
sits on a triangle both share (re-attach it). Everything else went to the
Creation Kit, with the merge of two changed versions rejected because
renumbering triangles breaks the links neighbouring meshes name by number.

On the reference setup that left most broken places without a repair. The
user's example: in Windhelm's Palace of the Kings, `SkyrimSewers.esp` wins
the hall's mesh with the game's paths plus a sewer entrance, while
`JK's Palace of the Kings.esp` laid the hall anew and added an upper floor.
The upper floor's paths are gone: 3 doors and 15 seats, beds and work
places are no longer reached. Neither version can simply be taken, and the
user wanted an automatic, careful repair rather than the Creation Kit.

Measured on the reference setup (41 broken places): the loser's own
triangles mostly lie where the winner has no paths (an upper floor, a
yard, an extension) or where the winner laid the same ground its own way.
Where they meet, the two borders rarely share corners: in the palace the
upper floor's ground-floor rooms meet the winner's floor along a wall 5 to
140 units from where the winner's border runs.

## Decision

1. **A third repair, the graft.** The winner's version is kept whole, every
   triangle at its number; the loser's own triangles that lie where the
   winner has no paths are added after them and joined to them. Nothing of
   the winner's paths is taken away. It is tried where taking back is
   refused, before re-attaching a door, for the loser that has every other
   loser's change, else for each loser (the one that grafts most wins).
2. **What is grafted, and what not.** A triangle the winner has with the
   same corners is not added; one a version the winner was made with had
   and the winner took out is never brought back; one that lies over the
   winner's paths (or over what it took out) less than a character's height
   apart is left out, the two mods having changed the same place; one over
   or into an object a plugin other than the loser and those it builds on
   placed or changed is left out; a piece that would join nothing (no seam,
   no link, no door) is left out.
3. **Seams, each checked.** Where the loser's paths went on beside the
   winner's: corners within 4 units are one corner; a corner within 48
   units of the winner's border is moved onto it and the triangle split
   into a fan along that border; a border edge the seam runs along is split
   where the seam meets it (the triangle keeps its number, its new pieces
   follow); a gap of up to 160 units is filled, but only where the loser had
   paths, never over the winner's or over an object. No triangle may flip
   or lose its area.
4. **Neighbours are written too.** A grafted triangle's link to a
   neighbouring mesh is made on both sides where that neighbour's edge
   leads nowhere or names a triangle without that edge (a link made for
   the loser's numbering); links of neighbours into the mesh that name a
   triangle without the edge are renumbered to the one that has it. Every
   neighbour so changed is a copy of the version the game uses, with only
   edges changed, in the same plugin of paths. A copy that must name a
   mesh of a plugin its own plugin does not know names it through a widened
   list of masters (its masters, itself, then those plugins). A neighbour
   another repair of the patch already writes refuses the graft.
5. **Proved before it is offered.** With the paths around: at least one
   lost place must be reached again and no place reached today may be lost
   (ADR 0059); else it is refused ("restores nothing", "would lose") and the
   other repairs are checked. The scan's "Can be repaired" follows the same
   proof without the objects; the page's check includes them.
6. **Refusals say why:** the same place laid twice, objects in the way,
   nothing that would join, too many triangles, nothing restored, places
   lost, a neighbour another repair changes.

## Consequences

- On the reference setup 12 of the 41 broken places get a graft, which
  brings back 69 of the 77 places lost there; Windhelm's Palace of the
  Kings grafts 315 triangles and reaches all 18 again. With the two
  take-backs and three door re-attachments of ADR 0093, 17 of 41 have a
  repair (5 before). Every written mesh, neighbours included, reads back
  exactly as planned. Six are refused as the same place laid twice, thirteen
  because nothing lost would be reached again, two because nothing joins.
- Checking one mesh now reads the objects around it and their models and
  writes a trial plugin: up to about 20 seconds outside, where it was under
  one.
- The plugin of paths writes more records (neighbours) and may name more
  masters (the plugins of linked meshes).
- Grafted triangles keep the loser's flags; pieces of a split triangle the
  winner's. Cover is not carried, as for every new triangle. The search grid
  lists new triangles within the winner's grid box; one outside it is
  listed in the nearest square.
- The navigation info map stays the winner's (ADR 0093): long ways through
  a grafted area may not be planned until the game is tested.
- Nothing is tried in the game yet.

## Alternatives considered

- **Merge whole, renumbering everything** and rewriting every neighbour:
  breaks every door, cover and grid entry by number, touches far more
  records, and gains nothing over appending.
- **Take the loser's overlapping triangles in place of the winner's:**
  undoes the winner's own change; that is a decision for someone who looks
  at it, as before.
- **Snap or fill only:** joins too little; the palace needed a split.
