<p align="center">
  <img src="docs/images/mal.svg" alt="Mal the Rubber Mallet, the mascot of Mod Mallet" width="150">
</p>

<h1 align="center">Mod Mallet</h1>

<p align="center">
  <strong>Find out why your modded Skyrim crashes or looks wrong, and fix it
  without breaking anything.</strong>
</p>

<p align="center">
  <a href="LICENSE">GPL-3.0-or-later</a> · Windows · Skyrim Special Edition
  with Vortex · pre-release
</p>

<p align="center">
  <img src="docs/assets/readme/map.jpg" alt="Mod Mallet's map of Skyrim: the game's own land, its places and those mods add, and the spots where objects of different mods collide" width="900">
</p>

---

You installed a lot of mods. Now the game crashes now and then, and it does
not look the way you wanted: a fence runs through a house, a roof floats in
the air, a bridge is built twice on top of itself, a guard walks into a wall.
Somewhere among a few hundred mods something does not fit, but which one,
and why?

<p align="center">
  <img src="docs/assets/readme/in-game.jpg" alt="In the game, outside Whiterun: the post of one mod's gate with its banner runs straight through the pavilion of another mod" width="700">
  <br>
  <em>Outside Whiterun: one mod's gate runs through another mod's pavilion.
  Further down you see the same spot in Mod Mallet.</em>
</p>

Mod Mallet reads your setup, tells you in plain words what is wrong and why
it matters in the game, shows it to you where it is, and lets you decide.
Your decisions go into a small patch that Vortex installs like any other
mod. Switch it off and everything is as before.

## Find, understand, fix

| Find | Understand | Fix |
|---|---|---|
| One list of what is wrong, crash risks first, each in a sentence you can read without knowing modding tools. The overview says what to do next; search (Ctrl+K) finds places, mods, objects, files and findings. | See it where it is: on the map, in 3D up close, as both mods' versions of the same place, or side by side in every mod that changes a thing. | Keep one mod's version of a place, move an object a little, mend the paths characters walk, or let Vortex reinstall a mod with the right options. *Fix my Skyrim* asks a few questions and then does every step in one run, which one button takes back. |

<p align="center">
  <img src="docs/assets/readme/overview.jpg" alt="The overview: a health score with its verdict, the things that lower it most, and a tile for each page" width="900">
</p>

## What you see

**The land in 3D.** Every place of the game and of your mods on the game's
own land and level of detail, with the mountains where they are.

<p align="center">
  <img src="docs/assets/readme/relief.jpg" alt="The 3D relief of Skyrim from above, with the names of its places" width="900">
</p>

**Up close.** Come closer and the objects themselves appear, as the game
places them.

<p align="center">
  <img src="docs/assets/readme/up-close.jpg" alt="Whiterun up close in 3D, with the houses, walls and trees of the game and of mods" width="900">
</p>

**Where two mods collide.** A collision opens right where it is. With the
markings on, you see what each mod brings and, in red, what the patch would
hide; without them, the place as it looks in the game.

| With markings | As in the game |
|---|---|
| <img src="docs/assets/readme/pavilion-marked.jpg" alt="A pavilion at Whiterun's stables: the roof of one mod in blue, the posts of another in orange, a pole in red that the patch would hide"> | <img src="docs/assets/readme/pavilion-plain.jpg" alt="The same pavilion without markings, as it looks in the game"> |

**When two mods built the same thing.** At Honningbrew Meadery, JK's
Whiterun's Outskirts and Lux Via each build their own bridge over the same
creek. Mod Mallet sees that as one passage, not as a hundred small
collisions: look at each mod's version, keep the one you like, and what
stands on the other one goes with it.

| JK's Whiterun's Outskirts | Lux Via |
|---|---|
| <img src="docs/assets/readme/passage-first-mod.webp" alt="Honningbrew Meadery in Mod Mallet: the bridge as JK's Whiterun's Outskirts builds it, with the passage's three choices above"> | <img src="docs/assets/readme/passage-second-mod.webp" alt="The same bridge as Lux Via builds it, with its roofed sections"> |

**Move instead of hide.** Two mods want the same corner? Pick a gate with
its torches and lanterns, wave the magic wand to take along what belongs to
it, and move the whole group a few steps with the keyboard. Characters'
paths come along.

