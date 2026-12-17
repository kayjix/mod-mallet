# The link to Vortex

Mod Mallet asks Vortex to act through a Vortex extension, the *Mod Mallet
link* (`integrations/vortex-extension`). The same extension tells Mod
Mallet which mods are installed right now. The two exchange files in one
folder. This page describes those files. The reasons are in
[ADR 0020](../adr/0020-actions-through-the-mod-manager.md) and
[ADR 0021](../adr/0021-state-from-the-link.md).

## Installing the extension

```text
mallet vortex install-extension
```

or the button the desktop app offers when an action needs the extension.
The extension is copied to `%APPDATA%\Vortex\plugins\mod-mallet-link`.
Vortex loads it the next time it starts. To remove it, delete that folder
or remove the extension on Vortex's Extensions page.

`mallet vortex status` says whether the extension is installed and whether
Vortex is answering.

## The folder

`%LOCALAPPDATA%\mod-mallet\vortex-bridge`

| File | Written by | Content |
|---|---|---|
| `status.json` | the extension, every five seconds while Vortex runs, and at once when `deploying` changes | that the extension is alive, and whether Vortex is deploying |
| `state\<game>.json` | the extension, at start and within a second of a change | the installed mods of the game |
| `app.json`, `app-icon.png` | Mod Mallet, when it starts, if the folder exists | where Mod Mallet's program is and its picture, for the dashboard entry below |
| `dashboard-tool.json` | the extension, on the user's request | the games the user had Mod Mallet added to Vortex's tools for |
| `requests\<id>.json` | Mod Mallet | what Vortex is asked to do |
| `results\<id>.json` | the extension | what became of the request |
| `extension.log`, `extension.previous.log` | the extension | one line per start, request and install, for looking up what happened; set aside as the second file above 1 MB |

Every file is written under a temporary name and then renamed, so a reader
never sees half a file. `<id>` consists of hexadecimal digits and `-`.

## status.json

```json
{ "protocol": 1, "extensionVersion": "0.13.1", "startedAt": 1794700000000, "heartbeatAt": 1794700005000, "deploying": false }
```

Times are milliseconds since 1970-01-01 UTC. Mod Mallet takes the extension
to be running if `heartbeatAt` is less than fifteen seconds old.

`deploying` (since extension 0.13.0) is `true` from Vortex's `will-deploy`
to its `did-deploy` event, and is written at once, not only with the
heartbeat. Since extension 0.13.1 it also ends when a deployment that Mod
Mallet's own request started (`deploy`, `file-overrides`, a patch install)
fails, because Vortex may not report the end of a failed one. A deployment that never reports its end is not believed after
fifteen minutes. Mod Mallet waits with re-reading the setup while it is
`true` and fresh (ADR 0120); an older extension never writes it.

## The state of a game

`state\<game>.json` holds the parts of Vortex's state that a scan reads,
for the game Vortex is managing, in the shape Vortex's own state has:

```json
{
  "protocol": 1,
  "game": "skyrimse",
  "writtenAt": 1794700004000,
  "settings": {
    "downloads": { "path": "{USERDATA}\\downloads" },
    "profiles": { "activeProfileId": "p1", "lastActiveProfile": { "skyrimse": "p1" } }
  },
  "persistent": {
    "profiles": { "p1": { "gameId": "skyrimse", "modState": { "Patch Hub 1.0": { "enabled": true } } } },
    "mods": {
      "skyrimse": {
        "Patch Hub 1.0": {
          "archiveId": "a1",
          "installationPath": "Patch Hub 1.0",
          "attributes": {
            "logicalFileName": "Patch Hub",
            "installerChoices": { "type": "fomod", "options": [] }
          }
        }
      }
    },
    "downloads": { "files": { "a1": { "localPath": "Patch Hub 1.0.7z" } } }
  }
}
```

Of a mod, the file holds its folder, its archive, its names, what was
chosen in its installer, its version and the newest version Vortex knows
of, its author, and where it came from (source, game, mod number, page); of a profile, which mods are enabled; of an
archive, its file name. Nothing else of Vortex's state is written: no
account, no other game, no other profile.

