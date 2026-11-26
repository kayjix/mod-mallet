<p align="center">
  <img src="docs/images/mal.svg" alt="Mal the Rubber Mallet, the mascot of Mod Mallet, hitting a gear again and again" width="170">
</p>

<h1 align="center">Mod Mallet</h1>

<p align="center">
  <strong>Find out why your modded game crashes or looks wrong, decide what to
  do about it where you can see it, and fix it without breaking anything.</strong>
</p>

<p align="center">
  <a href="LICENSE">GPL-3.0-or-later</a> · Windows · Skyrim Special Edition
  with Vortex · pre-release
</p>

<p align="center">
  <img src="docs/images/screenshot-overview.webp" alt="Mod Mallet's Overview page: a health score of 55 of 100, 'Crashes likely', and the four things that lower it most, each with a button to the tasks" width="900">
</p>

---

You installed a lot of mods. Now the game crashes now and then, and it does
not look the way you wanted: a fence runs through a house, a rock floats in
the air, a road turns into a different style halfway. Somewhere among a few
hundred mods something does not fit, but which one, and why?

**Mod Mallet reads your setup, tells you in plain words what is wrong and why
it matters in the game, lets you decide each problem where you can see it,
and has your mod manager carry that out, in a way you can undo.** It works
next to the tools you already use, Vortex and LOOT, instead of replacing
them.

It is for people who install mods, often as big collections, and who have
never opened xEdit or the Creation Kit. It is also for people who put
collections together or help others, and who want to know that what they
bundle works together.

## What it does today

Mod Mallet is a desktop app. Its sidebar is the table of contents of what it
does. (The pictures on this page come from the app's built-in demo data, not
from a real setup.)

### Overview

The home of the game you are looking at: a health score with a verdict
("Crashes likely"), the four things that lower it most, what changed since
the last scan (for example after a game update), and a tile for every page
below.

### Tasks

Everything that is wrong, in one list, crash risks first. Every row says in
a sentence what happened and what to do, with the button that does it: your
mod manager reinstalls a mod with the options it missed, switches a mod or a
plugin on or off, or opens the mod's page. What is optional is kept apart,
and anything can be set aside.

<p align="center">
  <img src="docs/images/screenshot-tasks.webp" alt="The Tasks page: tiles by category above a list that starts with what can crash the game, each row with a short sentence and a button" width="900">
</p>

### Step by step

If you would rather be led: five steps, from the installation through the
assets and the world map to the collisions and a report. Each step says what
is at stake and remembers how far you got.

<p align="center">
  <img src="docs/images/screenshot-step-by-step.webp" alt="The Step by step page: a strip of five steps, a note that Mod Mallet decides, Vortex carries it out and the game shows it, and the list of mods and installers to check" width="900">
</p>

### Map collisions

Where two mods build in the same place, the spot opens in 3D, right where it
is. You see what each mod brings, pick what stays, and Mod Mallet builds a
small patch of its own that hides the rest. Where characters walk, it warns
before a choice would leave them standing on thin air. Several places that
belong together, say a house built twice, are decided as one.

<p align="center">
  <img src="docs/images/screenshot-map-collisions.webp" alt="The Map collisions page: a list of places by region, the spot Old Town Mill with the two mods that build there, and a 3D view of the place below" width="900">
</p>

### Asset collisions

The same face, mesh or texture from several mods, side by side and turning
in the light, so that you choose the version you like. Other files can be
compared too.

### Patch

What you decided anywhere in Mod Mallet goes into a patch: a separate mod
that Vortex installs and that you can switch off at any time. You can keep
several, and each says what it decides.

### Map

The game's world as a map and in 3D, on its own land and level of detail,
with the places of the game and of your mods and the spots where they
collide.

### Assets

A catalogue of the game's things (characters, weapons, armour and clothes,
items) with every version a mod brings, so that you see what the game really
shows.

### Mods

Your mods listed like in a mod manager, with their versions and their
problems; a mod opens to its findings, collisions and the mods that need it.

### Toolbox

What your setup needs besides its mods, such as the script extender, the
Address Library, LOOT or the Vortex link, with whether each is in place and a
button where Mod Mallet can help.

### Settings

Language (English and German), light or dark, where Mod Mallet looks for your
setup, what it has learned from your choices, and the version.

### Mal

A small rubber mallet waits in a corner. It notices when you keep choosing
the same mod and offers to do it for the conflicts still open, with one undo
for all of them. Mal never stands in the way, and a click opens it only when
you want.

Everything Mod Mallet can report, from script extender plugins the game
switched off to missing textures, is in the
[finding catalog](docs/src/reference/findings.md).

## What it does not do

- **A scan only reads.** Mod Mallet changes nothing on its own. Every change
  goes through your mod manager, and only when you ask for it.
- **It is not a mod manager.** Vortex keeps downloading, installing, enabling
  and sorting your mods.
- **It never touches your mods.** What Mod Mallet makes lives in separate
  mods that you can switch off. It edits no other mod's plugin.
- **It is not a plugin editor, a navmesh generator or a game viewer.** It
  draws a place so that you can decide about it, not to look like the game;
  anything beyond that is xEdit's or the Creation Kit's work.
- **It stays on your computer.** No account, no telemetry.

The full list is in [Vision and non-goals](docs/src/product/vision.md).

## Games and mod managers

- **Skyrim Special Edition** is what Mod Mallet is built and tested with, and
  has every feature. Enderal Special Edition is read the same way.
- **Skyrim (2011), Skyrim VR, Fallout 4, Fallout 4 VR, Fallout 3, New Vegas,
  Oblivion and Oblivion Remastered** are found and get the checks that their
  file formats allow. [What works for which game](docs/src/product/games.md)
  says it feature by feature.
- **Vortex** is the mod manager Mod Mallet is designed around, through a small
  Vortex extension.
- **Mod Organizer 2** is read as well; instead of acting, Mod Mallet gives
  instructions there. Its support is basic.

## Where it stands

Mod Mallet is in development and has no release to download yet. See the
[roadmap](docs/src/product/roadmap.md) for what is done and what comes next,
and the [change log](CHANGELOG.md) for what changed in each version.

## Building and running it

You need [Rust](https://rustup.rs) and [Node.js](https://nodejs.org) 22 or
newer, and on Windows the Visual Studio Build Tools. Details are in
[Development setup](docs/src/contributing/setup.md).

```text
npm install
cargo xtask app                     # build the desktop app and start it
npm run desktop -- dev              # the same with live reload
cargo run -p mallet-cli -- scan     # the command line, without the window
cargo xtask ci                      # every check CI runs
```

To only look at the pages, `npm run dev --workspace apps/desktop` opens the
frontend in a browser with made-up data. That is how the pictures above were
made.

## Documentation

The documentation is a book in [`docs/`](docs/src/SUMMARY.md); build and open
it with `cargo xtask docs --open`. Good places to start:

- [Vision and non-goals](docs/src/product/vision.md): what Mod Mallet is for
  and what it will not become.
- [The journey through the app](docs/src/product/journey.md): the pages and
  what each is for.
- [Architecture overview](docs/src/architecture/overview.md): how the code is
  organised.
- [Decisions](docs/src/adr/README.md): why it is organised that way.

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first.

## License

Mod Mallet is free software under the
[GNU General Public License, version 3 or later](LICENSE).

Mod Mallet is not affiliated with Bethesda Softworks, Nexus Mods, the LOOT
project or the Rust Foundation.