**Where characters walk.** A mod that rebuilds a palace and a mod that
replaces the same floor's paths without knowing it: the upper floor is
suddenly out of reach, and nobody tells you. Mod Mallet does. It shows
what is lost, and where it is safe it grafts the missing paths back in, so
the people of Windhelm's Palace of the Kings reach their beds and seats
again.

<p align="center">
  <img src="docs/assets/readme/paths-broken.webp" alt="The Paths page: places where characters lost their way, Windhelm's Palace of the Kings selected, its upper floor's paths shown in 3D" width="900">
</p>

Where mods' paths cannot simply be put together, Mod Mallet can lay the
paths of that place anew from the world as your patch leaves it, rate the
result *good*, *okay* or *experimental*, read the written patch back to
check it, and keep it only when you say so.

**Which mod causes the trouble.** Each mod gets a report: how many places
and other mods it clashes with, how far it is spread over the world, which
paths it breaks. For a troublemaker there are three ways out, each with a
preview: remove it, slim it down to what clashes with nothing, or let it win.

**Side by side.** Faces, meshes and textures as each mod that changes them
has them, turning in the light, so you can choose the version you like.

| Faces | Trees |
|---|---|
| <img src="docs/assets/readme/compare-faces.jpg" alt="The same character's face from BruvRamm's Vanilla NPC Overhaul and from Cutting Room Floor"> | <img src="docs/assets/readme/compare-trees.jpg" alt="The same pine tree from Skyrim 202X and from Happy Little Trees"> |

**When you take a mod out.** Removed Open Cities because it fought with your
city mods? Its patches stay behind in other mods and crash the game at
start. Mod Mallet lists every one and has Vortex reinstall each mod with
the patch left out, keeping all your other choices.

**Crashes.** When a crash logger is installed, Mod Mallet reads its recent
reports and says which mods they point at, and how sure that is.

**And more.** Doors two mods put on top of each other, script extender
plugins a game update switched off, installer options you missed, characters
with dark faces, meshes made for the 2011 Skyrim, missing textures, plugins
LOOT warns about. Everything Mod Mallet can report is in the
[finding catalog](docs/src/reference/findings.md). And Mal, the rubber mallet
in the corner, taps you on the shoulder when something is still open.

## What it does not do

- **It changes nothing on its own.** A scan only reads. Every change goes
  through your mod manager, and only when you click.
- **It is not a mod manager.** Vortex keeps installing, enabling and sorting
  your mods.
- **It never touches your mods.** What Mod Mallet makes, a patch with a
  plugin of moves and one of paths, is a mod of its own that you can switch
  off.
- **It stays on your computer.** No account, no telemetry. A report you
  share leaves out who and where you are.

## Where it stands

Mod Mallet is in development (after version 0.7.0) and has no release to download
yet. **What it writes into the game has not been tried in the game yet:**
not the patch, the moved objects, the repaired and newly laid paths, nor
the file choices it hands to Vortex. Treat the paths it lays anew as an
experiment, and keep your own backup.

- **Skyrim Special Edition and Enderal SE with Vortex** are what it is built
  for.
- **Skyrim (2011), Skyrim VR, Fallout 4, Fallout 4 VR, New Vegas, Fallout 3,
  Oblivion and Oblivion Remastered** are found and get the checks their
  files allow; [what works for which game](docs/src/product/games.md).
- **Mod Organizer 2** is read as the second mod manager; changes become
  steps you take in it.
- **It scans again by itself** when your setup changed and has been quiet
  for a few seconds, and then reads only what the change touches. You can
  set it to ask first, or off.

The app speaks English and German.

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

## Documentation

The documentation is a book in [`docs/`](docs/src/SUMMARY.md); build and open
it with `cargo xtask docs --open`. Good places to start:

- [Vision and non-goals](docs/src/product/vision.md): what Mod Mallet is for
  and what it will not become.
- [Feature books](docs/src/features/README.md): how each part of the app
  works now.
- [Architecture overview](docs/src/architecture/overview.md) and the
  [decision log](docs/src/adr/README.md): how the code is organised, and why.

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first.

## License

Mod Mallet is free software under the
[GNU General Public License, version 3 or later](LICENSE).

Mod Mallet is not affiliated with Bethesda Softworks, Nexus Mods, the LOOT
project or the Rust Foundation. Pictures in this file show the game's and
mods' own content as Mod Mallet displays it; they belong to their authors.
