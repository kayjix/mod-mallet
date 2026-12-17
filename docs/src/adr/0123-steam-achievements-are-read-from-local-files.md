# 0123 The player's Steam achievements are read from local files

- Status: accepted
- Date: 2026-12-17
- Read now: [The app around it](../features/app-shell.md) describes how this works today ([ADR 0108](0108-feature-books-describe-the-app.md))

## Context

The player asked for a small gimmick: the overview says how many of the
game's Steam achievements they have ("74 of 75, only one left"). Nothing is
to be unlocked and nothing sent anywhere. Steam keeps what is needed on the
machine, in binary key-value files below `appcache/stats`: a schema per game
that names its achievements, and a file per account and game with a number
per stat whose bits say which achievements the account has. Reading them
touches a place outside the game and the mod manager, and a file format
Valve owns, so the rules have to be fixed: this is a new input, and a
read-only one ([ADR 0013](0013-untrusted-input.md) applies).

## Decision

1. **Read only, local only.** The reader opens the schema and the newest
   account's stats file of the game in Steam's own folder (found the way
   the app already finds Steam, through the registry and the library list)
   and nothing else. It never writes into Steam, never asks Steam's
   program, and nothing leaves the machine. No achievement is unlocked.
2. **A switch, off at first.** The window asks the engine only while the
   user has switched the line on in the settings. Nothing is read before.
3. **A total, never-panicking parser.** The binary key-value format is read
   by a small parser in `mallet-game-bethesda` (`steam_stats`) that accepts
   any bytes, keeps what it could read, limits depth and file size, and has
   a property test that it never panics. Test data is synthetic.
4. **Quiet failure.** If Steam is not found or holds no readable record of
   the game, the answer says so (`no-steam`, `no-stats`) and the window
   shows nothing on the overview; the settings say so in one quiet line.
5. **One type for the window.** The answer is `SteamAchievements` in
   `mallet-core`, with a generated TypeScript type; the engine's
   `steam_achievements` wires the game in use to the adapter.

## Consequences

- The gimmick works without an account, a network or Steam's web interface,
  and cannot affect the player's Steam account.
- It depends on Steam's file layout: a change on Valve's side makes the
  line disappear (`no-stats`), not break anything.
- The achievements of the app itself are not part of this: they are kept in
  the window's own storage and need no record.

## Alternatives considered

- **Steam's web interface.** Needs the player's key and a network call, and
  sends the account's identity out; against the privacy rule.
- **Steam's client library.** Would run Steam's own code inside Mod Mallet and
  can unlock achievements; rejected for the same reason.
