# 0117 Objects of the game brought back as an earlier version had them

- Status: accepted
- Date: 2026-11-29
- Read now: [Map collisions](../features/map-collisions.md) and [Decisions, patches and the plugins Mod Mallet writes](../features/patches-and-written-plugins.md) describe how this works today ([ADR 0108](0108-feature-books-describe-the-app.md))
- Changes: the non-goal "Not a plugin editor" in [Vision and non-goals](../product/vision.md) and [ADR 0090](0090-the-vision-catches-up.md) (one purpose more); [ADR 0060](0060-objects-moved-a-little-through-a-plugin.md) (what the plugin of moves contains); [ADR 0072](0072-passages-where-two-mods-build-the-same.md) (a passage names the objects of the game in or under it, and has a third choice); the contract of the scan report (`MapPassage.game`, `SpotPart.plugin`, `GameVersion.plugin`)

## Context

Mods change objects of the game, not only add their own. Lux Via swaps the
game's two stone bridges south-east of Whiterun for wooden ones at the same
place; JK's Windhelm Outskirts switches the game's Windhelm bridge off and
builds its own; JK's Markarth Outskirts gives the game's Markarth bridge a
model of its own where Lux Via had sunk it. On the user's setup 6,223
objects of the game are switched off, deleted, sunk or swapped by a mod,
and about 20 of them, at about 15 places, are structure that another mod
that does not know the first one builds on: JK's Whiterun Outskirts stands
its guard towers on the game's stone bridges.

Mod Mallet could hide a mod's objects and move them a little, but never
bring back what the game had. Choosing JK's version at the Honningbrew
bridge hid Lux Via's frames and left the wooden bridge; at the southern
bridge it left Lux Via's ruined bridge without the planks over its gap, so
JK's towers stood over nothing. The user does not want to roll everything
back to the original game; they want, where they keep one mod, the other
mod's changes of the game's objects at that place taken back, with the
kept mod on top, and sometimes the place as the game had it.

Round 1 already named a changed object of the game by its record (not
under the mod that moved it), counted a swapped base as a change, and kept
the game's version of switched-off objects. What was missing: which version
of such an object each choice means, a way to write it, and a view that
shows it.

## Decision

1. **Every version is kept.** The scan keeps, for every object of the game
   a mod moves, swaps, switches off or deletes, the version each plugin of
   the load order has: the last of the game's own plugins first, then each
   mod's, the winner last (`Moved.versions`, `RemovedGameObject.versions`,
   `ObjectVersion`). The version the game would use without some plugins
   is the last version by none of them; a plugin "of a side" is the side's
   plugin or one that names it as master.
2. **A passage names the objects of the game in or under it**
   (`MapPassage.game`, `PassageGameObject`): those either side changed that
   are parts of it, that either side's parts stand on, are set into or
   hang from as the game would have them without the other side (the
   passages' rule of support), or that the game has inside its box. For
   each it gives the version that keeping each side takes back (without
   the other side) and the version that keeping the game's takes back
   (without both), with plugin, base, model, pose and whether it is
   switched off (`TakenBack`). A side's plugins never include the game's
   own, and a third plugin's version (the Unofficial Skyrim Special Edition
   Patch's fix) stays where neither side changed the object after it.
3. **Three choices for a passage, and keeping both** (since 2026-12-20 there is no tick: keeping a side always brings back every game object the other side changed in the passage; see the book, rule R7). Keeping one side's
   version hides the other's parts as before and, unless the user unticks
   *Bring back what it stands on*, takes back the other side's change of
   the objects of the game the kept side stands on, and of those that are
   the other side's own parts there. Keeping the game's version (a small
   button with the game's icon at the end of the row) hides both sides'
   parts and takes every named object back to the version without both.
   A decision made without the user (Step by step's automatic mode) may
   keep a side, never the game's version (`mayKeepWithoutAsking`).
4. **One object at a time, by structure.** On the card of an object of
   the game a mod changed, *Back to the game's version* turns the magic
   wand to picking by structure, not by area: the object; with what of the
   same mod stands on it, is set into it or lies in it, link by link; or
   with that mod's other changes built onto it. Shift and Ctrl clicks take
   members in or out. A check names what would float and what would stand
   inside a version brought back, each with one click to add. The members
   that are objects of the game go back to the game's own version; the
   mod's own members are hidden.
5. **A decision of its own.** `restore:<plugin>|<id>` names the plugin
   whose version comes back, with what the views need to draw it (model,
   pose, whether it is off). The views draw it in place of the winner, and
   draw an object the game now leaves switched off where it comes back.
6. **Written by the plugin of moves.** A move may carry `restore`: the
   plugin's copy of the winning version takes the placement fields from
   that version: base (`NAME`), enable parent (`XESP`), size (`XSCL`),
   position (`DATA`) and the switched-off flag; everything else stays as
   the winner has it, so a third plugin's scripts, links and lighting
   survive. A deleted winner is replaced by the version taken back, copied
   whole; a version taken back never deletes, a deletion becomes switched
   off. No new records are made. Base Object Swapper stays for hiding.
7. **Paths are told, not repaired.** A version taken back carries no paths
   (ADR 0096 applies to moves only). The panel says that paths run as
   before and points to the page Paths, where the existing diagnosis of
   paths between mods sees the result.
8. **The non-goal "Not a plugin editor"** gets one purpose more: Mod
   Mallet's plugins may also bring objects of the game back as an earlier
   version had them, following a decision made in its views. It still
   never edits another mod's plugin and offers no free editing of records.

## Consequences

- Keeping JK's Whiterun Outskirts at either bridge south-east of Whiterun
  brings back the game's stone bridge its towers stand on, and the patch
  writes it. Keeping Lux Via's version at Windhelm brings back Lux Via's
  bridge under its railings.
- The report is larger: every changed object of the game carries its
  versions in the facts (not in the stored report), and passages carry
  their objects of the game. Old stored reports read with an empty list.
- A version taken back copies the winning reference as it was when the
  patch was written, like a move: a later change of the load order needs
  the patch written anew.
- The distant view keeps the look generated level of detail gave it, and
  an object whose enable state a save already holds keeps it. Scripts or
  quests of the other mod that switch the object later are overridden; the
  card's ties (ADR 0046) are not yet asked for objects brought back.
- The per-object way takes back the game's own plugins' version (the last
  of `Skyrim.esm`, `Update.esm`, the DLC and Creation Club plugins); a
  passage's game version keeps third plugins' fixes. The two can differ
  where the Unofficial Skyrim Special Edition Patch changed the object too.
- The finding "a mod relies on an object of the game another mod removed"
  outside passages is not built yet; the places of the analysis that lie in
  no passage show only on the card.

## Alternatives considered

- **Base Object Swapper lines for swapped bases.** A line can swap an
  object to the game's base, but not move it, switch it on, or take back
  an enable parent; mixing it with the plugin for one object risks the two
  disagreeing. One mechanism, the plugin of moves, does all of it.
- **The whole region as the game had it.** Undoes unrelated changes; the
  unit of decision stays the passage, the spot or the object.
- **The wand by area for one object.** Takes the neighbours too (Breeze
  Home's neighbours in JK's Whiterun); by structure takes what the object
  carries and lets the check pull in only what the structure needs.
- **A list of every swapped object to tick.** The user does not want one:
  the object is reached where it stands, in the view.
