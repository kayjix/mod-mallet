<p align="center">
  <img src="docs/images/mal.svg" alt="Mal the Rubber Mallet, the mascot of Mod Mallet" width="140">
</p>

<h1 align="center">Mod Mallet</h1>

<p align="center">
  <strong>Fix your Skyrim modding.</strong>
</p>

<p align="center">
  <a href="LICENSE">GPL-3.0-or-later</a> · Windows · Skyrim Special Edition
  with Vortex · pre-release
</p>

---

## Your situation

You installed a lot of mods. Now the game crashes now and then, and it does
not look the way you wanted. Two mods build in the same spot, a face looks
wrong, a character no longer reaches their bed. Somewhere among a few hundred
mods something does not fit, but which one?

<p align="center">
  <img src="docs/assets/readme/in-game.jpg" alt="In the game, outside Whiterun's stables: the gate of JK's Whiterun's Outskirts runs straight through the pavilion of Lux Via" width="760">
  <br>
  <em>Outside Whiterun: JK's Whiterun's Outskirts puts its gate right through
  Lux Via's pavilion.</em>
</p>

## What Mod Mallet does

Mod Mallet reads your setup, shows you what does not fit and where, and lets
you decide. Your decisions go into a small patch that Vortex installs like
any other mod. Switch it off and everything is as before.

<p align="center">
  <img src="docs/assets/readme/app.jpg" alt="Mod Mallet's Map collisions page: a list of places on the left, the decision bar on top and the place in 3D" width="900">
</p>

One click on **Fix my Skyrim** takes everything that is safe. Want to decide
yourself? Go through it step by step, or just name the place that bothers you.

## Two mods, one place

Two mods change the same town, and both put a house, a gate or a bridge where
the other already has one. Mod Mallet finds every such spot and shows it in
3D. You keep one mod's version, both, or the original game, and what you do
not keep is hidden by the patch. If you like both, move one of them a little
instead.

| Before | After |
|---|---|
| <img src="docs/assets/readme/whiterun-gate-before.jpg" alt="Whiterun's stables in Mod Mallet: JK's gate post stands inside Lux Via's pavilion"> | <img src="docs/assets/readme/whiterun-gate-after.jpg" alt="The same place after the decision: Lux Via's pavilion stands free"> |
| JK's gate post stands inside Lux Via's pavilion. | Lux Via kept, JK's gate moved a little. |

Where two mods rebuild a whole place, Mod Mallet decides it as one: keep one
side and everything of the other goes, and what it took from the game comes
back.

| Before | After |
|---|---|
| <img src="docs/assets/readme/bridge-marked.jpg" alt="The bridge at Honningbrew Meadery: JK's guard towers, marked, stand inside Lux Via's wooden bridge"> | <img src="docs/assets/readme/bridge-after.jpg" alt="The same bridge after keeping JK's Whiterun's Outskirts: one bridge, nothing inside each other"> |
| Honningbrew Meadery: JK's towers stand inside Lux Via's bridge. | JK's Whiterun's Outskirts kept: one bridge. |

## Pick the parts, not the whole mod

Two mods bring their own version of the same face, tree or texture, and the
game shows only one. You do not have to choose one mod over the other: look
at both versions side by side and pick, file by file, what you like.

| Faces | Trees |
|---|---|
| <img src="docs/assets/readme/compare-faces.jpg" alt="The same character's face from two mods, side by side"> | <img src="docs/assets/readme/compare-trees.jpg" alt="The same pine tree from Skyrim 202X and from Happy Little Trees"> |

## Paths for characters

Characters walk on invisible paths. When a later mod replaces a building's
paths, the doors, beds and seats another mod added can be out of reach. Mod
Mallet finds those places, shows what is lost and puts the paths back, or
lays them anew.

| As in the game now | With the repair |
|---|---|
| <img src="docs/assets/readme/paths-game.jpg" alt="Solitude's Temple of the Divines: places characters cannot reach, marked with yellow rings"> | <img src="docs/assets/readme/paths-repair.jpg" alt="The same temple with the repair: the missing paths in green reach the places again"> |
| Temple of the Divines: the rings are places nobody reaches. | With the repair, the paths reach them again. |

**And more:** crash reports read and pointed at the mods they name, mods left
behind after you removed one, script extender plugins a game update switched
off, the tools your setup needs. Everything it can report is in the
[finding catalog](docs/src/reference/findings.md).

## The link to Vortex

A scan only reads. When a decision needs Vortex (install the patch, reinstall
a mod with other options), Mod Mallet asks Vortex through a small extension,
and only after you pressed the button. Mod Organizer 2 is read too; there the
changes are steps you take yourself.

## What it does not do

- **It changes nothing on its own.** Every change goes through your mod
  manager, and only when you click.
- **It is not a mod manager.** Vortex keeps installing and sorting your mods.
- **It is not a plugin editor.** It writes only its own small plugins and
  never changes another mod's. For more, use xEdit or the Creation Kit.
- **It never touches your mods.** What it makes is a mod of its own that you
  can switch off.
- **It stays on your computer.** No account, no telemetry.

## Where it stands

Mod Mallet is in development (version 0.29.0) and has no release to download
yet. **What it writes has not been tried in the game yet**, so keep your own
backup. It is built for Skyrim Special Edition with Vortex; other Bethesda
games are found and get the checks their files allow
([which game gets what](docs/src/product/games.md)). The app speaks English
and German.

<details>
<summary><strong>Building it yourself</strong></summary>

You need [Rust](https://rustup.rs) and [Node.js](https://nodejs.org) 22 or
newer, and on Windows the Visual Studio Build Tools. Details are in
[Development setup](docs/src/contributing/setup.md).

```text
npm install
npm run desktop -- dev              # the desktop app
cargo run -p mallet-cli -- scan     # the command line
cargo xtask ci                      # every check CI runs
```

</details>

## Documentation and contributing

The documentation is a book in [`docs/`](docs/src/SUMMARY.md): start with the
[vision](docs/src/product/vision.md) and the
[feature books](docs/src/features/README.md). Contributions are welcome; read
[CONTRIBUTING.md](CONTRIBUTING.md) first.

## License

Mod Mallet is free software under the
[GNU General Public License, version 3 or later](LICENSE).

Mod Mallet is not affiliated with Bethesda Softworks, Nexus Mods, the LOOT
project or the Rust Foundation. Pictures in this file show the game's and
mods' own content as Mod Mallet displays it; they belong to their authors.
