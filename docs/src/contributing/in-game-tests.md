# Tests in the game

What the tests and the scan cannot show, only a walk in the game can: whether
a written path lets a guard through, whether a boat floats where it should.
The app keeps a fixed list of places for this in its *Check in the game*
list, as the optional group *Test places*, below the places the patch itself
changed. This page is the same list with what to look for. See
[Decisions, patches and the plugins Mod Mallet writes](../features/patches-and-written-plugins.md)
for the list itself.

## How to do it

1. Write the patch and install it (or let the one-click run do so), start the
   game and load a save.
2. Open the console with the `~` key. In the app, press *Copy* beside a place
   and paste the command into the console. A command that takes you to the
   wrong place or that the console does not know is worth a note: the names
   come from the game's data and have not all been tried.
3. Look as described. Press *Fine* or *Not fine* in the app, with a note if you
   like (what you saw, where). The result is kept in the patch.

A place marked *Not fine* is an open item: the overview's *What waits for you*
shows how many places were not fine and leads to the list, the place's file,
its spot or card on Map collisions and the repair on the Paths page carry a
mark with the day and your note. Marking it *Fine* later, *Look again*, or
taking the patch's changes back there ends it.

## The places

### Harbour and walking paths (version 0.9.0)

| Place | Console | What to look for |
| --- | --- | --- |
| Solitude harbour, by the East Empire Company warehouse | `cow Tamriel -16 22` | Walk from the pier onto the boat and along the quay to the warehouse. Ship and crates stand in one piece, nothing flickers, you can walk where pier and boat meet. |
| Rift Retreat | `cow Tamriel 19 -18` | Walk around the tower and through its door. Watch someone walk to the tower: they reach the door and do not stop at the wall. |
| Windhelm, the palace | `coc WindhelmPalaceOfTheKings` | Go to the palace gate and watch a guard path through it. The doors open once and the guard does not stick in the gateway. |

### Also worth a look

| Place | Console | What to look for |
| --- | --- | --- |
| Raven Rock | `cow DLC2SolstheimWorld 5 8` | Walk through the town to its gate. People and guards cross without stopping, doors lead where they should. |
| Honningbrew Meadery | `coc HonningbrewMeadery` | Step in and look around. Furniture and barrels stand clear of each other and someone can walk between them. |

The list is in `apps/desktop/src/game-check-tests.ts`, its texts in
`game-check-tests-texts.ts`. Add a place there, with a name and a thing to
look for in every language, and here.

## What the patch changed

Beside the fixed places, the list has a row for every place the patch itself
hides, moves, brings back or repairs, with the same buttons. Those are the
places to walk first.

For each such row the app names what the patch did there (hid, moved, brought
back, repaired) and, under the small (i), what to expect before and after.
Walk these in this order: first the places marked *not fine* before, then the
repairs on Paths (stand at the repaired door and watch someone walk to it),
then hidden and moved things (the object is gone or stands where the patch
put it, and nothing floats).

## What has been checked

The names `HonningbrewMeadery`, `DLC2SolstheimWorld` and
`WindhelmPalaceOfTheKings` exist in the game's data. Whether the console
accepts the coordinates of the three outdoor places was not tried; Windhelm's
palace is an interior and is reached with `coc`. If a command does nothing,
note it on the place and use `coc` with the nearest town's name instead.
