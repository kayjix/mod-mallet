# 0113 What a removed mod leaves behind

- Status: accepted
- Date: 2026-11-28
- Read now: [Scan, findings and knowledge](../features/scan-and-findings.md), [Mod managers and actions](../features/mod-managers-and-actions.md), [Overview, health and what is open](../features/overview-and-tasks.md), [Versions, crashes, dependencies and the toolbox](../features/versions-crashes-and-toolbox.md) describe how this works today ([ADR 0108](0108-feature-books-describe-the-app.md))
- Changes: ADR 0034 (a reinstall may also untick options), ADR 0068 (the report says which installer option put a plugin in, and which masters are missing)

## Context

On the reference setup the user removed a city mod that broke other city
mods. Many mods had brought patches for it: as options of their installers,
chosen at install time, or as plugins naming its plugin as a master. After
the removal, a patch whose master was gone stopped the game; Mod Mallet's
only button on it was "Disable" the whole mod that brought the patch, which
for a patch hub of 150 plugins is the wrong advice. The installer re-check
found only options the installer would tick now, not chosen options that no
longer fit. Vortex's own Reinstall runs the installer again with the earlier
choices, which is cheap for the user, but it keeps the unfitting option
ticked unless someone unticks it.

## Decision

1. **A reinstall request may name options to leave out** (`untick`, the
   same shape as `tick`). The extension (0.10.0) takes them out of the
   choices saved with the mod, as it adds `tick` (ADR 0034), so that Vortex
   opens the installer with them unticked and every other choice kept. The
   protocol stays at version 1: the field is optional, and an older
   extension ignores it (the installer then opens with the option still
   ticked, and the guide names it).
2. **The scan reads what each installer option installs**: the files and
   folders of each option, the files an installer puts in by itself under a
   condition, and the plugins in the archive below the installer's folder.
   The list of plugins is kept in the cache beside the installer's text
   (namespace `fomod-plugins`), under the same fingerprint.
3. **The report carries the removal chain** (fields with defaults, so
   `SCHEMA_VERSION` stays): each loaded plugin names the installer option
   that put it in (`LoadedPlugin::option`), and `missingMasters` lists every
   master that active plugins need and the game does not load, with the mod
   the mod manager keeps switched off that has it, the page to get it
   (the mod's page, else the one LOOT names) and the plugins that need it.
4. **A plugin whose master is missing offers the way out that fits it
   first**: reinstall the mod whose installer put it in without that option;
   switch off a mod that is only patches for what went; or switch off only
   the plugin. Switching the missing mod back on and switching off the whole
   mod follow. Every action still waits for a click.

## Consequences

- The window groups what one removal left behind ("After removing ‹mod›")
  and previews it before a mod is switched off, from the report alone.
- Unticking in advance has not run in a real Vortex; like ticking, it
  relies on how Vortex matches a preset, which is not documented.
- The first scan after the update looks into every installer archive once
  more, to list its plugins.

## Alternatives considered

- **Switch the patch plugins off and leave the installer alone.** Quick,
  but the next reinstall or update of the patch hub puts them back, and
  Vortex's plugin list fills with dead entries.
- **Let the window work out the installer options.** The window has no
  installer descriptions; the analysis already replays them.
