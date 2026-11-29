# 0099 What a place up close leaves out

> **Archived.** This record is history: it says why something was decided
> on its date, not how the app works today, and parts of it may no longer
> hold. How it works now: [Map and the world in 3D](../features/map-and-world-view.md). Where the two differ, the book is right
> ([ADR 0108](0108-feature-books-describe-the-app.md)).

- Status: accepted
- Date: 2026-11-28
- Changes: ADR 0038 (which placed objects are drawn), ADR 0060 (where moved objects are drawn from)

## Context

The 3D views draw every object placed around a point in the version the
game uses (ADR 0038). On a real setup they showed things that stand
nowhere in the game: candles, goblets and a bird's nest hanging in the air
at Heljarchen Hall, the walls of a stable that was never built, and the gate
of JK's Nightgate Inn turned twice as far and moved twice as far as the user
had moved it.

Two rules of the game were missing:

- **Enable parents.** Many objects carry no "initially disabled" flag of
  their own but are switched on and off with another object, their enable
  parent (`XESP`): the stages of a Hearthfire house, a farm a quest
  restores, a ruin that is shown until then (switched the opposite way).
  Where the parent starts switched off, the game starts without them.
- **Mod Mallet's own moves.** Once the plugin of moves is installed, it is
  the version the game uses, so the reader returned objects already moved.
  The views then applied the move from the decisions on top (ADR 0060).

## Decision

- A place up close, outside or inside, leaves out every object the game
  starts with switched off: by its own flag, or because its chain of enable
  parents says so, honouring "opposite of parent". A parent that was not
  read (it stands in a cell that is not read, or is a character) counts as
  switched on, as does a chain that comes back to itself; such objects are
  drawn as before.
- What is placed is read without Mod Mallet's own plugins of moves. Each
  move is drawn from the decisions, once, where the object stands without
  it; that is where the plugin of moves puts it as long as it is up to date.

## Consequences

- The views show a place as a new game starts. What a quest or the player
  switches on later (a house built, a farm restored) is not drawn, as
  objects with their own "initially disabled" flag were not before.
- Parents in other cells than those read are not followed, so a few
  objects switched off from far away are still drawn.
- A move undone in the decisions shows the object back in place even while
  an older plugin of moves still moves it in the game; the plugin page
  already says when that plugin is out of date.

## Alternatives considered

- **Draw switched-off objects apart, as ghosts.** Most of them are clutter
  of states the player may never reach; drawn, they hide what is there and
  look like the errors this record fixes. Left for a later view of a place's
  states, if anyone needs it.
- **Keep reading the plugin of moves and stop applying decided moves the
  plugin already holds.** That needs the views to know which moves the
  installed plugin carries, and goes wrong the moment the two differ.
