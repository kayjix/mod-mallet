# Logs

When something did not work, the logs say what Mod Mallet and the Vortex
extension did. They are plain text, one event per line, with times in UTC,
and meant to be read by people and by coding assistants alike. They hold
paths on the user's machine and names of mods, nothing else about the user;
still, read a log before passing it on.

| File | Written by |
|---|---|
| `%LOCALAPPDATA%\mod-mallet\logs\mod-mallet.log` | the desktop app: start, scans, patches written, requests to Vortex and their answers |
| `%LOCALAPPDATA%\mod-mallet\logs\mod-mallet.previous.log` | the app's log before the last one grew past 2 MB |
| `%LOCALAPPDATA%\mod-mallet\vortex-bridge\extension.log` | the Vortex extension: its start, every request it answered, and how an install ended |
| `%LOCALAPPDATA%\mod-mallet\vortex-bridge\extension.previous.log` | the extension's log before it grew past 1 MB |

The app's settings page has a button that opens the log folder, and a Debug tab that shows the end of both logs, the last warnings and errors, and can copy a text for whoever helps you with the names of people, folders and mods taken out (see [The app around it](../features/app-shell.md)). The
command line writes the same events to standard error with `--verbose`.

A line of the app's log:

```text
2026-11-15T20:22:55.123Z  INFO Vortex answered code=not-allowed detail=missing: C:\…\Mod Mallet Patch.zip
```

A line of the extension's log:

```text
2026-11-15T20:22:55.456Z info request {"id":"1a1e…","action":"install-archive","code":"installing"}
```

Other lines worth knowing:

- "the setup changed and has settled" says which sources changed
  (plugin list, mod set, deployment, data folder and so on), which part is
  read again and which own actions were announced. "re-checked the setup"
  says what was read again, how many findings there are and how long it took.
  "the files of the game changed: the setup is scanned in full" says why a
  re-check turned into a full scan.
- "the window ran into an error" is an error of the app's window itself,
  with where in the window it happened. A release build has no console, so
  this line is the only trace of it; the window then shows a short notice
  and a button that loads it again instead of going blank.
- "asking Vortex to ..." is every request to the mod manager; "Vortex
  answered" with a code is its reply.
- The extension also logs a deployment that failed ("deployment failed",
  "deployment after the install failed"); since 0.13.1 it then also ends the
  deployment flag in `status.json`.

To follow a request from one side to the other, look for the same time:
the app writes "asking Vortex to …" just before the extension writes
"request", and "Vortex answered" just after.

## A trap when Mod Mallet is started from another app

Windows gives packaged apps (from the Microsoft Store, or installed as
MSIX, like some desktop apps for coding assistants) a private copy of
`AppData`. A program started from inside such an app inherits it: folders
it creates under `AppData` land in
`%LOCALAPPDATA%\Packages\<app>\LocalCache\` and are invisible to Vortex
and to the file explorer. Start Mod Mallet from the start menu or the file
explorer instead; `cargo xtask app` starts it that way on Windows.
