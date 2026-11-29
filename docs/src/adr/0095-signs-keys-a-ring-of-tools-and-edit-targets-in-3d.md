# 0095 Signs, keys, a ring of tools and edit targets in 3D

> **Archived.** This record is history: it says why something was decided
> on its date, not how the app works today, and parts of it may no longer
> hold. How it works now: [Working in the 3D views](../features/3d-interaction.md). Where the two differ, the book is right
> ([ADR 0108](0108-feature-books-describe-the-app.md)).

- Status: accepted; changed by [ADR 0096](0096-a-move-carries-its-paths.md): a sign for the paths a move carries along; changed by [ADR 0103](0103-the-wand-decides-what-goes-with-a-part.md): the wand has no reach and the collisions' view no "Around" radius; changed by [ADR 0104](0104-one-value-per-tool-and-every-key-in-one-list.md): the wheel with the modifier turns the level, the ring takes the wheel over a tool, the move mode takes its keys alone, every key in the settings; changed by [ADR 0106](0106-ways-characters-walk.md): the triangles show while clicks pick paths, the ways characters walk otherwise
- Date: 2026-11-28
- Changes: [ADR 0094](0094-picking-several-objects-and-moving-them-together.md)
  (the bar's and the move panel's words become signs with counts; the keys
  of the move mode are bound in the settings; Shift+drag no longer turns
  the camera); [ADR 0055](0055-a-magic-wand-for-what-belongs-together.md)
  (the magic wand has a reach as well as a level);
  [ADR 0077](0077-one-ui-kit-for-every-page.md) (the kit gains badges and
  switches that are one sign)

## Context

The user tried picking several objects and moving them together (ADR 0094)
on their setup and asked for four things.

1. Much less text while picking and moving. The bar over a 3D view had
   grown to three or four rows of chips with words ("Objekte bewegen",
   "Bäume zeigen", "Sitzen, Lehnen, Arbeiten", "Markierungen" with a
   legend), and the move panel to a sentence of what moves, a line of
   numbers, warnings and a hint, all above its buttons. When a move began,
   lines appeared above the arrows and the buttons jumped down; when one
   object was picked, a chip appeared in the bar and pushed the tools after
   it to the right. The user wants signs that carry a small count in their
   corner (a house and 3: three objects taken along; a road and 2: two
   paths changed), with the words in the tooltip, and controls that keep
   their place.
2. Moving with the keyboard: arrow keys, a small compass that shows north,
   a switch between moving along the view and moving by the compass, keys
   for the step size, for turning and for up and down, all of them
   rebindable in the settings, with conflicts shown and a way back.
3. "More like Blender": a key opens a ring of tools around the mouse; a
   held modifier with a drag up or down changes the tool's level (Shift
   and a drag set the magic wand's level), the wheel its strength; a short
   line says what the change did, for every tool there is or will be.
4. The coordinator of the sessions decided an edit target switch "Objects |
   Paths": on paths, clicks pick triangles or edges of the navigation mesh
   instead of objects, so that a click meant for a path never lands on an
   asset, and the bar and the ring show the tools of paths. The tools
   themselves (connect, block, fill, attach a door) are built apart, in the
   engine; the views need places they plug into.

Everything stays reachable by the mouse alone (ADR 0077's rule for every
page), and the window respects reduced motion.

## Decision

**Signs with counts.** The bar's tools are signs (`IconToggle`: on is
filled and underlined, so that it reads without colour), their names and
what they do in the tooltip and for screen readers. What is picked is a
badge (`IconBadge`: a sign with the count in its lower right corner) whose
place stays while nothing is picked. The move panel keeps its width and
puts its controls first: what moves as badges by kind (objects, doors,
lights, places to sit, lean, sleep or work, plants; effects and markers
going along with a "+"), then the arrows, up and down, turning and the
step sizes, then Undo, Cancel and Done, and only below them what changes
while moving: which way and how far, how high, how far turned, and
badges for what to mind (the game relies on it; what ties it to its place;
characters walk on it; what it still overlaps), each opening its words
below on a click. A badge's kind is told from the model's path and the
action places the engine found (`object-kinds.ts`); it counts, it decides
nothing. Other code adds badges to the move panel through
`MovePanelState.badges`.

**Keys.** Each key of the 3D views is an action with up to two chords
(`key-bindings.ts`): arrows and the number block move, Page Up/Down and
Num 9/3 go up and down, Q/E and Num 7/1 turn, − and + (also on the number
block) change the step, C switches the arrows between along the view and
by the compass, Ctrl+Z takes the last step back, Enter records, Esc leaves;
outside the move mode Esc picks nothing, G moves what is picked, Space
opens the ring of tools, P switches the edit target. Two held modifiers
scale a step (Shift five times bigger, Alt five times smaller), and one
holds the dials (Shift). A chord is read from the key's name (letters in
capitals, the number block by its code); Shift is left out of a sign that
is not a letter. The settings have a tab "Keys" listing every action with
its keys: a click waits for the new key (Esc keeps the old one), two
actions of the same group on one key are marked on both rows, each row and
the whole list go back to how they came. Only changes are kept, in the
window's storage. Actions of the move mode and of the view do not conflict
with each other: the move mode takes a key first.

