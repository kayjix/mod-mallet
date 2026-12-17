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

<!-- picture: the four problems from the intro (a fence through a house, a roof in the air, a bridge built twice, a guard at a wall) as four small crops of real spots, each marked as Mod Mallet shows it -->

## Find, understand, fix

| Find | Understand | Fix |
|---|---|---|
| The overview gives your setup a health score with a verdict (*Playable*, *Playable, but the quality suffers*, *Crashes likely*) and a forecast: what it is now, what it could be after one click, and what it could be with your help. Search (Ctrl+K) finds places, mods, objects, files and findings. | See it where it is: on the map, in 3D up close, as both mods' versions of the same place, or side by side in every mod that changes a thing. Every finding says in a sentence why it matters in the game. | Keep one mod's version of a place, move an object a little, mend the paths characters walk, or let Vortex reinstall a mod with the right options. |

There are two ways in, and you can switch between them at any time:

- **Fix my Skyrim** asks which patch the work goes into, then goes through
  your setup step by step and takes what is safe in one run. It starts
  only after you read and tick a warning, and one button takes the whole
  run back. Prefer to decide yourself? *Guided* asks one question per pair
  of mods and area, so a large setup asks a few dozen questions instead of
  hundreds.
- **Just fix one thing** is for when something bothers you in the game: tell
  Mod Mallet where (Ctrl+K finds a place, a mod or an object) and it opens
  that place with everything going on there.

<p align="center">
  <img src="docs/assets/readme/overview.jpg" alt="The overview: a health score with its verdict, the things that lower it most, and a tile for each page" width="900">
</p>

<!-- picture: the overview as it is now, with the greeting, the health ring,
the forecast, the two cards Fix my Skyrim and Just fix one thing, and the
tiles of what waits -->

Under the cards, a few tiles say what waits for you: places where you
choose how it looks, pairs of files to choose between, paths to check, and
places to check in the game. Everything else that is open is one click
away.

## What you see

**The land in 3D.** Every place of the game and of your mods on the game's
own land and level of detail, with the mountains where they are. A switch
puts names on the places, on everything, or on nothing.

<p align="center">
  <img src="docs/assets/readme/relief.jpg" alt="The 3D relief of Skyrim from above, with the names of its places" width="900">
</p>

**Up close.** Come closer and the objects themselves appear, as the game
places them.

<p align="center">
  <img src="docs/assets/readme/up-close.jpg" alt="Whiterun up close in 3D, with the houses, walls and trees of the game and of mods" width="900">
</p>

### Map collisions: where two mods build in the same place

Often two mods change the same town and both put a house, a tree or a door
where the other already has one. Neither mod is broken, and no mod manager
shows it. *Map collisions* finds every such spot, shows it in 3D and lets
you decide what stays. The patch then hides the rest while the game runs.

The decision is a duel: the first mod's choice on the left, the second mod's
on the right, and *Both* and *Original game* between them. Under it each mod
has its own column with what it brings there. Pick an object and the magic
wand takes along what belongs to it (a gate with its torches and lanterns,
a house with its furniture); a knob beside the wand sets how much it takes,
and you can look at it before anything is hidden. Where something is needed
by the game, or characters walk on it, Mod Mallet says so and leaves it
standing unless you say otherwise. Spots you want to come back to can be
pinned.

With the markings on you see what each mod brings and, in red, what the
patch would hide; without them, the place as it looks in the game.

| With markings | As in the game |
|---|---|
| <img src="docs/assets/readme/pavilion-marked.jpg" alt="A pavilion at Whiterun's stables: the roof of one mod in blue, the posts of another in orange, a pole in red that the patch would hide"> | <img src="docs/assets/readme/pavilion-plain.jpg" alt="The same pavilion without markings, as it looks in the game"> |

<!-- picture: the new decision duel of Map collisions with the two mod
columns, as it looks now -->

**When two mods built the same thing.** At Honningbrew Meadery, JK's
Whiterun's Outskirts and Lux Via each build their own bridge over the same
creek. Mod Mallet sees that as one passage, not as a hundred small
collisions: look at each mod's version, keep the one you like, and what
stands on the other one goes with it. Choosing *Original game* brings back
the game's own version of what a mod had changed.

| JK's Whiterun's Outskirts | Lux Via |
|---|---|
| <img src="docs/assets/readme/passage-first-mod.webp" alt="Honningbrew Meadery in Mod Mallet: the bridge as JK's Whiterun's Outskirts builds it, with the passage's three choices above"> | <img src="docs/assets/readme/passage-second-mod.webp" alt="The same bridge as Lux Via builds it, with its roofed sections"> |

<!-- picture: a spot of the kind "a roof floating in the air" or "a fence
through a house" from Map collisions -->