A scan reads this file instead of the backup Vortex writes once an hour
(`%APPDATA%\Vortex\temp\state_backups_full\hourly.json`) if it is the
newer of the two. The file stays when Vortex is closed.

Since extension 0.8.0 the file also has `settings.gameMode.discovered.<game>.tools`:
the tools Vortex lists for the game, each with `id`, `name`, `path`, `custom`
and `hidden` (not their parameters or environment). The toolbox shows them
([ADR 0063](../adr/0063-the-tools-vortex-knows.md)).

## Mod Mallet among Vortex's tools

Vortex has no call to register a tool. On the request `add-to-tools`, which
Mod Mallet sends only when the user presses the button in the toolbox, the
extension adds Mod Mallet the way Vortex's own "add tool" dialog adds one:
it dispatches `ADD_DISCOVERED_TOOL` for the game in use (one Mod Mallet
understands and Vortex has found), with the program named in `app.json` (an
absolute path to an existing `.exe`; anything else is refused), copies
`app-icon.png` to `<Vortex data>\<game>\icons\mod-mallet.png`, where the
dashboard looks for a tool's picture, and notes the game in
`dashboard-tool.json`. `remove-from-tools` dispatches `SET_TOOL_VISIBLE`
(hidden), which removes a tool added by hand, and forgets the note.

The extension adds nothing when it starts. Only for a game noted in
`dashboard-tool.json`, whose tool is still in Vortex's state, it updates the
tool's program if `app.json` names another one (Mod Mallet moved).

## A request

```json
{
  "protocol": 1,
  "id": "18a1f3c2e4-2f4c",
  "action": "reinstall-mod",
  "game": "skyrimse",
  "modId": "Patch Hub 1.0",
  "createdAt": 1794700004000
}
```

