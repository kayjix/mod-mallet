# 0103 The magic wand decides what goes with a part, with no hidden radius

> **Archived.** This record is history: it says why something was decided
> on its date, not how the app works today, and parts of it may no longer
> hold. How it works now: [Working in the 3D views](../features/3d-interaction.md). Where the two differ, the book is right
> ([ADR 0108](0108-feature-books-describe-the-app.md)).

- Status: accepted
- Date: 2026-11-28
- Changes: [ADR 0055](0055-a-magic-wand-for-what-belongs-together.md)
  (every level takes what the levels below it take);
  [ADR 0094](0094-picking-several-objects-and-moving-them-together.md)
  (what goes along with a move is found where it stands now; a pick grows
  as models arrive); [ADR 0095](0095-signs-keys-a-ring-of-tools-and-edit-targets-in-3d.md)
  (the wand has no reach and the collisions' view no "Around" radius)

## Context

The user tested the build with ADR 0094 to 0102 on their real setup and
found four things that had worked before, or seemed to:

1. **The wand at its highest level took a handful of parts.** At Honningbrew
   Meadery, level 6 from JK's scaffold tower `WRScafGuardTowerLarge01`
   (136E05) took 6 parts, 2 of them ones the game relies on, so the card
   offered "Hide these 4". Pointing at a pip sometimes showed more, and
   the result seemed to depend on a radius.
2. **The "Around" slider** ("how far around the spot each mod's objects
   count") sat in the bar over the collisions' view, and in the ring of
   tools as a dial. The user thought the wand's levels had replaced it.
3. **"Hide its 0 objects within 40 m"** at a spot of the Whiterun stables
   where both mods have hundreds of objects.
4. **A moved gate stood at its old place while its markers stood at the
   new one.** The user had moved JK's gate in front of Whiterun twice.

Read from the real setup (read-only: the game, Vortex's staging folder,
`Plugins.txt`, `settings.json`) with a throwaway example of the engine
that wrote a place's objects and meshes as JSON, and a script that ran the
desktop's own `wandChain` on them:

1. The wand's algorithm had not changed since before ADR 0095. ADR 0095
   gave it a **reach** as its "strength", set with Shift and the mouse
   wheel while it is the active tool, the same in every view and shown
   nowhere in the bar. At a reach of 5 m, level 6 from 136E05 takes exactly
   the 6 parts of the screenshot; at full reach it takes 26. The same
   reach turned the tower bridge of JK's Sky Haven Temple (9DD) from 279
   parts at level 6 into 3. A pick was also made once, from the models
   read by then: a pick made while the place was still being read stayed
   small, while pointing at a pip later measured with more models.
   Separately, levels 4 and 5 did not take what levels 2 and 3 take: from
   JK's tower 136E09, level 2 took the three towers side by side (11
   parts) and level 4 only one (4 parts); from a flower on a wall, level 3
   took 2 flowers and levels 4 to 6 took 1.
2. The slider was never removed: it came with ADR 0055 and ADR 0095 added
   the dial.
3. The count was everything of the mod within the radius of the spot, in
   whatever place the view had read last. The view still showed
   Honningbrew Meadery, 17 km away, so nothing of either mod was near the
   spot. Read at the spot, the same rule counts 256 and 50 objects.
4. The decisions hold the gate's second move for the two `SoldierWallIdle`
   markers and two flowers only (4 m west, 11 m north, turned 10°); the
   wall pieces, banner and spikes carry a later move back near their place
   (about 1 m, turned 5° the other way, raised 50 cm). Every one of these
   14 objects is read where it stands without Mod Mallet's plugin of moves
   (ADR 0099) and drawn once with its decided move, models and markers
   alike. What went wrong was the second move: markers and fire have no
   model to pick, so they go along with what they stand in (ADR 0094),
   and that was measured at the place they stood before the first move,
   while the wall's box was measured where the first move put it. The
   markers were no longer "in" the wall and stayed behind.

## Decision

1. **The magic wand has no reach to set.** It always reaches as far as it
   can (about 30 m, as before ADR 0095); the ring offers its level only.
2. **Every level takes what the levels below it take.** A higher level
   never takes less: level 4 takes the parts beside and in a row as well
   as the structure.
3. **A pick grows as the place is read.** While models of the place still
   arrive, what is picked is made anew from the same clicks, at most every
   quarter of a second, so that it ends with what the wand takes from the
   whole place.
4. **The collisions' view has no "Around" radius**, neither in the bar nor
   in the ring. Each mod's column offers instead to hide its part **with
   what the magic wand above the view takes from it at its level**, and
   says which: "Hide it with the whole building: 14 objects". The level is
   the one shown over the view; all views share one level. With the wand
   off, the column says to raise it. While the view does not hold the
   spot's parts (it shows another place, or still reads this one), the
   column says to come close instead of counting nothing. Objects the game
   relies on are left out unless the engine says the game can do without
   them (ADR 0046), as before. What is hidden this way keeps its note
   "hidden with what stood around" the spot (ADR 0102).
5. **What goes along with a move is found where it stands now.** A marker,
   fire or smoke goes along with a picked object where its own decided
   move puts it inside that object's box as the object stands now. Marker
   icons are drawn with the moves the models are drawn with, the one being
   made included, so they never part while a move is made.

## Consequences

- Measured on the real setup, parts taken: with the 5 m reach the app had
  set, at full reach with the levels as they were (before ADR 0095), and
  now:

  | Picked | Level 4 | Level 5 | Level 6 |
  |---|---|---|---|
  | Honningbrew, tower 136E05 | 5 / 5 / 8 | 6 / 13 / 13 | 6 / 26 / 26 |
  | Honningbrew, tower 136E09 | 3 / 4 / 11 | 7 / 10 / 14 | 7 / 25 / 25 |
  | Whiterun gate, wall cap 14D3D | 2 / 6 / 6 | 2 / 12 / 12 | 6 / 28 / 28 |
  | Sky Haven Temple, tower bridge 9DD | 3 / 90 / 90 | 3 / 109 / 109 | 3 / 279 / 279 |

- "Hide it with …" at the spots of the screenshots, free + tied to the
  game, JK's Whiterun's Outskirts / Lux Via:

  | Spot | Before | Level 5 | Level 6 |
  |---|---|---|---|
  | Stables: WRWallCap01 / WRIntCHColCrossSupport512 | 10 m: 14 / 42 | 10+2 / 37 | 23+5 / 37 |
  | Stables: WRWallTotem01 / BYOHBYOHWRtowerRoofR01 | 40 m: 0 / 0 (view elsewhere) | 10+2 / 37 | 28+7 / 37 |
  | Honningbrew: XJKWOWRScafGuardTowerLarge01 / LuxVia_MainPlatformScaffoldLight | 40 m: 99 / 176 | 14 / 26 | 23+2 / 38 |

- The user's gate stays as the decisions hold it: the wall pieces near
  their old place, the markers and flowers 11 m north. Moving the gate
  again now takes the markers along from where they stand; to bring the
  markers back to the wall, pick them with the wall where they are now, or
  use "Back to where it was" on each.
- Hiding "around" a spot now depends on the level, which the user sets
  for picking as well. A mod's part that the wand takes little with (a
  lone fence piece) offers little; a radius took everything of the mod
  nearby, the neighbours' buildings included, which was rarely meant.
- The wand measures again while models arrive, a few times a second for
  a short while after a place is read. Growing a building takes 5 to 50 ms
  in Whiterun and at Sky Haven.

## Alternatives considered

- **Show the wand's reach in the bar.** The levels already decide by what a
  part is (ADR 0055); a reach cuts a building at a random wall, as the old
  radius did, and one more number in the bar is one more thing to forget
  it was set.
- **Keep the radius for "Hide its objects", fixed at 10 m.** It counts
  what stands near the spot, not what belongs to the part, and it needs
  the view to hold the spot's place, which it did not when the count said
  0.
- **Repair the user's gate by moving the markers back in the decisions.**
  A scan only reads and decisions are the user's; the view shows what was
  decided, and the next move of the gate now keeps them together.