**Move apart instead of hiding.** For objects that stand inside each other
(two boats in a harbour, say), Mod Mallet can move one side a little instead
of hiding it. It offers a few variants (nearest free place, to the left, to
the right, turned), shows each in 3D and says how well it fits. What stands
on the moved thing goes along: the places and characters on a boat's deck
move with the boat, and the paths come along too. You can also pick a gate
and move the whole group a few steps with the keyboard.

<!-- picture: Solitude harbour before and after moving a boat apart -->

### Asset collisions: which version of a file

Two mods often bring their own version of the same texture, mesh or face,
and the game shows only one. *Asset collisions* lists the pairs of mods that
disagree about files and shows both versions side by side, turning in the
light. On the *Mod vs. mod* tab you decide pair by pair; on *Favourites* you
put the mods you like best at the top once, and in every pair the higher
one wins. Mod Mallet also notices what you tend to keep and offers it as a
suggestion, never on its own.

| Faces | Trees |
|---|---|
| <img src="docs/assets/readme/compare-faces.jpg" alt="The same character's face from BruvRamm's Vanilla NPC Overhaul and from Cutting Room Floor"> | <img src="docs/assets/readme/compare-trees.jpg" alt="The same pine tree from Skyrim 202X and from Happy Little Trees"> |

### Paths: where characters walk

The game's characters find their way over invisible nets of triangles laid
over the ground, floors and decks. Hide a pier and characters walk on air;
let a later mod replace a building's paths and a door or a forge another mod
added can be out of reach, and nobody tells you. The *Paths* page does.

- **Broken paths** are listed place by place in plain words: what characters
  lose, such as a door, a bed or a place of work. Windhelm's Palace of the
  Kings is the reference case: a mod rebuilt the palace, another replaced
  the paths of the same floor, and the upper floor was out of reach.
- **Repair.** Where a check shows it is safe, Mod Mallet grafts the missing
  paths back in so the people of the palace reach their beds and seats again.
  *Repair all safe* lists them, with what each one reaches again, and you
  tick what you want. A switch shows the paths as the game has them now or
  with the repair.
- **Laid anew.** Where two mods' paths lie over each other, or cannot simply
  be put together, Mod Mallet can lay the paths of that place anew from the
  world as your patch leaves it, and for a building or a deck that a mod
  placed without any paths it can build some. It rates the result *good*,
  *okay* or *experimental*, reads the written patch back to check it, and
  keeps it only when you say so. Since 0.9.0 the generator lays fewer
  triangles, no longer takes steep slopes for floor and leaves out tiny
  slivers; it is still an experiment.
- **Moves and hidden objects** take their paths along: paths are cut around
  what you hide and carried with what you move.
- **By hand.** Small checked edits (join two pieces, block one, fill a gap,
  attach paths to a door) for what the rest cannot do.

<p align="center">
  <img src="docs/assets/readme/paths-broken.webp" alt="The Paths page: places where characters lost their way, Windhelm's Palace of the Kings selected, its upper floor's paths shown in 3D" width="900">
</p>

<!-- picture: the same place with the repair shown (As in the game now /
With the repair) -->
<!-- picture: a place whose paths were built or laid anew, with its quality
chip (good / okay / experimental) -->

### The patch: what Mod Mallet gives to Vortex

Everything you decide goes into one patch, and you can keep several. The
*Patch* page shows where it stands (in the game, not in the game yet,
switched off) with one button to install or update it in Vortex, and four
numbers: objects hidden, objects moved, paths repaired, file choices. Tiles
beside the list sort the decisions, say where two patches disagree, and
show what writing the plugin proved when it read it back.

