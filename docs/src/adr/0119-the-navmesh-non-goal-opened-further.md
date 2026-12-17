# 0119 The navmesh non-goal opened further

- Status: accepted
- Date: 2026-12-16
- Read now: [Paths characters walk](../features/paths.md) describes how this works today ([ADR 0108](0108-feature-books-describe-the-app.md))
- Changes: the non-goal "Not a navmesh generator" in [Vision and non-goals](../product/vision.md) ([ADR 0118](0118-paths-built-for-things-placed-without-any.md) had opened it for things placed without paths, place by place, as an experiment); [ADR 0116](0116-automatic-decisions-and-patch-housekeeping.md) (what Automatic may keep)

## Context

Mod Mallet repairs paths where its own decisions broke them, grafts an
earlier mod's paths into the winner's, and builds paths for things a mod
placed without any. Of the broken places on the reference setup, a graft
mends most; where grafting fails (the same place laid twice, meshes a mod
replaced, big merges such as Tamriel 8,-3, cells a mod made without any
paths), nothing mends them, and the user, who wants "fix my Skyrim, done",
is left with the Creation Kit.

The user was asked on 2026-12-16 whether the line should move further and
answered yes. Three things were meant: regenerating the paths of a whole
conflict region, laying new meshes for cells and mods that have none, and
writing the navigation info map (`NAVI`) so that long ways know the meshes
Mod Mallet changed or laid. He also wants Automatic to take such results,
but only the good ones.

A generator is only as good as the shapes it is given. Until now every
check of paths (the wall test of a graft, the builder's heightfield, the
objects that stand in a triangle) weighed what the game draws. Characters
and objects are stopped by the Havok collision of a model, which is often
not what is drawn: a collision of simple boxes under a carved facade, an
invisible wall where nothing is drawn, no collision where something is
drawn (grass, banners, decoration). The Creation Kit lays paths from that
collision.

## Decision

1. **Mod Mallet reads the collision of the game's models and prefers it.**
   Where a model has a Havok collision (Skyrim and Skyrim Special Edition
   meshes), its triangles stand for the model in every check of paths
   (wall tests, the tests of what an object stands in or carries, the
   builder's input) and in the measure of how deeply two placed objects
   cross, where both have one. Where a model has none, the visible
   surface stands in as before, and the box where no model is read. The
   facts keep both, so that a result can say which it used.
2. **The non-goal opens for three things:**
   - regenerating the paths of one conflict region: the objects in
     conflict plus a margin, never a whole worldspace at once, built from
     the world as the patch leaves it (the winners, what is hidden gone,
     what is moved at its new place, what is brought back), with the
     existing meshes cut cleanly at the border and kept wherever they fit;
   - new navigation meshes for cells, and for mods, that have none,
     joined to their neighbours;
   - writing the navigation info map (`NAVI`) for the meshes it changed or
     laid, once its layout is understood and checked against the game's
     own data.
3. **Only on the user's word.** Each is done on the user's click, per
   place or as a list the user confirms. In Automatic, which the user
   chose knowingly (ADR 0116), only results the checks rate *good* are
   kept; *okay* ones are asked about; *experimental* ones never. The
   rating is the checks' (how much of the reference the paths cover, that
   every door reaches every door it reached, that nothing was lost), not
   the generator's.
4. **Reversible and in the patch.** All of it is carried in the plugin of
   paths of a patch, as every repair is; taking the patch away takes it
   away. A scan still only reads.
5. **Still out:** cover, ledge and jump links for new triangles, and
   finalizing meshes the way the Creation Kit does beyond what the game
   needs to walk. Changing another mod's plugin stays out too.

## Consequences

- The vision's non-goal shrank a second time. What this record opened is built (2026-12-17): the generator of its own (`navmesh_gen`), new meshes for cells that have none, laying a conflict region anew, `NAVI`, and Automatic taking results by their rating (*good* kept, *okay* asked, *experimental* never). How each works today is in the book of paths.
- Reading collision means more per model: the scan reads the same files,
  parses a little more of each, and keeps one more shape per model. A
  model's two shapes may disagree (a facade drawn but not collided), so a
  check can differ from before; the paths are then right by what the
  game stops, not by what is seen.
- Movable clutter often has its collision as a small box at the body's
  centre, not at the node; such shapes are read as stored. They matter
  little for paths, which take solid kinds.
- The collision formats not read yet (`bhkNiTriStripsShape`, planes,
  multi-spheres, convex lists, Fallout 4's physics) leave a model on its
  visible surface.
- `NAVI` is written for the meshes a plugin of paths carries (2026-12-16; entries of neighbours that gain a link are written too, 2026-12-17):
  one `NVMI` entry per mesh made from the mesh, and a copy of the game's
  `NVPP`. The layout was read back against `Skyrim.esm`'s real record and
  re-encodes byte for byte; the entry rebuilt from each mesh agrees with
  the game's except the flags and island data, which are kept as the game
  had them (none for a mesh without an entry). How the game merges `NVPP` of several plugins is not
  known: the copy is the winning version's.
- Nothing of it is tried in the game. Whether the game uses the `NAVI` entries Mod Mallet writes (new meshes included, and the entries of neighbours that gain a link) for long ways as it uses its own is an open risk, to be tried first.
- Not written, as decided: cover, ledge and jump links for new triangles. The real data proves only part of the cover word, and a guess could harm the game's search for cover, so new triangles get none.
- The rating thresholds that gate Automatic are the checks' own measures, not calibrated against an independent source.

## Alternatives considered

- **Keep to the visible surface**: simple, but wrong where the two
  differ, which is the common case for buildings and the whole reason
  the Creation Kit works from collision.
- **Replace the visible surface by the collision everywhere**: models
  with no collision (decoration, plants, banners) would vanish from the
  checks that are about what the user sees (the map of collisions in the
  sense of "these things overlap"); a pair is weighed by collision only
  where both have one.
- **Leave the line where it is**: the user's goal needs the three things;
  without them the graft's failures stay unmendable.
