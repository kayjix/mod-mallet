# Reference places

The tests use made-up plugins only: no game or mod file goes into the
repository. They cannot see everything a real setup does, and the 3D views
have more than once drawn things wrongly on the developer's setup although
every test passed (cities drawn twice, reduced roofs and ground over
streets). `cargo xtask reference-places` is the net for that: it reads the
real Skyrim Special Edition setup of the machine it runs on, at a few
places that went wrong before, and says what changed since the last time.

It only reads, like a scan. What it writes stays outside the repository.

## Running it

```powershell
cargo xtask reference-places
```

The game's folder is found as the app finds it; `--game-dir <folder>`
names it otherwise. The load order is the one in `plugins.txt`, and the
decided moves come from the app's settings.

The first run keeps its result as the baseline. Every later run compares
with it, prints what changed, and fails if anything did. When every change
is intended (a mod was installed, a fix changes what is drawn), keep the
new result as the baseline:

```powershell
cargo xtask reference-places --accept
```

Everything is kept in `%LOCALAPPDATA%\mod-mallet\dev\`:

| File | What it holds |
|---|---|
| `reference-places-baseline.json` | The baseline |
| `reference-places-last.json` | The last run |
| `reference-places-last.txt` | The last run, to read |

These files name the user's plugins; never copy them into the repository
or a fixture.

## What is looked at

The places, each read 1.5 cells around a point, as the views read a place
the camera is close to (`PLACES` in `xtask/src/reference_places.rs`):

- Windhelm, Candlehearth Hall
- Whiterun, Breezehome
- Whiterun, stables and gate
- Heljarchen and Nightgate Inn
- Heljarchen Hall
- Sky Haven Temple (in `KarthspireRedoubtWorld`)
- Honningbrew Meadery

For each it sums up what the engine gives a place up close
(`AreaReader::objects` with the models of the base objects, as
`area_objects` sends them):

- how many objects, by worldspace and by plugin, and how many cells of
  fine ground;
- objects drawn with a reduced model of the level of detail
  (`is_reduced_model`); up close in a city there should be none;
- spots where objects with the same model stand within 16 units of each
  other, and how many of these lie in different worldspaces (a city drawn
  twice); spots within one world are usually duplicates a mod made;
- the blocks of the game's level of detail that reach into the square, by
  level;
- the objects there that the user's decisions move.

What the window does with this (which reduced objects of the level of
detail it cuts, where the moves are drawn) is not run: the summary checks
what the window is given.

## When it runs

The coordinator of a round runs it before handing the user a build, after
`cargo xtask ci`, and reads every change it prints. A change nobody meant
is a regression to fix before the build goes out; an intended one is kept
with `--accept`.

## The benchmark of the generator

The generator that builds paths ([Paths characters walk](../features/paths.md),
`navmesh_repair/build.rs`) is measured on the game's own cells, so that a
change to it shows as better or worse in numbers. After the places above,
`reference-places` runs `mallet_engine::navmesh_benchmark` and prints a
block per cell. Skip it with `--no-navmesh` (it reads the game's plugins
and takes about twenty seconds).

It reads **the game's own plugins only** (`AreaReader::official_only`), so
mods installed do not change the numbers; models that the game folder holds
as loose files still count. The cells (`benchmark_places` in
`xtask/src/reference_places.rs`):

- Whiterun, the city: Tamriel 5,-2;
- Whiterun, stables and gate: Tamriel 4,-3;
- Whiterun, the plains east of the gate: Tamriel 6,-2;
- Riverwood: Tamriel 7,-3;
- Breezehome, a small house: the interior `WhiterunBreezehome`.

Each is run twice:

- **from scratch**: the generator is given the models and the land and none
  of Bethesda's paths, as for a cell a mod made without any. The generator
  only lays paths joined to paths that are there, so today it lays nothing
  and every place scores 0. This line is the one meant to rise once new
  meshes can be made (the benchmark takes whatever meshes the generator
  makes, `generated_meshes`).
- **regrown**: the paths in the middle of the cell (half its side; inside,
  the middle half of what the mesh covers) are cut out of Bethesda's, the
  objects standing there are handed over as new ones, and what it lays
  joins what is left. This shows what the generator does today.

What is measured, against Bethesda's mesh of the same square
(`crates/mallet-analysis/src/navmesh_quality.rs`):

| Number | Meaning |
|---|---|
| triangles | generated of Bethesda's, in the square |
| area | ground covered by the generated paths over ground covered by Bethesda's (1 is the same amount) |
| overlap | intersection over union on a grid of 32-unit columns, a column counting as the same where heights differ by at most 40 (one step) |
| walls | mean distance between the edges that end the paths (walls, drops) of both, both ways, in game units; each at most 256 |
| reach | doors and map markers the game's paths reach that the generated paths reach too (`reach_spots`: from where the paths lead out into the world) |
| score | 0 to 100: overlap 50 %, walls 25 % (nothing at 128 units apart or more), reach 25 %; a part that cannot be measured (no walls, no doors or markers there) is left out and the rest counts in full |

The numbers on the reference machine when the benchmark was added (the
generator's algorithm unchanged), from scratch 0.0 everywhere; regrown:

| Place | Score | Overlap | Area | Walls | Reach |
|---|---|---|---|---|---|
| Whiterun, the city | 45.0 | 0.27 | 0.42 | 95 | 3/3 |
| Whiterun, stables and gate | 45.4 | 0.29 | 0.34 | 96 | 4/4 |
| Whiterun, plains east of the gate | 18.5 | 0.12 | 0.27 | 153 | 1/2 |
| Riverwood | 47.0 | 0.38 | 0.46 | 113 | 2/2 |
| Breezehome | 68.2 | 0.61 | 1.16 | 23 | none |

Re-run the benchmark for today's numbers: they are in
`reference-places-navmesh-last.txt` and the baseline.

### How it is kept and compared

The benchmark has files of its own next to the baseline of the places, so
that the baseline of the places never has to change for it:

| File | What it holds |
|---|---|
| `reference-places-navmesh-baseline.json` | The baseline of the benchmark |
| `reference-places-navmesh-last.json` | The last run |
| `reference-places-navmesh-last.txt` | The last run, to read |

- No benchmark baseline yet (an older setup of the tool): the run is kept
  as the baseline and nothing fails.
- A place or a score the baseline does not have is told ("not in the
  baseline yet") and does not fail; `--accept` keeps it.
- A score that differs fails like a change of the places, with the line
  `better` or `worse` and both numbers, until `--accept` keeps the run.
- New numbers in the records (`NavmeshQuality` and `PlaceQuality` read with
  defaults): a baseline written before a number existed still reads, and
  a number that is new compares as a change only where the old file held it.
  A baseline that cannot be read at all fails with the file named, instead
  of being replaced unseen.
