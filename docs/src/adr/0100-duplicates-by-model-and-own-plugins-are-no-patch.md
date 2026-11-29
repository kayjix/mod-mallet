# 0100 Duplicates are found by their model, and Mod Mallet's own plugins are no patch

> **Archived.** This record is history: it says why something was decided
> on its date, not how the app works today, and parts of it may no longer
> hold. How it works now: [Map collisions](../features/map-collisions.md). Where the two differ, the book is right
> ([ADR 0108](0108-feature-books-describe-the-app.md)).

- Status: accepted
- Date: 2026-11-28
- Changes: [ADR 0023](0023-placed-objects-by-their-bounds.md) (what counts
  as built twice, and which plugins make a pair "known");
  [ADR 0072](0072-passages-where-two-mods-build-the-same.md) (twins of a
  passage are found by the same family of models)

## Context

On the real setup, Map collisions showed only four objects built twice,
while JK's Sky Haven Temple and JK's Skyrim place the same temple at the
same spot: stairs, platforms and walkways at distance 0, turned the same
way. Earlier scans of the same setup had found 79 of them. The rules had
not changed since 2026-11-17; the setup had. Two causes:

- **The user's own patch made the pair "known".** A pair of plugins is
  left out when a third plugin has both as masters: then a patch author
  has sorted them out. Mod Mallet's plugin of paths, `<patch> - Mod Mallet
  Paths.esp`, names every plugin whose navigation meshes it repairs as a
  master, among them both JK plugins. From the moment the user installed
  their patch, every collision between those two plugins vanished,
  including the ones the user had decided. The same happened to other
  pairs the plugins of paths and moves name (Haelga's Bunkhouse, Open
  Cities, Cutting Room Floor with JK's Skyrim or Nightgate Inn).
- **Only the same base record counted as built twice.** Mods that build
  the same thing often bring base objects of their own with names of their
  own (`XJKSkyHavenPuzzlePillarBase01`, `XJKingotSteelStatic`) for a model
  the other mod places too. Those were reported, if at all, as standing
  inside each other. On the other hand, the same base object turned a
  quarter or placed at a different size counted as built twice although
  it shows as two things.

Objects that the user's patch hides are not involved: the patch hides them
with Base Object Swapper while the game runs, the scan still reads them,
and a decided spot stays a spot, shown as decided.

## Decision

- Two solid objects of different plugins are **built twice** when their
  base objects are the same record **or show the same family of models**,
  they stand less than 32 units apart, each axis of one is turned less
  than 0.1 radians (about 6 degrees) from the same axis of the other, and
  their sizes differ by at most a tenth. Names are not compared.
- A **family of models** is the model's path in lower case, with
  backslashes, without a leading `meshes\` and `.nif`, and without an end
  that marks a snowy variant: `snow`, `_snow`, `heavysn`, `_heavysn`,
  `lightsn`, `_lightsn`. Passages (ADR 0072) count twins by the same
  family.
- Two different models nested in the same place stay **inside each other**
  or **touch**, as before.
- A third plugin that has both plugins of a pair as masters makes the pair
  known **unless it is one of Mod Mallet's own plugins** of moves or paths
  (`mallet_core::patch::is_own_plugin`). A plugin of moves that is itself
  the master of an object it moves still counts as building on it.

## Consequences

- On the user's setup: 4 → 142 objects built twice (137 of them JK's Sky
  Haven Temple with JK's Skyrim, 66 of the 142 only by model), 74 → 131
  inside each other, 644 → 1269 touching, 28 → 35 passages. The new spots
  were there all along and are now open for a decision; the 421 decisions
  already taken keep their spots.
- Two former duplicates are no longer ones: two Ratway doors of JK's Bee
  and Barb and JK's Elgrims Elixirs turned 93 degrees against each other
  (now touching), and two rugs of different size in the Bards College
  (now inside each other).
- Installing a patch no longer changes what the scan finds between the
  plugins it touches. A patch by someone else that names both plugins as
  masters still makes the pair known.
- A symmetric model turned by half a turn is not called built twice,
  although it may look the same. That case is rare and still shows as
  inside each other.

## Alternatives considered

- **Leaving the plugins of paths out of the load order the analysis sees.**
  They would also vanish from the other analyses, which report on them.
- **Matching by editor ID.** Two mods may give one model different names
  and two models the same name; the model is what the game shows.
