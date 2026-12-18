# 0118 Paths built for things placed without any

- Status: accepted; changed by [ADR 0119](0119-the-navmesh-non-goal-opened-further.md)
- Date: 2026-11-29
- Read now: [Paths characters walk](../features/paths.md) describes how this works today ([ADR 0108](0108-feature-books-describe-the-app.md))
- Note (2026-12-18): the builder this record describes (`navmesh_repair::build`) was removed from the code with its tests; nothing called it since ADR 0119, and it knew nothing of the water flag. The scan of places without paths still uses its ground rules (`stood_in`, `unpathed_ground`); see the book.
- Changes: the non-goal "Not a navmesh generator" in [Vision and non-goals](../product/vision.md) (which ruled out laying paths for a new building); [ADR 0058](0058-paths-repaired-on-the-ground-below.md) (the plugin of paths may carry triangles laid where no hidden or moved object stood)

## Context

Many mods place buildings, walls, fences, rocks and platforms without
changing the navigation mesh under them. The game's paths then run through
their walls, and their floors and decks have none: characters walk into
walls, stop in front of them, or never step onto what the mod built. The
user asked for Mod Mallet to build paths there, "good enough, not perfect",
so that it can simply be done.

Until now Mod Mallet laid new triangles only where its own decisions freed
ground (a hidden or moved object), at the seams of a graft, or one small
edit by hand. Paths for a new building were the Creation Kit's job.

Measured on the reference setup (2026-11-29): 1,186 places in 100 plugins
where a mod placed things in the way without any paths of its own there,
from 2 to 2,300 square metres (median 26). Of the 40 largest, 35 can be
built, each in 0.3 to 15 seconds; 7 of them cost a place reached today.

The Creation Kit lays paths from the Havok collision of what stands there,
with a walkable slope, a character's height and width, and a step. Recast
(the generator of Unreal, Unity and Godot) works the same way: a voxel
heightfield, walkable spans, erosion by the agent's radius, regions, and a
polygon mesh traced from them. A pure-Rust port exists (`rerecast` 0.3).
It builds a mesh of its own; it cannot keep the existing mesh's triangles
at their numbers or join their open edges, which every link, door and
search-grid entry of the game's meshes needs.

## Decision

1. **A new kind of repair, "Build paths", experimental and only on the
   user's click.** For one mod's things in one place (a cell outside, the
   cell inside), the triangles of the paths the game uses that they stand
   in are taken out, and new triangles are laid around them and onto what
   characters can walk on of them, joined to the paths around. It is kept
   as `pathbuild:<mod>|<place>` with the JSON of the build, built again
   when the patch is written, and carried in the patch's plugin of paths as
   every other repair is (copies of the meshes the game uses, triangles
   kept at their numbers, new ones after them, links on both sides). Never
   offered as safe in a list; never chosen by itself.
2. **The scan finds the places** and reports them per mod as the finding
   `navmeshes.objects-without-paths`: a mod's static, furniture, container,
   activator or static collection large enough to be in the way, in a cell
   that neither the mod nor a plugin built on it lays paths in, and not in
   a cell or worldspace the mod made itself. Its models are read with the
   scan's other models.
3. **Our own small heightfield, no dependency.** Columns of 32 units; the
   heights one can stand at are the land, the model parts facing up no
   steeper than 45 degrees, and the triangles taken out; a height counts
   where nothing hangs lower than a character's height over it and no steep
   part reaches into that space within 24 units. Columns join where they
   differ by no more than 40 units. New triangles go through the area's
   border and inner points and the open edges of the paths around (the
   constrained triangulation of ADR 0058), and the repair's own stitching
   writes them. Growth stops 512 units beyond the paths around and what is
   taken out.
4. **Checked and shown before it is kept**: how many triangles are taken
   out and laid, which places characters reach only with the new paths and
   which they no longer reach (ADR 0059), drawn over the place.

## Consequences

- The vision's non-goal shrinks: Mod Mallet may lay paths for a building a
  mod placed without any, as an experiment the user starts per place. A
  whole cell's paths, a new mesh where a cell has none, cover, ledges, jump
  links and the navigation info map stay out.
- The scan reads more cells and models (on the reference setup about 1,800
  cells and 5,500 objects' models).
- Paths follow the models people see, not the game's collision (ADR 0114's
  limit): a banner can stop them, an invisible wall does not.
- A place reached before only through the mod's things is no longer
  reached; the check names it and the user decides.
- Nothing of it is tried in the game yet.

## Alternatives considered

- **`rerecast` or the C++ Recast through bindings**: a mesh of its own,
  not joined to the game's by number; bindings would need unsafe code and
  a C++ build. A port of the ideas, small enough to read, fits better.
- **Only cut, never lay**: characters would walk around what the mod
  placed, but its decks and floors would stay without paths, and a large
  cut would leave holes the game's coarse triangles covered.
- **Lay over every walkable model part near the things**: tried; next to a
  mod's cliff it laid paths over a whole mountainside (8,900 triangles).
  Growth is now bounded.