Nothing Mod Mallet writes is proven until someone stood there in the game,
so the patch comes with a **check in the game** list: for each place the
command to jump there, what to look for, and *Fine* or *Not fine*. A place
that is not fine can be taken back with one click. Below the patch's own
places, an optional group of five fixed *test places* (Solitude harbour,
Rift Retreat, Windhelm's palace, Raven Rock, Honningbrew Meadery) gives you
somewhere to try Mod Mallet's work in the game even when your own patch is
still empty.

<!-- picture: the Patch page with the status card, the tiles and the check
list -->

### Mods, crashes and the toolbox

**Which mod causes the trouble.** The *Mods* page lists your mods like a mod
manager and, for each, how many places and other mods it clashes with, how
far it is spread over the world and which paths it breaks. Open a mod in
the side panel: for a troublemaker there are three ways out, each with a
preview: remove it, slim it down to what clashes with nothing, or let it
win.

<!-- picture: the Mods page with a mod's Trouble tab and the three ways out -->

**When you take a mod out.** Removed Open Cities because it fought with your
city mods? Its patches stay behind in other mods and crash the game at
start. Mod Mallet lists every one and has Vortex reinstall each mod with
the patch left out, keeping all your other choices.

**Crashes.** When a crash logger is installed, Mod Mallet reads its recent
reports and says which mods they point at, and how sure that is. It also
notices when the game or a script extender was updated and which mods no
longer fit.

**Toolbox.** The script extender, the Address Library, the Visual C++
runtime, 7-Zip and Mod Mallet's own link into Vortex: the toolbox says
which of them your setup needs, whether they are there, and offers one
thing to do for each.

**And more.** Doors two mods put on top of each other, script extender
plugins a game update switched off, installer options you missed, characters
with dark faces, meshes made for the 2011 Skyrim, missing textures, plugins
LOOT warns about. Everything Mod Mallet can report is in the
[finding catalog](docs/src/reference/findings.md). And Mal, the rubber mallet
in the corner, taps you on the shoulder when something is still open. You
can send Mal away in the settings.

### Small extras

- **Achievements.** About two dozen small ones with funny titles, a quiet
  toast when you earn one, and a list in the settings. They are kept on
  your computer.
- **Mallet skins.** Eight looks for Mal and the logo's mallet: three are
  free, five are unlocked by achievements.
- **Steam achievements (optional).** One friendly line on the overview says
  how many of the game's Steam achievements you have. It is off until you
  switch it on, reads only Steam's own files on your computer, and sends and
  unlocks nothing.
- **Something hidden.** Mal hides something. Whoever finds it can try to
  beat their own best.
- **Debug tab.** When something goes wrong, the settings show the ends of
  the logs, the last problems and the versions, can test the link to Vortex,
  and copy a report with names taken out.

## The link to Vortex

A scan only reads: the list of mods comes from the state file that the
Vortex extension keeps up to date, or from Vortex's own hourly backup,
whichever is newer. Mod Mallet never opens Vortex's database and never
writes into Vortex's data. When a decision needs Vortex to do something
(install the patch, reinstall a mod with other options, switch a mod or
plugin off, let one file win over another), Mod Mallet asks Vortex through
a small extension of its own, and Vortex does it, as if you had clicked it
there, but only after you pressed the button. The extension is installed
only when you ask for it, and only into Vortex's own plugin folder. Without
it, Vortex's actions cannot be run and the window offers to install the
extension (or to update it, or to restart Vortex if it still runs an older
one). Only Mod Organizer 2 gets the steps as instructions to follow by
hand, because Mod Mallet cannot ask it for anything.

## What it does not do

- **It changes nothing on its own.** A scan only reads. Every change goes
  through your mod manager, and only when you click (in *Fix my Skyrim* the
  click is the one that starts the run, after its warning).
- **It is not a mod manager.** Vortex keeps downloading, installing,
  enabling and sorting your mods.
- **It is not a plugin editor.** The only plugins it writes are its own,
  each for one narrow purpose (objects moved, paths repaired, doors merged).
  It never changes another mod's plugin. For anything beyond that you need
  xEdit or the Creation Kit.
- **It is not a game viewer.** It draws a place so you can decide about it,
  not to look like the game: no characters, weather or lighting. The game
  shows how a place really looks.
- **It is not the Creation Kit's navmesh tool.** It mends and lays paths
  only where its own decisions or two mods' conflicts require it, and
  leaves out cover, ledge and jump links.
- **It never touches your mods.** What Mod Mallet makes is a mod of its own
  that you can switch off.
- **It stays on your computer.** No account, no telemetry. A report you
  share leaves out who and where you are.

## Where it stands

Mod Mallet is in development (version 0.9.0) and has no release to
download yet. **What it writes into the game has not been tried in the game
yet:** not the patch, the moved objects, the repaired and newly laid paths,
nor the file choices it hands to Vortex. The paths it lays anew or builds
are an experiment, and so is moving objects apart. Nothing of *Fix my
Skyrim* has met a real Vortex yet either. Keep your own backup.

- **Skyrim Special Edition and Enderal SE with Vortex** are what it is built
  for.
- **Skyrim (2011), Skyrim VR, Fallout 4, Fallout 4 VR, New Vegas, Fallout 3,
  Oblivion and Oblivion Remastered** are found and get the checks their
  files allow; [what works for which game](docs/src/product/games.md).
- **Mod Organizer 2** is read as the second mod manager; changes become
  steps you take in it. This is untested with a real Mod Organizer setup.
- **It scans again by itself** when your setup changed and has been quiet
  for a few seconds, and then reads only what the change touches. You can
  set it to ask first, or off.

The app speaks English and German, and has a light and a dark look.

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
