# 0097 Paths between mods are diagnosed by what characters lose

> **Archived.** This record is history: it says why something was decided
> on its date, not how the app works today, and parts of it may no longer
> hold. How it works now: [Paths characters walk](../features/paths.md). Where the two differ, the book is right
> ([ADR 0108](0108-feature-books-describe-the-app.md)).

- Status: accepted
- Date: 2026-11-28
- Changes: [ADR 0093](0093-paths-between-mods-repaired-where-it-is-safe.md)
  (the page of paths is a diagnosis; only broken places count; the
  findings `navmeshes.door-cut-off` and `navmeshes.changes-undone` give way
  to `navmeshes.paths-broken` where the paths around are read)

## Context

ADR 0093 listed every navigation mesh where the version the game uses was
made without an earlier mod's version, and asked "Repair" or "Leave" for
each. On the user's setup that is 222 places "to decide", although only 18
can be repaired safely. Refused places said "Mod Mallet does not repair
this place" and still showed a Repair button; the page scrolled; the 3D
view was flooded with the names of trees and rocks. The user could not do
anything with it.

A mesh is one record and the last plugin wins it whole, so a later mod
replacing an earlier mod's mesh is common and mostly harmless: the later
version was made from the game's paths, the earlier mod changed a few
triangles beside a fence, and characters still get everywhere. What matters
is whether something demonstrably breaks: a door no path leads through any
more, a bed or work place whose ground is gone, a place no way leads to.
Reachability (ADR 0059) can tell exactly that.

### What was measured on the user's setup

Skyrim SE, 397 active plugins, 2026-11-28:

- 229 contested meshes. 222 are the ones the page listed; 7 are meshes
  whose version in the game is Mod Mallet's own plugin of paths (Mod
  Mallet Patch 2), made with the losers' versions. Before, those simply
  vanished from the list.
- Reading the paths around all of them (every version of every mesh in the
  meshes' cells and, outside, the cells around: 3,291 versions, 6,027
  places characters walk to) takes 2.7 s in one pass. Looking at all of
  them adds about 3 s to the analysis.
- Comparing, for each mesh and each loser, where characters get to with
  the loser's version and with the game's:
  - **50 broken**: 149 places lost, of them 45 doors no path leads through
    any more (34 meshes), 77 seats, beds and work places, 7 spots where
    people stand idle, 20 doors whose ground is gone. Open Cities (16),
    Skyrim Sewers (7) and clockwork (5) are the most frequent winners: Open
    Cities leaves JK's Skyrim's and Skyrim Sewers' objects in city
    worldspaces it no longer uses, Skyrim Sewers replaces JK's interiors.
    Every one of the 32 meshes where the old check saw a door cut off is
    among them.
  - **172 changed, still working**: characters reach everything they
    reached with the loser's version.
  - **7 repaired** by Mod Mallet's plugin of paths in the game.
- The check of ADR 0093 offers a repair for 7 of the 50 broken ones (19 of
  all 229; most of the others lose nothing).
- A first version counted a place as lost when its nearest path was a few
  steps farther away than before (the "gone" of ADR 0059, made for paths cut
  out under hidden objects): 63 broken. A bed still within reach of a path
  is still used, so only what is not reached at all with the game's paths
  counts: 50.

## Decision

1. **Each mesh between mods is diagnosed in the scan.** The engine reads
   the paths around every contested mesh once, Mod Mallet's own plugins of
   paths left out, into the facts (`NavmeshFacts::between`). The analysis
   (`paths_lost`) puts, for each loser, its version in place of the
   winner's among the meshes around and compares with the game's:
   - a door the loser added that no mesh the game uses connects, reached
     with the loser's version, is a **door no longer used**;
   - a door, piece of furniture, idle marker or map marker that the
     reachability of ADR 0059 finds cut off or gone, and that the game's
     paths do not reach at all (`reach_spots`), is **lost**;
   - a longer way is no loss.

   A mesh where something is lost is **broken**, with what is lost and the
   loser that loses most; one where nothing is lost **works**. A mesh whose
   version in the game is Mod Mallet's plugin of paths, made with every
   loser, is **repaired**. Where the paths around were not read (other
   games), a mesh is **unchecked** and the old rule holds: a door cut off
   is the problem.
2. **Only broken counts.** Per pair of plugins, a new finding
   `navmeshes.paths-broken` (warning) where the winner breaks places of
   the loser; otherwise the existing `navmeshes.changes-undone` (a note,
   now worded as "changed, still works"). `navmeshes.door-cut-off` stays
   only for unchecked games. In the health score a broken pair weighs as
   "broken" (not "crash": lost paths break routines and quests, they do not
   crash the game), and a note weighs nothing. The task rows and the
   sidebar badge count broken places only.
3. **The page is a diagnosis.** On top, only the broken places, each
   saying in a few words what is lost ("Lost: 2 doors, 3 seats, beds or
   work places"), where (the nearest named place of the map outside, the
   internal name spelled out inside, the internal place beside it), and
   which mod causes it. Picking one shows what is lost, why, and what can
   be done: "Repair" only where the check of ADR 0093 says it is safe;
   otherwise the next step (look for a patch of both mods; later, the path
   tools) and a quiet "Accept as it is". Repaired, unchecked and working
   places are folded away below with their count, without buttons.
4. **The 3D panel serves the diagnosis.** The paths mode is on by default
   on this page (remembered apart from the other views); the lost objects
   are lit up and named, ringed in the paths overlay and pinned outside;
   other objects are named only when the new "Names" switch is on. The page
   fits the window: the list scrolls inside, and on wide windows the words
   stand beside the view.
5. **Mod Mallet's own plugins of paths are neither winner nor loser** in
   the comparison of versions. A copy written before a mod came, which is
   not made with it, leaves the mods' pair as it is.

## Consequences

- On the user's setup the page says "50 places broken · 172 changed, still
  working · 7 repaired" instead of "222 to decide"; the health score loses
  the 98 navmesh findings' crash points and counts 39 broken pairs instead.
- A scan with many contested meshes takes a few seconds longer (about 6 s
  here). Games whose navigation meshes are not read are unaffected.
- What counts as lost depends on the places characters walk to that the
  scan knows (doors, furniture, idle and map markers). A mod whose change
  only routes characters around its new wall loses nothing by this measure
  although characters may walk through the wall; that is left to the user
  noticing it in the game, as the note says.
- The diagnosis of a mesh uses the meshes around without Mod Mallet's own
  plugins of paths, so a neighbour repaired by Mod Mallet is looked at as
  the mods have it.
- Most broken places need a patch of both mods or, later, the path tools
  that are being built; the page says so instead of offering a repair it
  cannot make.
- Finding identities of the new kind differ from those of
  `navmeshes.door-cut-off`; a pair the user set aside under the old kind
  shows again once.

## Alternatives considered

- **Keep the list and sort the broken ones first.** Still 222 rows with
  buttons; the user asked for what is wrong, not for everything that
  differs.
- **Diagnose on the page, one mesh at a time** as the repair check does.
  The health score and the task rows need the answer before the page opens,
  and one pass over the plugins is cheaper than 229 reads.
- **Count a place as lost when its path moved farther away** (ADR 0059's
  "gone"). It flagged beds a step farther from the paths than before; 13
  meshes more, none demonstrably broken.
