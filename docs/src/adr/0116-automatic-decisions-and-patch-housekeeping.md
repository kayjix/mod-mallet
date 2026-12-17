# 0116 Automatic decisions the user chose, and a patch that keeps working

- Status: accepted; changed by [ADR 0119](0119-the-navmesh-non-goal-opened-further.md)
- Date: 2026-11-29
- Read now: [Step by step](../features/step-by-step.md), [Decisions, patches and the plugins Mod Mallet writes](../features/patches-and-written-plugins.md) and [Mod managers and actions](../features/mod-managers-and-actions.md) describe how this works today ([ADR 0108](0108-feature-books-describe-the-app.md))
- Changes: [ADR 0090](0090-the-vision-catches-up.md) (the vision's "nothing changed without the user's click" is read for a whole run the user started knowingly), [ADR 0020](0020-actions-through-the-mod-manager.md) (new requests `load-last`, `stop-load-last`, `remove-load-after`, `sort-plugins`, and `install-archive` with `enable`), [ADR 0070](0070-several-patches-that-say-what-they-decide.md) (a patch remembers what it was written against)

## Context

The user's goal is "fix my Skyrim, done": a setup of several hundred mods
where Mod Mallet takes the suggestions, sorts and decides, and only the hard
pairs (Lux Via against the JK's mods, Immersive Citizens) still need the
user. In the user's words, "Fix my Skyrim is really Step by step". Step by
step so far asked about every place on its own; on the reference setup that
is about 900 spots in 90 places, with file duels, clean-up findings and the
patch's installation on other pages.

The vision says Mod Mallet carries out decisions the user made, and that
nothing is changed in a setup without the user's click. A mode that decides
on its own has to stay inside that line, and say clearly where it is.

Two things also stood between a decided patch and the game:

- Installing a patch only asked Vortex to install the archive. Whether
  Vortex switched the new mod and its plugins on was left to its settings,
  and nothing kept the patch's plugins after the plugins that could undo
  them. A plugin loaded after the plugin of paths undoes its repairs.
- The patch's plugins copy the winning versions of the cells and meshes
  they change, as they were when it was written. A later change of the load
  order, or an update of a mod it is about, can make them undo another
  mod's change. Nothing said so.

## Decision

1. **Choosing "Automatic" is the user's decision.** Opening Step by step
   asks which patch to work on (the current one, with what it holds and
   where it stands, or a new one), then how: *Guided* or *Automatic*.
   Automatic shows a warning first that names its two costs, that the game
   may not look the way the user wants and that decisions taken for them
   may cause problems, and that nothing Mod Mallet writes has been tried in
   the game yet. Its start button is enabled only once the user ticks that
   they understand. That click is the click the vision asks for: it covers
   the requests of that one run, and only of that run. Nothing starts when
   the page is opened again.
2. **Automatic takes only what is safe, and lists the rest.** Safe means
   certain or following from something the user already did, switched back
   in Vortex with one switch, and no matter of taste (`automatic-plan.ts`):
   plugins of a mod the user switched off that are still in the game (only
   where no other plugin builds on them), making Vortex agree with a load
   order the game already rewrote, one sort with LOOT, a duel about faces
   alone where the scan names the plugin whose record the game uses, a duel
   whose mod was built on the other, and every place with a clear
   suggestion, decided by the careful rule of *Take suggestions*. Blockers
   (game and extender versions, crashes), installers, whole mods, duels of
   taste and places without a suggestion are left and listed with why.
3. **The same functions as the buttons.** Automatic calls
   `takeEverySuggestion` for places, `resolveDuel` for duels, the findings'
   own actions for the clean-up and the patch page's own installation, never
   a rule set of its own. Paths between mods are repaired only through a
   hook (`automaticHooks.repairPaths`) that the Paths page's "repair all
   safe" fills; a passage is decided for "the game's version" only through
   a hook (`automaticHooks.gameVersion`) that defines a safe default there.
4. **Guided asks per pair of mods and area.** The open places are grouped
   by the two mods (not plugins) that build there and the city or town they
   lie around; one question per group: *Prefer A here*, *Prefer B here*,
   *Decide place by place*, *Keep both*. An answer is carried out by the
   same careful rule as a suggestion, with the user's side standing in for
   it.
5. **A run is kept in a journal.** The patch book keeps the last ten runs
   (`PatchBook::runs`, `StepRun`): every decision the run changed, with its
   value before and after, and every request handed to Vortex with what
   became of it and the request that takes it back. *Undo this run* puts the
   decisions back, leaving any the user changed since, and asks Vortex to
   take back what it was asked, the last first. A sort and a deployment
   have no way back and are said to stay; a patch the run installed for
   the first time is switched off.
6. **A patch keeps working.** Installing a patch records what it was
   written against (`BookPatch::written`: the plugins switched on, the mods
   it is about with their versions, whether it brings plugins). The patch
   page and Step by step say when the setup changed since in a way that
   matters, and offer *Write it again*. They say when plugins load after the
   patch's own, and offer *Load the patch last*.
7. **New requests of the Vortex link, extension 0.12.0.**
   - `install-archive` with `enable: true` and the patch's own `plugins`:
     once Vortex installed it, the extension switches the mod on, deploys,
     and switches its plugins on. An older extension installs and ignores
     the rest; Mod Mallet sends `enable` only to 0.12.0 or later.
   - `load-last` with the patch's own `plugins` and `except`: a rule "load
     after" each plugin switched on that loads after them now, but the
     plugins in `except` (those a tool such as DynDOLOD made from the whole
     load order, which the scan names with `LoadedPlugin::generatedBy`) and
     Mod Mallet's other plugins; then LOOT sorts.
   - `stop-load-last` takes those rules back; `remove-load-after` takes
     back one rule of `load-after`; `sort-plugins` sorts, as Vortex's *Sort
     now* does.
   Only plugins whose names end in ` - Mod Mallet Moves.esp` or ` - Mod
   Mallet Paths.esp` may be switched on after an install, kept last or
   freed: no request moves anybody else's plugin. The engine answers
   `unsupported` with a reason, and sends nothing, while Vortex runs an
   older extension. New actions: `EnablePlugins`, `SortPlugins`,
   `LoadLast`, `StopLoadLast`, `RemoveLoadAfter`.

## Consequences

- A collection-sized setup can go from a scan to an installed patch with
  one click, and the user still sees every step, the score before and
  after, and what was left for them.
- The line in the vision moves from "a click per change" to "a click per
  run the user chose knowingly". It does not move further: Automatic never
  starts by itself, never runs a Vortex installer (they ask the user
  anyway), never decides a whole mod, and never downloads anything.
- Vortex's plugin list gets rules from Mod Mallet: one per plugin that
  loaded after the patch, which can be many on a large setup. They are
  ordinary rules the user sees and can remove, and `stop-load-last` takes
  them all back.
- "Stale" is shown for any change of the plugins switched on or their
  order when the patch brings plugins: a plugin added elsewhere in the
  load order marks it too. That errs on the side of writing it again.
- The places' step of a run decides only places whose suggestion is known
  without measuring them in 3D (passages, spare copies, places measured in
  this window); the rest stays for Guided.
- What was not tried: none of the new requests has run in a real Vortex;
  in particular whether `start-install`'s callback gives the new mod's id,
  whether the plugin list takes plugin names in lower case, and how LOOT
  sorts with many "after" rules.

## Alternatives considered

- **A single "Fix everything" button without a mode or a warning.** It
  would break the vision's promise silently; the analysis rejected it. The
  mode with its warning makes the decision the user's, in their words.
- **Pre-ticked checklists per step, one click each.** That is what Guided
  plus the pages already offer; the user asked for a mode that runs through.
- **A LOOT group for Mod Mallet's plugins instead of rules.** One group
  "after default" would need far fewer entries, but how Vortex's plugin
  list keeps groups could not be checked without a real Vortex, while rules
  are what the link already adds for `load-after`.
- **Comparing only the masters' order for staleness** (as for DynDOLOD's
  plugin). It misses a plugin added between the masters and the patch that
  changes the same cell, which is the case that undoes another mod.
