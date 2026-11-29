# 0104 One value per tool, the wheel in the ring, and every key in one list

> **Archived.** This record is history: it says why something was decided
> on its date, not how the app works today, and parts of it may no longer
> hold. How it works now: [Working in the 3D views](../features/3d-interaction.md). Where the two differ, the book is right
> ([ADR 0108](0108-feature-books-describe-the-app.md)).

- Status: accepted
- Date: 2026-11-28
- Changes: [ADR 0095](0095-signs-keys-a-ring-of-tools-and-edit-targets-in-3d.md)
  (the wheel with the modifier turns a tool's level, not its strength; the
  ring takes the wheel over a tool; the gestures are named in plain words;
  the move mode takes its keys alone; the keys of the spots and the window
  are bound in the settings); builds on
  [ADR 0103](0103-the-wand-decides-what-goes-with-a-part.md), which took the
  wand's reach away

## Context

The user tried the ring of tools of ADR 0095 on their setup. Opening it
with Space felt right; five things did not.

1. They wanted to point at a tool in the ring and turn the mouse wheel to
   change it there, without choosing it first and without leaving the ring.
2. Turning the wheel with Shift held over the view changed the magic
   wand's reach, its strength: the line over the view said "Reichweite:
   bis 10 m" where the user expected the wand's level, and the pips of the
   wand in the bar did not move, since they show the level. The user asked
   for one value per tool, shown alike in the bar, the ring and the line.
   Behind it, each view also kept its own step of the move mode, and the
   wand's level was kept by a store of its own. ADR 0103 has since taken
   the reach away: the wand's levels alone decide what goes with a part.
3. "Shift+drag" was not understood. Someone who installs mods but has
   never opened a modding tool does not know what a drag with a key held
   is.
4. In the move mode, the left and right arrows moved the objects and went
   to the previous or next spot of map collisions at the same time; with
   Alt held, they also went back a page. Both listened to the window, and
   the page did not know that a move mode was open.
5. Not every key of the window was in the settings: the arrows, N, the
   digits and V of map collisions, Alt+← and Alt+→, and the keys inside the
   ring were written into their pages, so the settings could neither
   change them nor show that they clash.

## Decision

**One value per tool.** A tool's value lives once, in a `SharedValue`
(`shared-value.ts`): the magic wand's level, the move mode's step and
turn. Every new value of a tool is kept the same way, not in a store of
its own. The bar, the ring, the move panel and the line over the view
read and set the same one, in every view while the window is open. A
value is said in one way wherever it shows (`dialLine` in `tool-dials.ts`):
"Stufe: 4 · Dieses Bauwerk: …" is the tooltip of the wand's fourth pip,
the wand's line in the middle of the ring and, after the tool's name, the
line over the view.

**The level is the main value.** Over a view, holding the modifier (Shift)
and moving the mouse up or down, or turning the wheel, changes the active
tool's level: the value the bar shows, so that its pips follow. The
second value, the strength (such as the turn of the move mode), is
changed in the ring. The magic wand has only its level (ADR 0103).

**The wheel in the ring.** While the ring is open, turning the wheel over a
tool changes that tool's level, one step per notch; with the modifier
held, its strength. Only while the pointer is on the tool: beside the
tools the wheel does nothing, and it never scrolls the page under the
ring. The middle of the ring names the tool, its values and how to change
them ("Mausrad hier: Stufe", "Umschalt halten + Mausrad hier:
Drehen um"). Notches quicker than a frame each count.

**Gestures in plain words.** No text says "Shift+drag" any more. The
settings and the ring say "hold Shift and move the mouse up or down" and
"hold Shift and turn the mouse wheel". The first three times a tool with a
level is chosen from the ring, the line over the view stays for five
seconds and says how to change it; the count is kept in the window's
storage.

**The move mode takes its keys alone.** While a move mode is open, its keys
are heard first (in the capture phase) and by nothing else, wherever the
focus is but in a field or the ring; and the keys of pages and of the
window do nothing (`pageKeyOf`), even those the move mode does not use.
After the move is done or left, the arrows go through the spots again.

**Every key in one list.** The keys are actions in four groups: moving
objects, every 3D view, map collisions (previous and next spot, next open
spot, keep both, hide the left or the right mod's part, markings, and fast
forward, which gets F), and the whole window (back and forward, Alt+← and
Alt+→). Each is rebindable in the settings, with a line saying when its
group works. A conflict is two actions on one key in groups that work at
the same time: the view, the spots and the window work together; the move
mode works alone and conflicts only within itself. Below the list, the
keys and gestures that stay as they are, listed in plain words: the mouse
in a 3D view, the keys inside the ring, the mouse's back and forward
buttons, Esc closing a picture, tip or menu, and Tab. The hint beside
"Stelle 3 von 17" is made from the bindings.

## Consequences

- The wand's pips, the ring and the line over the view always say the same
  level; a view opened later starts where the wand was last set.
- A tool's second value is no longer reached from the view, only from the
  ring; a tool that needs one names it there.
- Pages that add keys add them as actions with a group, so that the
  settings list them and find their conflicts; a key written into a page
  is a mistake.
- A key bound in two groups that work together still works for the first
  that hears it, as before; the settings mark both rows.
- The first-time line is per window storage, not per user profile.

## Alternatives considered

- **The wheel over the view keeps turning the strength.** It is what ADR
  0095 decided, and it is what confused the user: a change that the bar
  does not show reads as a change that did not happen.
- **Choosing a tool in the ring before its wheel works.** One more step,
  and the ring would close on the choice; turning the value of a tool
  pointed at keeps the ring open and the hand on the mouse.
- **Stopping the spot keys by checking where the focus is.** The page
  cannot tell whether a button outside the view belongs to a move; a move
  mode that says it is open is simpler and holds for every page.
