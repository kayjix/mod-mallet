# 0094 Picking several objects in 3D and moving them together

> **Archived.** This record is history: it says why something was decided
> on its date, not how the app works today, and parts of it may no longer
> hold. How it works now: [Working in the 3D views](../features/3d-interaction.md). Where the two differ, the book is right
> ([ADR 0108](0108-feature-books-describe-the-app.md)).

- Status: accepted; changed by [ADR 0096](0096-a-move-carries-its-paths.md): the move panel says what the move does to the paths; changed by [ADR 0103](0103-the-wand-decides-what-goes-with-a-part.md): what goes along is found where it stands now, and a pick grows as models arrive
- Date: 2026-11-27
- Changes: [ADR 0055](0055-a-magic-wand-for-what-belongs-together.md) (what
  the wand takes is a selection that Shift and Ctrl change);
  [ADR 0060](0060-objects-moved-a-little-through-a-plugin.md) (moving
  is a mode of the view for everything picked, the card's nudge pad goes
  into it)

## Context

The 3D views (the Map's relief, Map collisions and its step by step, the
passages, interiors) let the user hide or move the objects of colliding
mods. Moving worked one object at a time from the object's card, or for
exactly the set the magic wand took (ADR 0055) with a switch "move the
parts together". The wand does not always take exactly the right set:
parts of another mod never come along, and at a level that takes enough
it may take a little too much.

The user's reference case is the gate of Heljarchen, the farm Cutting
Room Floor restores in the Pale, next to JK's Nightgate Inn. JK's mod puts
a stone gate there: an arch with a mammoth skull on it, two stone columns,
two fire braziers that Lux Orbis' patch for the inn replaces, with fire
and smoke in them. One column and the arch stand inside Cutting Room
Floor's farmhouse and woodpile; in front of the gate stand Cutting Room
Floor's post lantern and hanging lantern, which Lux Orbis' patch for that
mod replaces. The user wants to move the gate as a whole so that the farm
fits. Measured on their setup (read-only): the wand at level 6 takes the
arch, the columns, the skull and both braziers, and also a dead shrub of
the game that JK's mod moved; the fire and smoke have no surfaces to draw,
so no click picks them, and a moved brazier would leave its fire burning
in the air.

## Decision

### One selection, the same in every view that shows objects

- What is picked in a 3D view is a list of objects, made from the clicks
  as the part lists make theirs (ADR 0080): a click picks an object with
  what the wand takes along; Ctrl+click (⌘ on a Mac) takes one object in
  or out; Shift+click adds another object with what the wand takes along.
  In a list Shift adds the rows between; objects in space have no order,
  so in 3D Shift adds the wand's take instead. A click on nothing picks
  nothing unless a key is held. Esc picks nothing.
- The clicks are kept, not only their result: when the wand's level
  changes, the selection is made anew from them, and what Ctrl took out or
  added stays out or in.
- The view tints everything picked in the brand's teal; what a level of
  the wand pointed at would take is still lit faintly. The bar over the
  view counts what is picked, with a way to pick nothing.
- The card shows the object clicked last while it is picked. Its actions
  for "the parts together" (hide, show again, move) act on the selection.
- The rules are pure and tested (`selection.ts`); one hook keeps the
  selection for every view (`useViewSelection` in `move-mode.tsx`), so
  the views share it rather than each copying it.

### A move mode for everything picked

- The shared bar has a tool "Move objects" / "Objekte bewegen" (ADR 0077),
  off while nothing is picked; the card's "Move…" starts the same mode,
  carrying the other side of the collision looked at to check against.
- In the mode, dragging a picked object moves the whole selection along
  the level ground at the height of its middle: the point under the
  pointer is found through the inverse of the view's matrix, so the
  selection follows the pointer exactly at any angle. Elsewhere the
  pointer still turns and pans the camera. The arrow keys move it away,
  towards, left and right as the camera looks (Shift: five steps), Page Up
  and Page Down up and down, Q and E turn it about the upright axis
  through its middle; the panel has the same as buttons, with the step
  sizes of ADR 0060.
- While the move is made the view draws it, and a panel in place of the
  card says in one line what it does (how many objects of which mods go
  how far which way and how far they turn), the offset in numbers, what
  the move touches afterwards by the models' boxes, and warnings: where
  characters walk on a picked object (the walkway check of ADR 0060), and
  where the game relies on one. An object the game cannot do without
  blocks recording until it is taken out with Ctrl+click.
- Undo goes back one step of the move being made; Cancel or Esc leaves it
  unrecorded; Done or Enter records it. The last recorded move can be
  undone once from the card, until something else is picked.
- What has nothing to draw and stands inside a picked object's box (or
  within about 90 cm of it), such as fire and smoke in a brazier or a
  marker where characters sit, goes along, and the summary says so.

### Recorded as one move per object, through the decisions

- A move is recorded through the decisions every page reads (ADR 0081):
  `Decisions.move` sets one move per object, the same `move:` choices a
  single move made before (ADR 0060), which go into the plugin of moves on
  the patch page unchanged. There is no second path for groups.
- Moving a part of a collision still open keeps both sides there, for
  every collision the moved objects are part of, not only the one looked
  at; the move is instead of hiding. A decision made before stays.

## Consequences

- The reference case: at Heljarchen, a click on JK's arch with the wand at
  level 6 and one Ctrl+click on the shrub pick the six parts of the gate;
  two more Ctrl+clicks add Cutting Room Floor's two lanterns. The four
  effects of the braziers go along. By the boxes, 4.8 m east clears the
  gate of the farmhouse and the woodpile; none of the eight objects
  carries a piece of the paths characters walk. Recording writes ten
  moves (twelve with the lanterns).
- Shift and Ctrl no longer turn the camera on a click without moving the
  pointer; dragging with them held still turns it, as does the right
  button.
- The view takes keys once clicked, or while nothing else has the focus;
  fields and buttons keep theirs.
- A move follows the level ground: on a slope the moved objects keep their
  height and may float or sink. Up and down are for that.
- Lights placed without a model are not read for the views, so they do
  not go along with a moved brazier or lantern and keep shining where it
  stood. The guided review's three-view stage shows no object cards and
  has no wand; it gets neither picking several objects nor the move mode.

## Alternatives considered

- A move mode with its own recording of a group (one offset for the group
  kept apart from the objects' moves). It would have needed its own way
  into the plugin and its own undo, and the patch page, the cards and the
  collisions' panels read moves per object.
- Snapping the drag to the land under each object. The views know the
  land only as a coarse relief (and not at all inside), and a gate whose
  parts stand on each other must keep their heights to each other.
- Shift+click adding a "range" as in lists, by distance from the first
  object. Nothing in 3D tells which objects lie "between" two others.