| Field | Meaning |
|---|---|
| `protocol` | Version of this format. The extension refuses other versions. |
| `id` | The name of the file without `.json`. |
| `action` | `reinstall-mod`, `install-archive`, `load-after`, `set-mod-enabled`, `file-overrides`, `add-to-tools`, `remove-from-tools` (these two since extension 0.8.0, without further fields) `set-plugins-enabled` (since extension 0.9.0), `deploy` (since extension 0.11.0, without further fields), `load-last`, `stop-load-last`, `remove-load-after` or `sort-plugins` (since extension 0.12.0; `sort-plugins` without further fields). |
| `game` | Vortex's identifier of the game. The request is refused if Vortex is managing another game. |
| `modId` | For `reinstall-mod` and `set-mod-enabled`: the mod's folder in Vortex's staging directory, or Vortex's own id of the mod. |
| `plugin`, `after` | For `load-after` and `remove-load-after`: two plugin file names (`.esp`, `.esm`, `.esl`). |
| `enabled` | For `set-mod-enabled` and `set-plugins-enabled`: `true` or `false`. |
| `plugins` | For `set-plugins-enabled`: one to 50 plugin file names (`.esp`, `.esm`, `.esl`), the one the request is about first. Since extension 0.9.0. For `install-archive` with `enable`, `load-last` and `stop-load-last`: one to 50 of Mod Mallet's own plugins (names ending in ` - Mod Mallet Moves.esp` or ` - Mod Mallet Paths.esp`); any other name is refused (`failed`). Since extension 0.12.0. |
| `except` | For `load-last`, optional: up to 200 plugin file names that stay after Mod Mallet's own, such as the plugins DynDOLOD made. Since extension 0.12.0. |
| `enable` | For `install-archive`, optional: `true` to switch the patch on once it is installed. Since extension 0.12.0; an older one ignores it. |
| `tick` | For `reinstall-mod`, optional: installer options to tick in advance, each `{ "step", "group", "option", "index" }`, with `index` the option's position in its group, counting from 0, in the order the installer shows them. Since extension 0.6.0. |
| `untick` | For `reinstall-mod`, optional: installer options chosen last time to leave out, in the same shape as `tick`. Since extension 0.10.0; an older one ignores it. |
| `files`, `leaveOut`, `provide` | For `file-overrides`: files below the data directory (at most 2000 since extension 0.11.0, 200 before; relative, without `..`), and the mods (folder or Vortex's id) that are to leave them out and to deploy them again. Since extension 0.7.0. |
| `deploy` | For `file-overrides`, optional: `false` to leave the deployment to a later request. Since extension 0.11.0; an older one always deploys. |
| `path` | For `install-archive`: a zip archive in `%LOCALAPPDATA%\mod-mallet\patches`. Archives anywhere else are refused (`not-allowed`). |
| `createdAt` | When the request was written. A request older than a minute is refused. |

The extension looks for requests once a second, removes a request before
answering it, and never carries one out twice. Mod Mallet waits ten seconds
for the result and withdraws the request if none arrives.

### reinstall-mod

The extension emits Vortex's `start-install-download` event for the mod's
archive, with the choices saved from the last installation and without
changing whether the mod is enabled. This is what the *Reinstall* entry of
Vortex's mod list does. Vortex then shows the mod's installer.

Vortex takes the mod's old files out of the game before it installs. When
the installer has finished and the mod was enabled, the extension therefore
emits `mods-enabled` for it, again as Vortex's own entry does. Vortex then
deploys, or tells the user that a deployment is due, depending on its
settings. If the user cancels the installer, nothing further happens.

With `tick`, the options are added to the choices saved with the mod, and
the result is saved as the mod's `installerChoices` attribute
(`SET_MOD_ATTRIBUTE`) just before the event. Vortex starts the dialog of a
reinstall from the choices saved with the mod and ignores choices passed
with the event, so this is what makes the options appear ticked. The user
still sees every page and can untick them. If the installer is cancelled
or fails, the previous choices are saved back, provided the mod still
exists. A mod without saved FOMOD choices is reinstalled without anything
ticked in advance: the installer then starts from its own defaults. See
[ADR 0034](../adr/0034-installer-options-ticked-in-advance.md).

With `untick`, the options are taken out of the saved choices the same way,
before `tick` is added, so that a patch for a mod that is gone is no longer
ticked while every other choice stays. An option that was not chosen
changes nothing. See
[ADR 0113](../adr/0113-what-a-removed-mod-leaves-behind.md).

### install-archive

The extension emits Vortex's `start-install` event for the archive, as if
it had been dropped onto Vortex, and answers `installing`. Vortex installs
it as a mod named after the archive.

The extension creates the `patches` folder itself when it starts. Windows
gives a packaged app (one from the Microsoft Store, for example) a private
copy of `AppData`: a folder that such an app creates there is invisible
to every other program. Mod Mallet started from inside such an app would
otherwise write its patch where Vortex cannot see it, and the extension
would answer `not-allowed` with `missing: …`.

With `"enable": true` (since extension 0.12.0), once Vortex has installed
the archive and handed back the new mod's id, the extension switches the
mod on in the profile in use (`SET_MOD_ENABLED`, `mods-enabled`), asks
Vortex to deploy (`deploy-mods`) and, when that is done, switches the
named `plugins` on in the plugin list (`SET_PLUGIN_ENABLED`, by name in
lower case). A cancelled or failed install switches nothing on. What
happened is logged in `extension.log`.

### load-after

The extension adds a rule to Vortex's plugin list, as the user would there:
`plugin` loads after `after` (Vortex's `ADD_USERLIST_RULE`). A rule that
exists already is not added twice. Then it asks Vortex to sort the plugins
(`autosort-plugins`) and answers `applied`. The rule is visible in Vortex's
plugin list and can be removed there.

### load-last

Keeps Mod Mallet's own `plugins` after every other plugin that is switched
on ([ADR 0116](../adr/0116-automatic-decisions-and-patch-housekeeping.md)).
The extension reads Vortex's load order (`loadOrder`, by plugin name in
lower case, with a number each) and, for each named plugin, adds a rule
"load after" (`ADD_USERLIST_RULE`) for every plugin switched on that loads
after it now, except those in `except` and Mod Mallet's other plugins. A
rule that exists already is not added again. Then it asks Vortex to sort
(`autosort-plugins`) and answers `applied`, with the number of rules in
`detail`. If none of the plugins is switched on in the list, it answers
`failed`; more than 2000 rules are refused too.

### stop-load-last

Removes every "load after" rule of Mod Mallet's own `plugins`
(`REMOVE_USERLIST_RULE`), sorts and answers `applied`. This takes
`load-last` back.

### remove-load-after

Removes the rule `plugin` after `after`, if it is there, sorts and answers
`applied`. This takes `load-after` back.

### sort-plugins

Asks Vortex to sort the plugins, as *Sort now* in its plugin list does
(`autosort-plugins`), and answers `applied`. LOOT keeps the rules in the
list.

### set-mod-enabled

The extension switches the mod on or off in the profile in use, as the
switch in Vortex's mod list does (`SET_MOD_ENABLED`, then `mods-enabled`),
and answers `applied`. Vortex then deploys, or asks to.

### set-plugins-enabled

The extension switches each plugin on or off in Vortex's list of plugins,
as the switch beside a plugin there does (`SET_PLUGIN_ENABLED`), and
answers `applied`. The list holds every plugin in the game's Data folder,
also those Vortex did not install, and Vortex writes the game's
`plugins.txt` from it: a plugin switched off there is no longer loaded, nor
the archives of its name. The extension then shows the list, narrowed to
the first plugin, as Vortex's own "show plugin" does (`show-main-page`
with `gamebryo-plugins`, then `SET_ATTRIBUTE_FILTER` on the column
`name`). Mod Mallet asks for this for a copy of a switched-off mod's plugin
that Vortex left behind, together with the plugins that build on it
([ADR 0073](../adr/0073-switched-off-mods-taken-out-through-vortex.md)).

