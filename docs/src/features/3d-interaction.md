# Working in the 3D views

Scope: The shared toolbar, signs with counts, the magic wand and its levels, picking and multi-select, the move mode, keys and their settings, the ring of tools, edit targets, the object card, and places where characters do something.

Decisions this book replaces as the place to read: [0055](../adr/0055-a-magic-wand-for-what-belongs-together.md), [0069](../adr/0069-places-where-characters-do-something.md), [0094](../adr/0094-picking-several-objects-and-moving-them-together.md), [0095](../adr/0095-signs-keys-a-ring-of-tools-and-edit-targets-in-3d.md), [0103](../adr/0103-the-wand-decides-what-goes-with-a-part.md), [0104](../adr/0104-one-value-per-tool-and-every-key-in-one-list.md), [0105](../adr/0105-a-small-object-card.md).

Related books: [Map and the world in 3D](map-and-world-view.md) (how a place is read and drawn), [Map collisions](map-collisions.md) (spots, passages, why an object is hidden), [Paths characters walk](paths.md) (the paths overlay and the path tools), [Decisions, patches and the plugins Mod Mallet writes](patches-and-written-plugins.md) (what hiding and moving turn into).

## What it is for

Where two mods build over each other, the user decides in a 3D view of the
place: they pick what belongs together, hide it, or move it a little so that
both fit. A mod's structure is many placed objects (a gate is an arch, two
columns, braziers and the fire in them), so picking has to take what belongs
together without taking the neighbour's house, and moving has to keep the
parts together. Everything works with the mouse alone; keys make it faster
and can all be changed.

## How it works now

### Which views have what

| View | Where | Toolbar | Wand, picking, move mode, ring | Edit target | Object card |
|---|---|---|---|---|---|
| `MapView3D.tsx` | Map page's relief, Map collisions outside, Paths page | full | yes | where the page shows paths | yes |
| `InteriorView.tsx` | Map collisions inside, Paths page | full | yes | where the page shows paths | yes |
| `CompareStage3D.tsx` | Step by step's three views | wand, picked badge, trees, places, markings, the page's tools, camera | wand and picking (no move mode, no ring) | no | a short one: head, *Versions of its mesh and textures*, hide or show the pick |

In Step by step's views a click picks like everywhere (Shift and Ctrl add
or take out, the wand widens the pick) and opens the object's card with
*Versions of its mesh and textures*; *Hide* or *Show again* on the card applies to
the whole pick at once (see [Step by step](step-by-step.md)).

### The toolbar

The bar over a view (`ViewToolbar` in `wand.tsx`) holds signs (`IconToggle`:
on is filled and underlined), their names and what they do in the tooltip and
for screen readers. Left to right in `MapView3D` and `InteriorView`:

1. **The ring button**, showing the active tool's sign ("Tools (Space)").
2. **Objects | Paths**, only where the page shows paths.
3. With objects: **the magic wand** (a sign and six pips), **Move objects**
   (off while nothing is picked) and **the picked badge** (`IconBadge`: a
   sign with the count in its corner and ✕ "Pick nothing (Esc)"). The badge
   keeps its place while empty. With paths: the picked triangles and edges
   and one button per path tool instead.
4. The page's own tools, such as *Paths* (the overlay; with it on, the menu of the nets, see [Paths](paths.md)). On Map collisions a passage has no tool
   here: pointing at a choice in its decision bar shows the place exactly as
   keeping that choice would leave it (the decision's own rule,
   `keptVersion`), what the game relies on of the other side included.
5. **Trees** (off at first: models in tree, plant, flora and grass folders
   are left out), **Names (T)** (three states, places only at first:
   *off* draws no text and names what the pointer is on in a tooltip,
   *places* writes the names of places, *everything* adds those of the
   marked objects; in the 3D relief, in places up close, the interior view
   and the comparison stage (which have no places and go from off to
   everything), kept in the window's storage as `mallet.names`, its key `view.names` can be set like the
   others; ADR 0121), **places to sit, lean, work** (on at first) and
   **Markings** (on at first; off shows the place as the game would,
   nothing tinted and what the patch hides left out, with a legend on
   hover; its tooltip names its key on Map collisions as bound now). These
   switches are kept in the window's storage and are the same in every
   view.
6. **The camera**: closer, farther, from above, show all, and **Fly freely (L)**, a switch (see *Free flight* below).

In `MapView3D` the trees, places and the picking tools show only while the
view draws the objects near the place.

### Tools each view keeps (2026-12-20, package G1)

A bar loses a tool when a page adds its own copy of it, moves it into a menu
or drops it while rearranging; the user then sees the view get poorer
without a word. So the tools of each bar are a pure function of the view's
state (`bar-tools.ts`: `reliefBarTools`, `compareBarTools`, `pathsPageTools`), the
views draw their bars from that list, and `test/bar-tools.test.ts` asserts
the list of each view. A tool is removed or doubled only by changing the
function, the test and this table together.

**The rules.**

- **T1** Every bar draws exactly the tools of its list, each once, in its order.
- **T2** The height cut has a button of its own in the bar of every view that
  has something to cut: the map relief and the room (the compare stage and
  the collisions stage over it have none, by design). Where the map has no
  paths with heights the button stays, switched off, its tooltip saying so. A page never takes it into a menu (the menu of the nets
  holds the nets and what a repair takes out, nothing else).
- **T3** One switch for the places where characters sit, lean, sleep or
  work, in every bar (`ActionsTool`, one sign, one tooltip). It governs the
  icons over the objects and the marks of the paths mode alike. A page adds
  no second one.
- **T4** The floor switch (down, up, all floors) is in the bar of every room
  with two or more floors, whatever net, display mode or edit target is on.
  The floors are counted from every net of the place together (the
  game's, the mods', the repair's, a repair's taken-out triangles, the pieces
  being edited), never from the one net a display leaves, and where the place
  shows fewer than two floors from the heights the objects stand at
  (`floorsOfPlace`, a stricter share, as ceilings and chandeliers hang among
  them): a repair net on one floor below a room whose objects stand on two
  still has the switch.
- **T5** Wand and picked badge belong to the objects target, the path tools to
  the paths target, never both.
- **T6** The ring button is first and the markings are last.

**The table.** `ring` is the ring button, `target` the Objects | Paths switch,
`wand` the magic wand, `pick` the picked badge and move button, `paths` the path
tools, `floors` the floor switch, `page` what the page adds, `cut` the height cut,
`trees`, `names`, `sit` the one switch of T3, `marks` the markings.

