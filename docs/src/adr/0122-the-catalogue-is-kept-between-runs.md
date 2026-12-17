# 0122 The catalogue is kept between runs

- Status: accepted
- Date: 2026-12-17
- Read now: [Asset collisions and the catalogue](../features/assets-and-catalogue.md) describes how this works today ([ADR 0108](0108-feature-books-describe-the-app.md))
- Changes: [ADR 0054](0054-a-catalogue-of-the-games-things.md) (the catalogue was kept in memory only)

## Context

The catalogue of the game's things reads every active plugin. On the
reference setup (397 plugins, about 22,800 things) that takes 8 to 10
seconds. It was kept in memory only, so every start of the app paid it
again when the *Assets* page was first opened ("the page loads for a long
time, after that it is fine"). [ADR 0006](0006-the-store-is-a-cache.md)
already makes the store a cache and gives it a text cache with
fingerprints; the catalogue is derived from the setup alone.

## Decision

1. **The catalogue is a row of the text cache.** Namespace `catalogue`, key
   `game|folder|language`, value the catalogue as JSON, fingerprint
   `c1|<setup fingerprint>`. This is not a new kind of file: it lives in the
   store file Mod Mallet already writes (ADR 0006), and deleting that file
   is still the way to start over.
2. **The setup fingerprint decides.** An entry is used only while the
   fingerprint the page computes now (the same one that tells the app a
   new scan is due, [ADR 0120](0120-a-changed-setup-is-read-again-in-parts.md))
   equals the one it was kept under. A changed plugin list, mod set or
   plugin file reads the catalogue afresh and replaces the row; one
   catalogue per game, folder and language is kept.
3. **`c1` is bumped** whenever what a catalogue holds or how it is read
   changes, so a row written by an older version is not taken for a
   current one. A row that cannot be parsed is read afresh.
4. **Nothing else changes.** The read itself is as before, the in-memory
   copy stays in front of the disk, and without a cache path (tests, the
   command line) the catalogue is read as before.

## Consequences

- The first reading of a setup still takes seconds; every later opening of
  the page, also after a restart, takes the time to parse the JSON (a
  fraction of a second to about two seconds).
- The store grows by the catalogue's size (a few megabytes per language).
- The fingerprint hashes the plugin files' size and time, so replacing a
  plugin by one of the same size and time would go unnoticed; the same
  holds for the scan itself.