**Compass.** Between the move panel's arrows a compass shows where north
is as the camera turns; a click on it (or C) switches the arrows and their
keys between along the view (up moves away from you) and by the compass
(up moves north). The choice is kept like the keys.

**Ring of tools and dials.** A view's tools are specs (`ViewToolSpec`): a
sign and a name, a switch, what choosing does, and up to two dials, a
level and a strength, each a list of values with a few words per value.
Space (or the button at the start of the bar, which shows the active
tool's sign) opens a ring of them around the mouse: pointing towards one
and letting go of the key chooses it, as do a click and its number; Esc or
a click beside it closes it. A chosen tool with dials becomes the active
tool; holding the modifier and dragging up or down changes its level, the
wheel with the modifier its strength (the level where it has none), a step
per 28 pixels or per notch. A line over the foot of the view says for 1.6
seconds what changed ("Zauberstab · Stufe: 4 · Dieses Bauwerk"). The
tools: the magic wand (level; reach 5, 10, 20 or 30 m), moving (step;
turn), hiding or showing what is picked, the radius around a spot (level),
the paths overlay (opacity), markings, trees and places to sit, lean or
work. Pages add their own tools to the views they show through
`ExtraViewTools`. Shift+drag changes the active tool's level instead of
turning the camera; the right button and Ctrl+drag turn it as before, and
a Shift+click without a drag still adds to what is picked.

**Edit targets.** "Objects | Paths" in the bar (or P) says what clicks
pick, the same in every view while the window is open, objects at first;
paths only where the page shows paths. On paths a click casts a ray
through the view's matrix into the navigation meshes the paths overlay
reads (`path-picking.ts`) and picks the nearest triangle, or its edge where
the click lands within 6 pixels of one (never more than a twentieth of the
triangle, so that small triangles far away are picked whole); never an
object. Shift adds, Ctrl takes in or out, Esc picks nothing, as with
objects. The same edge picked from either of its triangles is one piece.
Picked triangles are drawn yellow, picked edges as lines with dots at
their ends, the one under the pointer faintly white, on top of the paths.
Switching to paths shows the paths and leaves the move mode; the bar shows
how many triangles and edges are picked and the tools of paths in place of
the wand and the move mode, the ring shows them in place of the tools of
objects.

**A registry of tools.** Other code adds tools to an edit target with
`registerViewTool` (`tool-registry.ts`): an id, a sign and words, when it
can work on what is picked (true, or why not), what it does with the
pieces picked, the paths and the place, and optional dials. Registering an
id again replaces the tool. The places of connect, block, fill and attach
a door are registered greyed out ("not built yet") until their tools
register themselves under the same ids (`paths.connect`, `paths.block`,
`paths.fill`, `paths.door`).

## Consequences

- The bar fits in one row in most views, and nothing in it or in the move
  panel moves when something is picked or moved. The words are a pointer
  away; a user who reads them once learns the signs.
- Every key can be changed, so a keyboard without a number block or a
  layout where Q and E sit elsewhere still works. Keys are kept per window
  storage, not per game or per user profile.
- Shift+drag means something new; someone used to turning the camera with
  it turns it with the right button or Ctrl+drag.
- The wand's level and reach and the active tool are the same in every
  view while the window is open; the edit target too, and it starts on
  objects at the next start.
- Picking pieces of path reads the whole area's meshes on each pointer
  move while on paths; a few ten thousand triangles stay fast enough, more
  would want a grid.
- Step by step's three views (CompareStage3D) keep their own clicks: they
  show the shared switches as signs but have no ring, no dials and no edit
  target yet.
- The tools of paths have places but no work until the engine's tools
  register; until then the bar and the ring show them greyed out with why.

## Alternatives considered

- **Keeping the words and shortening them.** Still a line per tool, and
  still lines appearing above the controls; the user asked for signs.
- **Alt or Ctrl for the dials.** Alt+drag is free, but the user named
  Shift, and Shift+click already adds to what is picked, so a held Shift
  reads as "more of this tool". Ctrl+click takes one object in or out and
  Ctrl+drag turns the camera; the modifier is rebindable.
- **The ring on the right button.** A click of the right button picks
  nothing and a drag turns the camera; making a click open the ring would
  have taken the one way left to turn the camera on a touchpad. The ring
  has its own key and a button in the bar instead.
- **Picking edges by a share of the triangle alone.** Tried first: three
  edges each taking a fifth of the triangle took most of it, and nearly
  every click on a small triangle picked an edge. Pixels on the screen,
  capped by a small share, keep the middle of a triangle for the triangle.