### file-overrides

The extension adds the files, as full paths into the game's `Data` folder
(which is how Vortex's own editor of file conflicts keeps them), to the
`fileOverrides` of each mod in `leaveOut`, and takes them out of those of
each mod in `provide`, with `SET_FILE_OVERRIDE`; a mod's other overrides
stay. Vortex does not deploy a file that is in a mod's overrides. The
extension then emits `deploy-mods`, as Vortex's *Deploy* button does,
unless the request says `"deploy": false`. The user finds the overrides
among the mods' file conflicts in Vortex and can change them there (ADR
0054). Mod Mallet sends a decided duel's overrides without deploying and
asks for one deployment at the end (ADR 0115).

### deploy

The extension emits `deploy-mods`, as Vortex's *Deploy* button does, and
answers `deploying` at once, without waiting for the deployment to end.
It logs the end or the failure of the deployment in `extension.log`
(ADR 0115).

## A result

```json
{ "id": "18a1f3c2e4-2f4c", "ok": true, "code": "started" }
```

| `code` | Meaning |
|---|---|
| `started` | Vortex has begun; the user continues in Vortex. |
| `unknown-mod` | Vortex has no mod of that id for the game. |
| `archive-missing` | The archive the mod was installed from is gone. |
| `wrong-game` | Vortex is managing another game; `detail` names it. |
| `unsupported` | Another protocol version or an unknown action: usually an older extension still running in a Vortex that was not restarted. |
| `expired` | The request was older than a minute. |
| `installing` | Vortex was handed the archive (`install-archive`). |
| `applied` | Vortex made the change (`load-after`, `set-mod-enabled`, `set-plugins-enabled`, `file-overrides`, `load-last`, `stop-load-last`, `remove-load-after`, `sort-plugins`). |
| `deploying` | Vortex has begun to deploy (`deploy`). |
| `not-allowed` | The archive is not a zip in the patches folder, or not there; `detail` says which. |
| `failed` | Something else; `detail` says what. |

Mod Mallet puts these into words for the user in their language. The
extension's own texts are only for Vortex's notification area.

An extension ignores fields of a request it does not know. So Mod Mallet
does not send `reinstall-mod` with `tick` to an extension older than
0.6.0, nor with `untick` to one older than 0.10.0, as `status.json`
names it; it answers `unsupported` itself, and the window offers the
update or the restart of Vortex.