| View | Tools, in order | When |
|---|---|---|
| Map 3D relief (Map page) | ring, wand, pick, page (*Paths* mode), cut, trees, names, sit, marks | trees, pick and sit only while the objects near are drawn; the cut always, switched off where no paths with heights are drawn (it cuts only them outside) |
| Paths outside (`MapView3D`) | ring, target, wand, pick (objects) or paths (paths), page (*Paths* mode, with it on the menu of the nets), cut, trees, names, sit, marks | target where the page shows paths; the cut always, switched off until the paths have heights |
| Room view (`InteriorView`, Map page, place file) | ring, wand, pick, cut, trees, names, sit, marks | the cut always; floors never in a room with one floor |
| Paths in a room | ring, target, wand, pick or paths, **floors**, page (*Paths* mode and menu of the nets), cut, trees, names, sit, marks | floors in a room with two or more floors, in every mode |
| Map collisions stage (`collisions-stage.tsx` over either view) | the view's list above, with the page's pin and undo as `page` | as for the view it stands over |
| Compare stage (`CompareStage3D`) | wand, pick, trees, names, sit, marks, page | no ring, no cut, no floors, no edit target |

The tests: `T1 map 3D relief`, `T1 room view`, `T1 Paths outside`, `T1 Paths in a
room`, `T1 Map collisions stage`, `T1 Compare stage`, `T2`, `T3`, `T4`, `T5`, `T6`;
the floors' own rules are tested in `test/floors.test.ts` (`T4 …`).

### The height cut and the height band

In the interior view (Map collisions, the Paths page and the other pages
that show a room) a switch in the bar, a pair of scissors ("Cut away from
above, and show paths only between two heights"), cuts away everything above
a chosen height like a section view, so that a roof or a floor stacked above
does not hide the room below. It is off at first and kept per kind of view
(`mallet.heightCut.interior`). The rules are in `height-cut.ts`, the switch and
the slider in `height-cut-controls.tsx`.

**Faded instead of cut** (2026-12-20). In a room the objects above the line are not cut away at first but faded: the higher above the line, the fewer of their pixels are drawn (an ordered dither, no sorting, from whole to 15 % over 3 m, `FADE_RAMP`, `FADE_LEAST`) and what is left is tinted light, so that the paths below stay readable and the room is still there. A small button (a ghost) at the top of the slider switches to cutting away, kept as `mallet.heightFade.interior`. Picking ignores what is above the line in both ways, so a click reaches what is below. With *All floors* on, the paths of the floor looked at are drawn whole and those of the others dimmed (`PathsLayer.setFocus`).

**The band** (2026-12-19). The same control has a second end: a lower one,
below which the paths are left out, so that a net buried deep under what is
looked at (the nets under the Solitude harbour) vanishes from the view. The
slider has two thumbs (each a `role="slider"` of its own, inside
`.height-cut-track`): the top one is the cut, the bottom one the lower end; at
the bottom the lower end is off. A press on the track takes the end nearer to
it, a drag moves it, and arrows, Page up and down, Home, End and the wheel
move the one focused or, for the wheel, the one nearer to the pointer, a metre
a step. The ends keep half a metre apart, so the upper end cannot go
below half a metre either, with the lower end off (End on it stops there,
not at the bottom); the lower end's own End takes it off. Both ends act on the paths layer's
slice (`PathsLayer.setSlice`, a fragment outside it is discarded, also for the
marks), together with the floor shown in an interior; only the upper end also
cuts objects, and only in rooms. A double-click sets the level as before, 2.5
metres above the point, and where the lower end is on, also a metre below it
(`pickBand`); with the lower end off a pick leaves it off. In the open world the
same switch (scissors, "Show paths only between two heights", kept as
`mallet.heightCut.exterior`) stands in the bar of `MapView3D` wherever paths are
drawn (on the Paths page too: the cut is the view's own button, never in the panel of the nets, rule T2); there the slider spans the heights of the paths drawn (the land would
make it too coarse for a harbour), both ends act on the paths only, it starts
open at both ends, and a double-click sets the level over the ground under the
pointer (the ray met with the relief or the fine land, `hitAlongRay`). The slider
stands over the page's legend and the controls at the foot, which keep out of
its way while it shows.

- The cut is made in the shaders of `AreaLayer` (`setCut`: a fragment above
  the height is discarded, in the picture and in the picking pass), not by
  hiding objects: a tall object that spans several floors is cut, not
  removed, and its cut faces stay open. The paths layer takes the cut as the
  upper end of its slice, so paths above it go too, next to the floor
  control. The places where characters do something and the names above the
  cut are left out.
- With the switch on, a slim vertical slider stands along the right edge of
  the view (no panel, nothing scrolls). Its bottom is the lowest point of
  what is drawn, its top the highest (`AreaLayer.heightRange`: the box of
  each model as placed, and the spot of each object whose model has not
  arrived); it shows the cut in metres above the lowest point (a metre is
  70 game units) and starts one metre below the top. Up and down arrows
  move it by a metre, with Shift by five, Page up and down by five, Home is
  the top and End the bottom; the wheel over the slider steps too, and a drag
  sets it to whole metres.
- A double-click on something in the view sets the cut 2.5 metres above the
  point clicked (the picking pass also writes the height of each point, so
  `AreaLayer.pickAt` can say where), so that the floor clicked and what
  stands on it stay. The first click of it picks as always.
- A click or hover never picks an object above the cut: the picking pass
  discards what the picture discards. In the edit target *Paths*, `pickPiece`
  skips a triangle whose point met lies above the cut. The picking pass writes
  its second picture of heights only for a double-click, not for hovering.
  The slider's keys stay its own in move mode (the view's key handler leaves
  `.height-cut-track` alone).
- In the open world there is no cut of objects, only the band of paths.

### Free flight (2026-12-19)

The camera of the relief and of the rooms turns round a point and zooms; free
flight lets it go anywhere, to look at what is hidden, buried or under water
(the sea floor round Castle Volkihar). A switch in the camera's group of the
bar (the plane) or **L** (`view.fly`) turns it on; the same again or Esc turns
it off.

