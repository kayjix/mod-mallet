# 0115 A decided duel reaches the game

- Status: accepted
- Date: 2026-11-29
- Read now: [Asset collisions and the catalogue](../features/assets-and-catalogue.md) and [Mod managers and actions](../features/mod-managers-and-actions.md) describe how this works today ([ADR 0108](0108-feature-books-describe-the-app.md))
- Changes: [ADR 0029](0029-duels-and-a-3d-view-of-single-things.md) (picking a side of a duel about files now hands actions to the mod manager), [ADR 0054](0054-a-catalogue-of-the-games-things.md) (the file-override request takes up to 2000 files and may leave the deployment for later; a catalogue choice keeps its files against a duel), [ADR 0020](0020-actions-through-the-mod-manager.md) (a new request, `deploy`, and a new action, `Deploy`)

## Context

A duel gathers what two mods disagree about. For faces the finding carries
a `LoadAfter` action, and picking a side ran it. For textures, meshes and
other files nothing was handed to the mod manager: the pick was a record in
the patch book. Yet the button said "‹Name› wins", the ranking's
confirmation said it "asks Vortex to change the load order", the
preferences promised that the kept mod's files win, and the page's badge
went to zero. A user who decided eighty mesh duels believed the meshes were
sorted. Nothing in the game had changed. That is the largest gap between
what Mod Mallet says and what it does, and it stands in the way of the
"fix my Skyrim" goal.

What a duel about files is about matters for how it can be settled. The
analysis reports three things, all of them involving an archive, because
conflicts between loose files are settled by the mod manager when it
deploys and are not reported:

- `assets.loose-over-archive`: loose files of one mod replace files in
  another mod's archive. The game always prefers a loose file.
- `assets.archive-over-archive`: one mod's archive replaces files in
  another's. The archive loaded later wins, and an archive is loaded with
  the plugin it is named after.
- `meshes.retexture-bypassed`: a mod's loose replacement meshes no longer
  use the textures a texture mod replaced.

Vortex's mod rules ("load after") order only the loose files Vortex
deploys. They change nothing about which archive wins, nor about a loose
file against an archive. Vortex's own documentation says that conflicts
inside archives are decided by the plugin order.

## Decision

1. **A duel's resolutions cover files.** For each finding of a duel about
   files, the engine adds what makes the side that loses it now win it, in
   `ModDuel::resolutions` (`crates/mallet-analysis/src/duels.rs`):
   - loose files over an archive: `FileOverrides` that leave **every**
     file of that archive which the loose mod replaces out of the loose
     mod (not only the 40 the finding names);
   - an archive over an archive: `LoadAfter` the losing archive's plugin
     after the winning archive's, only where the losing plugin is a plain
     `.esp` that the winning plugin does not name as master (the same
     limit as for faces). The plugin of an archive is the active plugin
     its name starts with (`Name.bsa`, `Name - Textures.bsa`);
   - meshes that bypass a texture mod: `FileOverrides` that leave every
     such mesh of the mesh mod out, so that the meshes the textures were
     made for show.

   The side that wins now gets nothing: it already wins. A resolution that
   would be handed on twice is kept once.
2. **No mod rule.** Mod Mallet does not add Vortex mod rules for duels. A
   rule would only order loose files the duel does not show, and every
   rule more is a chance of a cycle, which stops Vortex from deploying.
   File overrides are exactly the files the duel is about, and Vortex's own
   editor of file conflicts writes the same.
3. **One deployment.** Picking a side hands all its resolutions to the mod
   manager in one go (`run_actions`): the file overrides are sent with
   `deploy: false`, and if any was applied, Vortex is asked once at the end
   to deploy. A batch (the ranking's "decide all", applying a preference)
   leaves even that out per pair and asks once after the last pair.
4. **Two new things on the link** (extension **0.11.0**):
   - the request `deploy` (no arguments) does what Vortex's own Deploy
     button does (`deploy-mods`) and answers `deploying` without waiting;
     the action is `Action::Deploy`, the status `ActionStatus::Deploying`;
   - `file-overrides` takes up to 2000 files (was 200) and an optional
     `deploy: false`. Mod Mallet sends more files in several requests and
     only the last deploys.

   An older extension still running in Vortex (installed is the new one, a
   restart is pending) is not sent `deploy` or file overrides: the engine
   answers `unsupported`, which the window now explains as "restart Vortex"
   and offers a **Restart Vortex** button for. `unsupported` also stops a
   batch, as the other "cannot be reached" answers do.
5. **The page says what a pick does before it is made.** The report renders
   each resolution as a step in the words of the user's mod manager
   (`RenderedDuel::resolution_steps`), and for a side with none either "it
   already wins" or "only recorded" (`RenderedDuel::no_step`). Under Mod
   Organizer 2 the steps are what to do there: hide the files in the loose
   mod's Conflicts tab, or drag the plugin below the other.
6. **A choice for a thing counts before a choice for the pair.** The files
   a catalogue choice put into the game are remembered with it
   (`Settings::asset_choice_files`). A duel's file overrides leave those
   files out and say how many stayed as chosen; the catalogue says when a
   version goes against a duel decided the other way, and that it counts
   for the thing's files only.
7. **Deploy now** is offered for `plugins.switched-off-but-loaded` where
   Vortex has not deployed since the mod was switched off.

## Consequences

- Picking a side of a texture or mesh duel changes the game, through
  Vortex, on the user's click. Undoing it is done in Vortex (the mod's file
  conflicts, the plugin rules), like every other action; "Decide again"
  says so.
- `LoadAfter` for archives also lets the plugin's records win where both
  plugins change the same thing. The step says it.
- A third mod with a loose copy of a left-out file shows next; the next
  scan shows that pair. Archives no plugin loads (listed in the game's
  settings) and plugins that cannot be moved remain "only recorded".
- An installed 0.10 extension counts as "not installed" (as before, the
  link is installed only if byte-identical), and a running 0.10 gets no
  new requests until Vortex restarts.
- Reports carry the full file lists of the duels' overrides; on a large
  setup that is some hundred kilobytes more.

## Alternatives considered

- **Vortex mod rules** (`after`) per pair: Vortex's model for "this mod's
  files win", but blind to archives, so it would have changed nothing the
  duel shows, and risks cycles. Rejected (point 2).
- **Unpacking archives** or writing loose copies: Mod Mallet writes into no
  mod and no game folder. Rejected by the non-goals.
- **Deploy after every override**, as 0.7.0 did: eighty decisions would
  queue eighty deployments. Rejected for one at the end.
