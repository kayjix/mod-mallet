# 0101 No level of detail where a place is drawn whole

> **Archived.** This record is history: it says why something was decided
> on its date, not how the app works today, and parts of it may no longer
> hold. How it works now: [Map and the world in 3D](../features/map-and-world-view.md). Where the two differ, the book is right
> ([ADR 0108](0108-feature-books-describe-the-app.md)).

- Status: accepted
- Date: 2026-11-28
- Changes: ADR 0074 (where the level of detail makes room for the real objects)

## Context

ADR 0074 leaves a reduced object of the level of detail out only where a
real object stands under it, up to 2.3 m above it. On the user's setup
that left reduced roofs floating up close: at Heljarchen and JK's
Nightgate Inn the level of detail was made for other buildings than the
ones the mods now place there, so its roofs stood where nothing real
stands, and could not be picked. Reduced parts reaching more than 2.3 m
above a real roof shone through it too.

The game draws no reduced objects at all in the cells it has loaded.
ADR 0074 shied away from cutting whole areas because cutting whole
*blocks* of level of detail had torn holes: a block reaches far beyond
the place read up close, and towns in worlds of their own vanished. The
place up close, though, is read whole: every object of the world and of
the cities on its land within a square around the point (ADR 0038). The
map never shows a city world on its own; cities are drawn on their
host's map.

## Decision

1. **Where the place is read, the real objects alone are drawn.** Once
   every model of the place up close has arrived, no reduced object is
   drawn inside the square whose objects were read.
2. **Until then, ADR 0074's rule holds**: reduced objects give way one
   real object at a time, so that nothing goes bare while models arrive.
3. Outside the square the level of detail stays as before; its land is
   not affected (ADR 0041).

## Consequences

- Up close the view matches the game in loaded cells: no reduced roofs
  over nothing, none shining through real ones.
- A reduced object that half reaches into the square is cut at its edge.
- Where a model of the place cannot be found, nothing is drawn in its
  stead; the game would not draw a reduced one there either.
- Trees switched off with "Show trees" are not replaced by reduced ones
  inside the square.

## Alternatives considered

- **Keep ADR 0074 and raise its height allowance**: still leaves reduced
  buildings where the real ones were changed or moved by mods.
- **Cut whole blocks of level of detail**: tears holes outside the place
  read, as ADR 0074 found.