- **Moving**: W, A, S, D fly forward, left, back, right (forward goes the way
  the camera looks, sideways stays level), E and Space go straight up, Q and
  Ctrl straight down (Ctrl is a key of the flight here, not a modifier). Shift
  flies four times as fast (the modifier `fly.fast`). The keys are a group of
  their own, **Free flight** (`fly.*`), that works alone while the flight is on,
  as the move mode's keys do: W does not switch the paths, Space does not open
  the ring (the bar's button still does), and the group conflicts with none of
  the others (`together`, `alone`). Keys are heard for the view that is hovered or
  holds the focus and never from a field; a key held is tracked by its key
  alone, so Ctrl or Shift held does not change which way W flies.
- **Looking**: with a button held, the mouse looks round (to the right turns
  right, down looks down), not turning or sliding as it does outside the flight.
  A click without moving still picks, as everywhere. The look stops short of
  straight up and down.
- **Speed**: the mouse wheel sets it (a notch is a quarter faster or slower,
  a thousand times either way round where it started). It starts at 0.4 of the
  orbit's distance a second, and the clip planes follow it (`flightScale`), so
  flying slowly does not cut off what is near, nor flying fast lose the far.
- **Leaving** turns the view back to orbiting round the point in front of the
  camera: where the line of sight first crosses the ground (`reachAhead`: the
  fine land where it is read, else the relief; from under the ground, the way up
  to the surface), else a speed's distance ahead. The flight keeps the view's
  own camera up to date as an orbit round that point every frame, so everything
  that reads the camera (picking, the objects asked for near the point, the
  pins' size) goes on as before. Anything that moves the camera by itself (the
  zoom buttons, from above, show all, a flight to a picked place) ends the
  flight first; so does the move mode, which also takes the keys. The rules
  (the stand-in between the two cameras, looking, moving, the wheel, the point
  in front) are in `fly-camera.ts`, the keys and the loop in `flight.tsx`.
- Both views have it (`MapView3D`, `InteriorView`); the model viewer's stage
  (`Viewer3D.tsx`) turns one thing round a point and has no flight.

### Below the water and the ground (2026-12-19)

The orbiting camera may now go below the horizon (the relief's lowest pitch was
0.2 above it, the rooms' 0.3 below; both are now −1.4), and the flight goes
anywhere, so the sea floor and what lies under the land can be looked at. What is
seen from below must not shut the view:

- The sheet of land and water is drawn in two passes (`ground-sides.ts`). The
  main pass draws what is seen from above only (the shaders discard the
  underside; `gl_FrontFacing` for the relief's mesh and the fine land, whose
  triangles are wound upwards, and the normal against the camera for the game's
  level of detail blocks, which have no winding to rely on). When the camera is
  below the land or water where it stands, a second pass draws the undersides
  faintly over the rest, blended, without writing depth: water at 28 %, land at
  16 %. Objects, paths and the pins are drawn as always and show through.
- The base's walls, the objects of the level of detail and every layer of
  objects are not part of it. The interiors have no land or water.

### The magic wand

The wand (`wand.tsx`, rules in `wand-chain.ts`, geometry in `boxes.ts`, all
pure and tested in `test/wand-chain.test.ts`) decides what goes with a
picked part. Its level is one shared value (`wandLevel`, a `SharedValue`)
for every view, the bar, the ring and the line over the view; it starts at
0 when the window opens and is not kept beyond.

| Level | Name in the window | Takes |
|---|---|---|
| 0 | Off: the object alone | the object |
| 1 | With what lies on it | its contents: decor of the mod touching its surfaces, and parts whose middle lies inside its surfaces |
| 2 | The same ones right beside it | the same model, boxes within 14 units (about 20 cm), link by link |
| 3 | Its kind in a row | the same family of models (file name without the variant's number: `Shelf01`, `Shelf02`), gaps up to 140 units (about 2 m) |
| 4 | This structure | parts of the same set of models (the model's folder) built together with it |
| 5 | The whole building | parts of any set built together with it |
| 6 | Everything joined to it | parts of the same sort (built, clutter or nature) touching within 14 units, none more than 4 times as long as the picked one (512 units, about 7 m, always allowed) |

- **Every level takes what the levels below it take**, with the contents
  of what it took.
- **Only the same mod's parts are links**: the plugin that placed a part,
  or, for an object of the game, the plugin whose version wins. Parts whose
  winning version is that mod's count as contents only.
- **Sorts of parts**: *nature* (folders such as landscape, trees, plants,
  rocks, effects, lights, sky, water, actors), *clutter* (a `clutter`
  folder, or a longest side under 24 units, about 35 cm), else *built*.
  Decor is clutter or small plants, never trees.
- **Surfaces, not boxes.** When a model is read, its box is cut into 6 × 6 ×
  6 cells and the cells its triangles pass through are noted; a hollow
  house does not hold what stands in its empty middle.
- **Built together** (levels 4 and 5): a quarter of one part lies in the
  other's surfaces, or one rests on the other (its lowest points on the
  other's top, its middle at least a quarter of the other's height higher).
  A part beside another at the same height is not built together with it;
  neither is a part on something at least 490 units long and 8 times
  longer (the ground under it). The boxes must come within 16 units.
- **A building ends where it hangs on the rest by little**: the wand takes
  the part with the largest share of its links into what it has, one after
  another; once at most a tenth of the links of what it took lead out, it
  goes on only while the next part ties it more loosely still and has more
  than half its links into it (exactly half if it stands on what is taken).
- **Limits**: parts whose middle is at most 2,048 units (about 30 m) from
  the picked one, and 300 parts per chain or building. There is no reach to
  set. Only parts whose models are read count.
- **Preview**: pointing at a pip lights what that level would take from the
  object on the card, and a line under the pips counts it and how many are
  hidden. Nothing is picked until a pip is clicked.
- **A pick grows as the place is read**: while models arrive, what is
  picked is made anew from the same clicks, at most every 250 ms.
- **Back to the game's version** (ADR 0117): while the card's panel for
  putting an object of the game back is open, the wand picks by structure
  (`setRestoreWand`, `restoreChain` in `wand-chain.ts`), through the parts
  of the mod that changed the object only: 1 the object; 2 with what of
  that mod stands on it, is set into it a quarter or more, or lies inside
  it, link by link (a cabinet in a tower, the plates on the cabinet); 3 with
  that mod's other parts built together with those (see the building
  levels above), and what stands on them. A neighbour that only stands
  beside it stays. Shift and Ctrl clicks take members in and out as usual.
  The wand's level is set to 2 when the panel opens and back when it
  closes.

### Picking several objects

What is picked is one list of objects (`selection.ts`, kept by
`useViewSelection` in `move-mode.tsx`), the same rules in every view:

- a click picks an object with what the wand takes along;
- Shift+click adds another object with what the wand takes along;
- Ctrl+click (⌘ on a Mac) takes one object in or out, alone;
- a click on nothing picks nothing, unless Shift or Ctrl is held; Esc picks
  nothing; a click on a sign of a place where characters do something picks
  that place.
- The clicks are kept, not their result: when the wand's level changes, the
  selection is made anew and what Ctrl took in or out stays so.
- Picked objects are tinted teal; what a pip would take is lit faintly.
- The card shows the last clicked object that is still picked.

### The move mode

Started by *Move objects* in the bar, G, the ring, or the card's *Move…* /
*Move the N picked together…* (from Map collisions it carries the other
side of the spot to check against). It ends when nothing is picked, and
when the edit target switches to paths.

- **Dragging** a picked object moves the whole selection on the level
  ground at the height of its middle; the point under the pointer is found
  through the inverse of the view's matrix (`groundAt`), so the selection
  follows the pointer at any angle. Dragging elsewhere still moves the
  camera. With Shift, Ctrl or ⌘ held a press picks as everywhere
  (`pressDrags`): Ctrl+click takes an object the game cannot do without
  out of the selection without leaving the move mode.
- **Picking while moving**: taking objects out keeps the move drafted so
  far for the rest, turned about the same middle, taken when the move
  started. A new pick (a click, Shift+click, or Ctrl+click adding) drops
  the draft and starts the new selection still (`keepsDraft`): a move
  drafted for some objects never goes to others. The same clicks made anew
  (another wand level, models arriving) keep it.
- **Keys**: arrows move along the view (up is away from you) or by the
  compass (up is north), switched by C or a click on the compass between the
  panel's arrows; Page Up and Page Down go up and down; Q and E turn about
  the upright axis through the selection's middle; − and + change the step;
  Shift makes a step five times bigger, Alt five times smaller.
- **Steps** (`STEPS`): 10 cm, 50 cm (first), 1 m, 5 m; **turns**
  (`TURNS`): 1°, 5° (first), 15°, 90°. Both are shared values, not kept
  beyond the window.
- Ctrl+Z takes the last step back; Esc or *Cancel* leaves without
  recording; Enter or *Done* records.
- **Following the ground** (`ground-follow.ts`, a chip *Follow the ground* in the panel, on at first, shared by the views). While moving, what stands on the land goes up and down with it: for every object whose lowest point lies within 96 units above the land where it stands now, the land's height where it would stand is compared with that where it stands, and the mean of those changes is added to the height of every object of the move (the group stays rigid). What floats or stands on something else keeps its height: a boat or a dock piece afloat counts as floating even in shallow water (water over the land there, from the cell's water height that the land read carries, the lowest point within 250 below to 300 above the surface and more than 8 above the seabed; piles that reach the seabed stand on the land), nothing stands on unknown land. The heights are the fine land the view has read (`LandLayer.heightAt`, a point every 128 units, in between interpolated); where the view has none the chip is off. Up and Down add to it. Nothing is tilted: only the height follows, so a long house on a steep slope may still sink at one end.
- **What goes along**: objects with nothing to draw (fire, smoke, markers)
  whose position, as their own decided move puts them, lies inside a picked
  object's box as it stands now, grown by 64 units (about 90 cm)
  (`companionsOf`). Marker signs are drawn with the same moves as the
  models, the draft included.
- **What stands on the picked objects goes along** (package 16,
  `carry.ts`, `AreaLayer.carriedAlong`): furniture, idle markers, X markers
  and placed characters whose foot point lies at most 32 units above a level
  surface of a picked model (8 below it at most) with no closer surface of
  something that stays, or land, between. The highest surface under the
  foot decides: a chair on the deck comes along, a marker to lean on beside
  a wall or a character on the pier stays. Where nothing lies under the
  foot, a link to a picked object decides. It is worked out where things
  stand when the move starts (and again when more models are read), not
  while the move is dragged, so that nothing changes sides under the
  pointer. They are counted in the panel's badges as what goes along
  (*characters*, *places*).
- **After *Done*, the paths of the place are laid anew** (package 16, `relay-after.ts`, the flow *Move apart* uses too; on the land only, not in an interior). The region takes in the paths conflicts along the moved group (the corners of the box around where it stood and stands, `groupPoints`), the engine lays and rates it, and, where the result is rated *good* with nothing lost, it is kept by itself as a decision (`pathbuild:`), else left unkept. The places that went along (furniture, idle markers) are asked over those paths (`spots_reach_relaid`); one more line under the note of the move says "All N places that went along are reached on the new paths" or the warning "K of N ... out of reach" (or "would be ... on the paths laid anew" where they were not kept). The reach never changes whether the paths are kept. *Undo* of the move also takes back a region kept by itself; a move undone or replaced while the engine works drops the answer (a generation guard). Unlike *Move apart*, the offer of a region not kept is not shown in the move mode: the Paths page lists it.
- **Two rules of what goes along, on purpose**: the box rule (`companionsOf`) is for what has nothing to draw and so no surface to stand on, and the stands-on rule for what has one (and for characters); the two lists are joined, each thing once. 
- **What a move left behind goes along all the same** (2026-12-19, `mallet-analysis` `separation::carried_moves`, `mallet_engine::carried_moves`, the command `carried_moves`, `carried-moves.ts`). What goes along is recorded when a move is made, so a move made before the stands-on rule existed (or while a model was not read) left the places to sit, the markers and the characters of a deck where the boat had stood, in the view and in the game. The engine now finds them whenever moves are used: for the moves outside it reads the scene around them, asks the stands-on rule where everything stood before the moves, and gives each thing with no move of its own the move of the object it stands on (the same turn about that object's origin and the same shift; the crate on the deck carries what stands on the crate). The patch writes these moves with its own (see [Patches](patches-and-written-plugins.md)), and every 3D view asks for them for the decided moves in and near what it shows (2,048 units around) and draws them with the moves, so the signs stand on the deck where the boat now is. A thing moved by hand keeps its own move, and a new move of such a thing starts from where it is drawn. Inside nothing is found (the scene is read outside only).
- **Old decisions are not rewritten** (2026-12-19). A move that an old version stored without what stands on it is kept as it is; what goes along is found again each time the moves are used (drawn, asked for the ways, written into the patch). This was chosen over upgrading the stored decisions when they are loaded, and over asking the user to make the moves again: nothing stored changes, so taking a move back takes everything it carried back with it (stored moves of the carried things would stay behind at the new place when the boat's move is undone), nothing is decided without a click, and the answer follows the setup as it is now. The price: what goes along is not listed among the decisions (the patch page counts the stored moves, the written plugin moves more), and the card of such a thing does not say that it goes along. On the reference setup, read from the settings file and the plugins only (`tests/harbour_probe.rs`, `the_stored_moves`): the active patch keeps 115 moves outside and none inside, decided around 0.4.0; 12 things stand on moved objects without a move of their own, all at the Solitude harbour (none at the other places of Tamriel, on Falskaar or on Solstheim); a patch written from the 115 stored moves moves 127 objects. A move made now (`a_move_made_today`: the longboat's 8 parts with a new shift and a turn of 20 degrees, nothing else recorded) takes 8 things along, each turned about the boat's origin; the patch written from those 8 moves moves 16 objects, and the 4 of those places that ways lead to stand at their new spots with all 9 ways of the area found. The window's own recording of companions at the moment of a hand move was not run on the real setup (it would change the stored decisions); it has unit tests, and the result no longer depends on it.
- **A place's sign can be dragged** (2026-12-19). The drag of the move mode started only on a drawn model under the pointer, so a place where characters do something, or a placed character, which have no model, could be picked and moved by the keys but not by the mouse. The sign under the pointer now counts as the object (`MapView3D.tsx`, `InteriorView.tsx`).
- **Recording** writes one `move:` choice per object, the companions
  included, through `Decisions.move`; every still-open spot a moved object
  is part of is set to keep both (the move is instead of hiding). The card
  then offers to undo that move once, until something else is picked, and
  *Back to where it was* for each moved object.
- **The move takes its keys alone**: while it is open its keys are heard
  first (in the capture phase) and by nothing else, and the keys of pages
  and the window do nothing (`markMoveModeOpen`, `pageKeyOf`), except in a
  field or the ring.

### Keys

Every key is an action with up to three chords (`key-bindings.ts`, tested),
in five groups. The settings' tab *Keys* (`key-settings.tsx`) lists them all.

| Group | Action | Keys as they come |
|---|---|---|
| Moving objects | away / towards / left / right | ↑ Num8 / ↓ Num2 / ← Num4 / → Num6 |
| | up / down | Page Up, Num9 / Page Down, Num3 |
| | turn anticlockwise / clockwise | Q, Num7 / E, Num1 |
| | smaller / bigger steps | −, Num− / +, Num+ |
| | along the view or by the compass | C |
| | undo / record / leave | Ctrl+Z / Enter, Num Enter / Esc |
| Every 3D view | pick nothing / ring of tools / move what is picked / objects or paths / paths on or off / names on or off / free flight on or off | Esc / Space / G / P / W / T / L |
| Free flight | forward / back / left / right / up / down | W / S / A / D / E, Space / Q, Ctrl |
| | paths of the floor above / below (interiors) | PageUp, Num9 / PageDown, Num3 |
| Map collisions | previous / next spot | ←, ↑, K / →, ↓, J |
| | next open / keep both / hide left / hide right | N / 0, Num0 / 1, Num1 / 2, Num2 |
| | markings / fast forward | V / F |
| The window | back / forward | Alt+← / Alt+→ |

- Modifiers: bigger steps Shift, smaller steps Alt, the tools' level Shift, faster flight Shift.
- **A conflict** is two actions on one key in groups that work at the same
  time: the view, the spots and the window work together; the move mode
  works alone and conflicts only within itself. Both rows are marked.
- A click on a key waits for the new one (Esc keeps the old); + adds
  another key (up to three); *As it came* resets a row; *All keys as they came* resets
  keys and modifiers. Only changes are kept, in the window's storage
  (`mallet.keys`, the arrows' direction in `mallet.arrows`).
- Below the list, the keys and gestures that stay as they are, in plain
  words: the mouse in a view, the keys inside the ring, the mouse's back
  and forward buttons, Esc closing a picture, tip or menu, and Tab.

### The ring of tools

A view's tools are specs (`ViewToolSpec`, `object-tools.tsx`; the control
is `view-tool-control.tsx`, the arithmetic `tool-dials.ts`): a sign and a
name, what choosing does, and up to two dials, a **level** and a
**strength**, each a list of values with a few words per value.

- **Opening**: Space at the pointer (the view must be hovered or focused)
  or the bar's first button. The tools stand on a ring of 104 px around
  the pointer, the first at the top.
- **Choosing**: pointing towards one and letting go of the key, a click,
  its number, or the arrows and Enter. Esc or a click beside it closes it.
- **The wheel in the ring** over a tool changes its level, one step per
  notch; with Shift held, its strength (or the one dial it has). Beside the
  tools the wheel does nothing and never scrolls the page. The middle of
  the ring names the tool, its values and how to change them.
- **Over the view**, holding Shift and moving the mouse up or down (a step
  per 28 px) or turning the wheel changes the **active tool's level**: the
  value the bar shows. A line over the foot of the view says for 1.6
  seconds what changed ("Magic wand · Level: 4 · This structure: …"). The
  first three times a tool with a level is chosen, the line stays 5 seconds
  and says how to change it (`mallet.gestureTips`).
- **A value is said one way everywhere** (`dialLine`): the pip's tooltip,
  the ring's middle and the line over the view.
- **Tools with objects**: magic wand (level), moving (level the step,
  strength the turn), hide or show what is picked, the paths overlay
  (strength its opacity: 25, 50, 75, 100 %) where the page adds it,
  markings, trees, places to sit, lean, work. The overlay's opacity is one
  shared value for every view (`paths-opacity.ts`), kept in the window's
  storage. With paths: connect, block,
  fill and attach a door, then the paths overlay, markings, trees and
  places. Pages add tools through `ExtraViewTools`.

### Edit targets

*Objects | Paths* (or P) says what clicks pick, the same in every view
while the window is open, objects at first; paths only where the page shows
paths (`edit-target.tsx`).

- On paths a click casts a ray through the view's matrix into the
  navigation meshes the overlay reads (`path-picking.ts`) and picks the
  nearest triangle, or its edge where the click lands within 6 pixels of
  one, never more than a twentieth of the triangle. Never an object.
  Shift adds, Ctrl takes in or out, Esc picks nothing. The same edge picked
  from either triangle is one piece.
- Picked triangles are yellow, picked edges lines with dots at their ends,
  the piece under the pointer faintly white. The paths draw their triangles
  here; elsewhere the overlay draws the ways characters walk (ADR 0106).
- Switching to paths turns the overlay on and leaves the move mode.
- The path tools register with `registerViewTool` (`tool-registry.ts`):
  `paths.connect`, `paths.block`, `paths.fill` and `paths.door` are built
  (`path-edit-tools.tsx`) and greyed only with the reason they cannot work
  yet. What they do is in [Paths characters walk](paths.md).

### The object card

The card of the object picked (`object-card.tsx`, `object-actions.tsx`,
`object-reason.tsx`) is short lines (`CardLine`: a sign and a few words),
with longer text behind a small ⓘ that opens below its line.

**The rules of the card** (tests: `object-card-rules.test.ts`,
`open-items.test.ts`), top to bottom, so that every card has the same
shape and fits at 1280 x 720:

- *The head*: name, number and ✕, with ✕ always at the right end of the
  head's one row, whatever else the head holds (the place file's button
  made it wrap into the card before).
- *One status line*: why the patch hides, moves or keeps it.
- *The actions in one row*: hide or show, *Move…*, *Back to the game's
  version* and the ⓘ of what they do. Nothing is explained in a paragraph;
  explanations are behind a ⓘ or a tooltip.
- *Warnings and facts as compact chips* with a ⓘ each (*The game may miss
  it*, *Part of the game itself*, *Game object, changed by a mod* beside
  the plugin), the longer text under the row once opened.
- *Details folded*: *Versions of its mesh and textures* is the last thing on the card.
- *No object is left without a way to hide it by a rule that is not said.*
  Where the card of a part of a collision's spot cannot hide it with its
  side (a game object a mod changed stays when the other mod is chosen; a
  part the scan keeps from hiding) it offers *Hide this object* on its own,
  after what ties it, with the same warnings as anywhere
  (`hideKindOf`, `FreeObjectActions` with `against`). Where the game's ties
  say it cannot be done without, the card says so in one short line with ⓘ
  (*The game needs this object*) and the button stands there disabled.

1. **Head**: the name; the object's number in its plugin as a small ID in
   the corner; ✕; the plugin it comes from as one quiet line, with who
   placed it and the model behind its ⓘ.
   An object of the game that a mod moved, turned, resized or swapped for
   another object gets a chip "Game object, changed by a mod" beside the
   plugin, with what changed and the game's model where it was swapped
   behind its ⓘ (`AreaObject::game`, read with
   the area: the last version of the game's own plugins against the one the
   game uses, by the scan's measures).
   Its small button with the game's icon, *Back to the game's
   version*, opens a panel (`restore-object.tsx`, the pure parts in
   `restore-card.ts`) that follows the rules below. Bringing back takes the
   game's own version back for every picked object of the game a mod changed
   (`restore:` decisions, the plugin `GameVersion::plugin` names) and hides
   the picked mod objects; one *Undo* follows. Once back, the button reads
   *Use X's version again*.
2. **Why it is as it is** (provenance, see
   [Map collisions](map-collisions.md)): a sign, the reason in a few words,
   the patch where it is not the one edited, and *Go to conflict*. A part
   its passage's decision left standing says "Stays with the passage …:
   the game relies on it" and goes to the passage; *Hide anyway* and
   *Move…* below decide it on its own.
3. **Actions in fixed places**: *Show it again* or *Show only this one*
   for something hidden; otherwise *Hide this object* (or *Hide anyway* for
   something careful), *Move…*, *Back to the game's version* (it takes the
   place beside them; its open panel takes the whole width), and the ⓘ of
   what they do. While the game's ties are asked, or where the game cannot do
   without it, the hide button stands there disabled, so nothing moves when
   the answer comes. Something hidden is not offered for moving.
4. **Warnings**, always with their sign: *The game needs this object*,
   *The game may miss it*, *Part of the game itself*, *Waits for a
   switched-off mod*; the reasons behind their ⓘ.
5. For a place where characters do something, what it is and *who uses
   it* (open, since it decides), and whether characters get there.
6. **The collisions it is part of**, each leading to its spot.
   For a door that leads somewhere, *Merge with another door…*: pick the
   other door in the view; its card then shows what merging the two means
   and keeps the one chosen (`door-merge.tsx`, see
   [Map collisions](map-collisions.md)).
7. **What is picked**: "N objects picked", how many are hidden and there,
   *Hide these N* / *Show these N again* (the picked object's own way
   first), and what of it the game relies on and stays.

A **locate** button wherever parts are named makes exactly those glow in
the view for 3 seconds, also where hidden, and arrows at the view's edge
point to them where they are out of sight (`locate.tsx`).

### Rules of the restore panel and the versions on the card (2026-12-20, package E2)

The rules come from how a person looks at the screen. The tests are in
`restore-card.test.ts` (the pure parts, each named after its rule); the
rules about a whole passage (what Keep A, Keep B, *Original game* and *Both*
take along, and that the list, the passage head and the view agree) belong to
[Map collisions](map-collisions.md).

- **R1, the gist first.** The panel opens with one line in words: what comes
  back and what goes ("Brings back the game's “bridge 01”; Old Town's “wood
  bridge 01” goes"), made from the model file names without folders and
  extension (`gistOf`, `readableModel`); an object that was only moved reads
  "the way the game had it". Under it one line: how many objects are touched
  and *Highlight all*, which lights exactly those objects in the view
  (`locate`). At 1280 x 720 the head, the gist, the count and the choices
  fit in the card without scrolling.
- **R2, names a person can read.** No list shows a bare editor id such as
  `TreeFloraHangingMoss02`: an entry is the model's file name without its
  path, and its mod (`entryOf`); an object without a model falls back on its
  own name.
- **R3, two choices at most, the default first.** *With what stands on it*
  (wand level 2, the default), then *This object only* (level 1). Neither is
  pressed where the toolbar set a wider level; the wand's third level stays in
  the toolbar and Shift and Ctrl clicks still take members in or out
  (`RESTORE_CHOICES`, `choiceOfLevel`).
- **R4, details are folded and clickable.** *Details* never opens by itself.
  Inside, the objects that come back, the mod's objects that are hidden, the
  ones that would float and the ones you keep standing inside are listed,
  each entry a button that lights that object in the view. The count is
  exactly the objects of the first two groups, each once (`touchedEntries`);
  at most 40 entries of a group are listed, the rest are counted ("and 12
  more"). The warnings are chips with ⓘ (*N would float*, *N stand inside*)
  with *Add all*; nothing is explained in a paragraph.
- **R5, the card does not decide a mesh.** *What is going on here?* became
  *Versions of its mesh and textures*: no *Show this version* and no *Take my
  choice back*. It lists the versions, marks the one the game uses now and
  says who decided that: *you* (a remembered choice for the model, or every
  duel over its files decided), *the load order* (several versions, nothing
  asked), *still open* (a duel over its files nobody decided), *the only
  one*, or, where no version is fully in the game, *Mod Mallet cannot tell
  which one the game uses* (`versionDecision`). *Decide in Asset collisions* leads to the first
  open duel over the model (`openCompare`). *Placed by …* and *First placed
  by …* stay.
- **R6, every decision can be undone where it was made.** An object brought
  back shows *Use X's version again* in the card's actions row and the
  line *Taken back: drawn as …*; right after bringing back, *Undo* undoes the
  whole panel's change; a hidden object shows *Show it again*. These use
  the existing `withRestores` and the hide choice, not new functions.
- **R7, decisions belong where they are made.** Assets are decided in Asset
  collisions, with links across; the card only points there. A remembered
  version choice shows as the *you decided* badge with the link; there is no
  reset button on the card. R6 and R7 are not unit-tested (they are wiring of
  existing functions); *Highlight all* says *Not in view* where no view takes it.

### Places where characters do something

The game crate reads every furniture and idle marker base with its keywords
once per setup and sorts it by the words of its name, keywords and model
(`mallet_core::action_places::ActionKind`): sit, lean, sleep, chop wood,
mine, smith, craft, cook, pray, other work, stand, other. Each area read for
a view carries them (`AreaObjects.actions`), drawn or not.

- Each is a sign over its spot by what characters do there, with a tick the
  way they face; faint and struck through where the patch hides it, with a
  dashed line from where it stood where moved. A click picks it as an
  object.
- Its card says what it is, the mod that placed it, **who uses it** from its
  ties (a character or a chain of places linked to it, a routine, a quest, a
  location's role, a script; with none, "Nothing names it; characters
  nearby may use it"), and whether characters get there
  (`spots_reach`, with what the patch hides nearby cut out of the paths):
  "Characters can get there", "Nearest path 12 m away", "Not reachable at
  the new place".
- **Hiding** swaps it for the invisible marker like any object: characters
  stop doing it there and their routine goes elsewhere or they stand idle.
  A place a quest's alias forces is locked.
- **Moving** is the plugin of moves; markers are not checked for
  collisions, only for reach, asked again after each step.
- **Characters placed in the world** (`ACHR`, `AreaObjects.characters`,
  `character-signs.ts`): a figure sign over where each stands, with the same
  *Places to sit, lean, work* switch, picked by a click and moved like the
  places (the plugin of moves copies an `ACHR` as it copies a placed object).
  The card has two lines: who it is (the base character's name, else its
  internal name) and what it does (the internal name of its first package).
  Characters of interior cells are not read; neither are creatures (`ACRE`).
- **Following hiding**: where a decision hides what such places stand on,
  the spot panel and Step by step list them with *Onto the ground* (to the
  nearest point characters still reach, keeping the way it faces) and *Hide
  too*, both for all at once, and *Back to where it was*.

## What the user sees

A view opens on a place with its bar on top. A click on an object lights it
teal and opens its card on the side; with the wand raised, what belongs to
it is picked too, and Shift or Ctrl clicks change the selection. *Move
objects* (or G) swaps the card for the move panel: what moves as signs with
counts by kind (objects, doors, lights, places to sit, lean, sleep or work,
plants; effects and markers going along with a "+"), the arrows with the
compass between them, up and down, turning and the step sizes, *Undo*,
*Cancel* and *Done*, and below them what changes while moving (how far and
which way, how high, how far turned) and signs for what to mind: the game
relies on it, what ties it to its place, characters walk on it, the paths
that go along (ADR 0096), what it still overlaps by the boxes. Each opens
its words on a click. The panel keeps its width, and nothing in it or in the
bar moves when something is picked or moved.

Space opens the ring around the mouse; Shift and the mouse wheel over the
view change the active tool's level; a short line at the foot says what
changed.

## Rules and limits

- One selection, one move per object: there is no separate recording of a
  group, and the plugin of moves, the patch page and the cards read moves
  per object.
- A move follows the land's height where the view has read it (the chip
  *Follow the ground*), not its tilt; without it, or where the land is not
  known, the moved objects keep their height and may float or sink on a
  slope; up and down are for that.
- Lights placed without a model are not read for the views, so they do not
  go along with a moved brazier or lantern.
- An object the game cannot do without blocks *Done* until it is taken out
  of the selection.
- The wand's family of models and its set of models are guesses from file
  and folder names; it knows only parts whose models are read.
- Picking pieces of path tests every triangle of the area on each pointer
  move; a few ten thousand stay fast, more would want a grid.
- Keys, the arrows' direction and the gesture tips are kept per window
  storage, not per game or user profile; the wand's level, the steps and
  the edit target are not kept beyond the window.
- Everything can be done with the mouse alone. Where the system asks for
  reduced motion (`motion.ts`), the camera is at its new view at once
  instead of flying there for 450 ms, located objects glow steadily
  instead of pulsing, and the ring opens and the hint line fades without
  animation.
- Not a game viewer: marker models are drawn as signs by kind, not as the
  game's editor models (vision, non-goals).

- **Floor heuristics are untested on real rooms** (G1): the landing rule (a band with 3 % of the strongest band's ground and 2.5 times the average around it counts as a floor, `floors.ts`) and the object share (20 %) were chosen against synthetic stairways, 30-to-236 splits and chandeliers only; on a real room a ramp or noise may add a floor or a small one may be missed. The fade of objects above the line and the dimming of other floors in *All floors* (focused on the floor of the place's middle, not the camera's height) were not seen with real models. A room whose models fail to load (Blue Palace: many black areas) is a different problem and not covered here.

## Not tried yet, and open

- The move mode, the ring, the keys and the small card were tried only in
  the browser preview with sample data and, for the wand, with read-only
  measurements on the user's setup; not in the real app window by the
  developer, and nothing of it in the game.
- The height cut was tried in the browser preview with sample data (whose
  room is flat and draws only after a nudge of the camera), not on a room
  with stacked floors such as the Temple of the Divines. The slider spans
  every object of the place, so one far from the room stretches it, and a
  height beyond 131072 units up or down reads as that limit. The cut starts
  anew in each place.
- Step by step's three views have the wand, picking and a short card, but no move mode, ring or edit target; a move there is made in Map collisions.
- Looked at on 2026-12-16 (originally three suspected bugs of 2026-11-28):
  - The ring's *hide or show what is picked* now keeps out what the engine
    says is locked (`useAnchorsOf`, as the card does); the scan's flag only
    stands in while the answer is asked or cannot be told. Fixed.
  - The wand button in the bar brings back the level last set anywhere, the
    ring included (it follows the shared value). Fixed.
  - Shift and a drag with the tools' modifier rebound turns the camera: not
    a bug, as the views list Shift as a way to turn; with the default
    modifier a Shift drag changes the level. Left as it is.

## How it came to be

- 2026-11-19: A magic wand with levels 0 to 5 replaced a chain through a
  fixed reach drawn as hulls, which the user turned down at Candlehearth
  Hall; one column per mod over a collision
  ([0055](../adr/0055-a-magic-wand-for-what-belongs-together.md)).
  Amended 2026-11-25: six levels with "this structure" and "the whole
  building", surfaces in cells, buildings that end where they hang on by
  little.
- 2026-11-22: Places where characters sit, lean, sleep or work drawn as
  signs, explained, hidden and moved, and offered when hiding takes their
  footing ([0069](../adr/0069-places-where-characters-do-something.md)).
- 2026-11-22: One bar of tools over every 3D view ([0077](../adr/0077-one-ui-kit-for-every-page.md)).
- 2026-11-27: One selection with Shift and Ctrl, and a move mode for
  everything picked, recorded as one move per object
  ([0094](../adr/0094-picking-several-objects-and-moving-them-together.md)).
- 2026-11-28: Signs with counts instead of words, every key rebindable with
  a compass, a ring of tools with dials, and the edit target *Objects |
  Paths* with a registry of tools ([0095](../adr/0095-signs-keys-a-ring-of-tools-and-edit-targets-in-3d.md)).
  Its wand reach, its "Around" dial and its wheel turning a tool's strength
  no longer hold; its path tools are no longer greyed placeholders
  ([0098](../adr/0098-small-path-edits-by-hand.md)).
- 2026-11-28: A move carries the paths characters walk on, shown as a sign
  in the move panel ([0096](../adr/0096-a-move-carries-its-paths.md)).
- 2026-11-28: The wand has no reach, every level takes what the levels
  below take, a pick grows as models arrive, and what goes along with a
  move is found where it stands now ([0103](../adr/0103-the-wand-decides-what-goes-with-a-part.md)).
- 2026-11-28: One value per tool, the wheel in the ring, the level as the
  value the modifier changes, the move mode taking its keys alone, and
  every key in the settings ([0104](../adr/0104-one-value-per-tool-and-every-key-in-one-list.md)).
- 2026-11-28: A small object card with short lines, ⓘ for the rest and
  actions in fixed places ([0105](../adr/0105-a-small-object-card.md)).
- 2026-11-28: The paths overlay draws the ways characters walk; the
  triangles only in the edit target *Paths* ([0106](../adr/0106-ways-characters-walk.md)).
- 2026-11-28: Fixes after this book was written: Ctrl+click takes an
  object out in the move mode; a new pick drops the move drafted for the
  old one; the paths overlay's opacity is one shared value; the
  *Markings* tooltip names the key as bound; the 3D views honour reduced
  motion; the old "Around" sign and texts nothing showed are gone.
- 2026-11-28: A tool of the ring can have a key of its own (`ViewToolSpec.key`),
  chosen as in the ring; the *Paths* switch has W.
- 2026-11-28: The passage's version switch previews exactly what deciding
  does, and the card names a part its passage left standing (`held`).
- 2026-11-28: The object card of a door that leads somewhere offers
  *Merge with another door…*, picking the second door in the view.
- 2026-11-28: In interiors the paths are shown one floor at a time, with a
  control (▼, "Floor 2 of 3", ▲, *All floors*) in the bar and the keys
  `view.floorUp` and `view.floorDown`; see [Paths](paths.md).
- 2026-11-29: The card of an object of the game that a mod moved or swapped
  says so, and what the game has there instead.
- 2026-11-29: *Back to the game's version* on the card of an object of the
  game a mod changed: the wand picks by structure while it is open, a check
  names what would float or stand inside, and the game's version can be
  shown in place before deciding (ADR 0117).
- 2026-12-16: Bug round: a right click on a spot's pin in the map's 3D view picks nothing; the hints of Esc and P follow a rebound key; the placeholder comments of the path tools are gone.
- 2026-12-16: Bug round: the ring hides by the engine's answer about what the game relies on; the wand button follows the shared level.
- 2026-12-16: Names are one switch, **T**, in the toolbar of the 3D map views (the interior and compare views draw no names and have no switch),
  off at first, a name showing while the pointer is on its object; the
  Paths page's own *Names* chip is gone (ADR 0121).
- 2026-12-16: the Names switch was taken out of the interior and compare
  views, which draw no names.
- 2026-12-16: A move follows the height of the land (chip *Follow the ground*, on at first): what stands on the land goes up and down with it, what floats or stands on something else keeps its height. Tilt is not followed. The same recording serves *Move one side apart* of [Map collisions](map-collisions.md).
- 2026-12-16: Follow the ground: a boat or dock piece afloat in shallow water keeps its height instead of following the seabed (the land read now carries each cell's water height).
- 2026-12-17: Step by step's three views have the wand, picking and the object card (`SelectionTools` takes the move mode as optional).
- 2026-12-17: brought up to date with 0.7.x: the table and the open points no longer say Step by step's views lack the wand and the card; the card there is the short one. Checked against the code: keys, steps (10 cm, 50 cm, 1 m, 5 m; 1, 5, 15, 90 degrees), the ring's size and the wand's reach and limits are as above. Not tried in the real window by the developer, nor in the game.
- 2026-12-17: books checked against the code after 0.7.1: up to three keys per action, and K and J for the spots.
- 2026-12-17: the harbour package (P10): what stands on a moved group goes along in the move mode (`AreaLayer.carriedAlong`, the rule of `carry.ts`: within 32 units above a level surface of a picked model, no closer surface that stays or land between; a link to a picked object decides where nothing lies under the foot): furniture, idle markers, X markers and placed characters. Placed characters (`ACHR`, `AreaObjects.characters`) are read, drawn as a figure sign with the *Places to sit, lean, work* switch, picked and moved like the places, and have a card line with who they are and what they do (the base character's name, the first package's internal name). The badges count them as *characters*. Not tried in the real window or in the game.
- 2026-12-17: the Names switch (T) has three states (off, places only, everything) and is in every 3D view again, the interior and the comparison stage included; off draws no text, a tooltip names what the pointer is on. The object card has a button to open the place file of the place the object stands at.
- 2026-12-17: leftovers of the map views (package 24): a place pin under the pointer clears the name of an object behind it, so with the names off or on places only the tooltip never shows a stale object name.
- 2026-12-18: the height cut of the interior view (slider keys kept in move mode, paths above the cut not picked): a switch (scissors) and a slider along the right edge cut away everything above a height like a section, keys and wheel step it by metres, a double-click sets it 2.5 m above the point clicked, and picking ignores what is cut.
- 2026-12-18: after *Done* in the move mode the paths of the place are laid anew around the moved group and the reach of the places that went along is told (`relay-after.ts`, shared with *Move apart*); the two rules of what goes along are kept side by side on purpose. Not tried in the window.
- 2026-12-19: what stands on a moved object and has no move of its own goes with it in every view and in the patch (the engine finds it; at the Solitude harbour of the reference setup the nine moves of the Midwood Isle longboat, recorded on 2026-12-01, had left 12 things behind: 6 places, 2 markers and 4 characters); the sign of a place or a character can be dragged in the move mode. Not tried in the game.
- 2026-12-19: free flight (key L, the plane in the camera's group, `fly-camera.ts`, `flight.tsx`; group `fly` of the keys; mouse look with a button held, the wheel sets the speed, leaving orbits round the point in front), the camera below the horizon and below the water and the ground with the undersides drawn faintly (`ground-sides.ts`), and the height cut as a band with a lower end for the paths, also outdoors (`height-cut.ts`). Tried in the browser preview with sample data, not on the real setup nor in the real window.
- 2026-12-20 (G1, review): the floor switch also comes from the objects where the paths show one floor; the map's cut button always stands (off, with a tooltip, without heights); the one sit switch also governs the marks of the Paths page, which therefore are on by default now (they were off); the thresholds of the floor heuristics are in *Rules and limits*.
- 2026-12-20 (G1): the regressions of the room views. The floor switch was counted from the paths the display left (with *Repair* only, a repair that lies on one floor made it vanish): it is counted from all nets and, without paths, from the objects (T4). The cut is a button of the bar again, not a row in the menu of the nets (T2; `BarTools` is no longer a function), the paths mode lost its second sit switch (T3), objects above the line can be faded instead of cut, and "Tools each view keeps" with its tests guards all of it.
- 2026-12-20: the signs of the camera's group are as narrow as the other signs of the bar (30 px), and the page of paths takes the switch of the height cut into one panel with its other display switches (a view's `tools` may be a function that gets the switch, `BarTools`), so that the exterior bar fits in two rows at 1280×720; a room with several floors still takes three, as the floor tool is a row of its own there.
- 2026-12-20 (P2): the verdict of what ties an object (locked or free) is looked up by the object, not by its place in the picked list, so a differently ordered pick no longer gets another object's verdict; where the game cannot be asked or gives none, the scan's flag stands in, and a failed asking is asked again next time. A failed check of walkers on a moved object leaves the badge unknown instead of zero. Where the paths around a hand move could not be laid anew, the note says so. The move panel says (with a retry) when where characters walk could not be read, and when what the game relies on could not be read.
- 2026-12-20 (P15): the ties of the move pane, the follow-hiding list of an action place and the spot's wand ask `object_anchors_answer` and name the plugins that could not be read in the notice of unknown ties; the follow-hiding list moves or hides nothing while the ties are unknown.
- **2026-12-20** (plan 3 package P13): the height cut's ends keep half a metre apart also with the lower end off, so the upper end does not go to the bottom.
- 2026-12-20 (P16): the wait for the link to answer after a Vortex restart outlives the page that started it; a failed question of the carried-along moves is asked again up to three times; the things of the area shown are forgotten only by the layer that remembered them; the place file takes the outside moves of a place also where the main world is not known.
- 2026-12-20 (plan 3 package C2): the card of an object has one shape (head with ✕ at its end, one status line, the actions in one row, warnings as chips with ⓘ, details folded last, no explaining paragraph); a game object a mod changed, picked at a spot of Map collisions, can be hidden on its own (it had no hide button, only a sentence that choosing the other mod leaves it standing). Where the ties of such a part cannot be read, the scan's flag stands in and a part it marks as not hideable stays withheld (not offered). The restore panel keeps its explanations in an ⓘ.
- 2026-12-20 (plan 3 package E2): the restore panel opens with a gist (what comes back, what goes, in words), the count with *Highlight all*, two choices and folded details with clickable, readable entries; *What is going on here?* became *Versions of its mesh and textures* and no longer decides (it says who decided and leads to Asset collisions). Rules R1 to R7 above.
