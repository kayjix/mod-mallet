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
- Solitude harbour (East Empire Company Warehouse, Tamriel -16,22)
- Riften Stables (Tamriel 42,-23) and the tower of the Rift Retreat (Tamriel
  19,-18): two places where a later mod took a mod's paths away. What is
  summed up here is what the views draw; how their paths are repaired is
  measured by the probes of the paths book
  (`cargo test -p mallet-engine --release --lib -- --ignored --nocapture
  fix_checks laid_places`).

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

The harbour of Solitude (package 16) is a place of its own: *Solitude
harbour (East Empire Company Warehouse)*, Tamriel -16,22. Besides the sums
above it says what the harbour rule of
[Map collisions](../features/map-collisions.md) would carry along with the
boats there: a line with how many things can go along at all (places for
characters, placed characters, markers), a line for all ship parts as one
group, and one for each model of a ship or boat with how many of each its
placed copies carry (`mallet_engine::carried_by_boats`; each copy counts as
a group of its own). The first run of a new place fails against the
baseline ("new place") until it is accepted.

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
`navmesh_gen`, `navmesh_repair/generate.rs`) is measured on the game's own
cells, so that a change to it shows as better or worse in numbers. After the
places above, `reference-places` runs `mallet_engine::navmesh_benchmark` and
prints a block per cell. Skip it with `--no-navmesh` (it reads the game's
plugins and takes about two minutes in a release build).

It reads **the game's own plugins only** (`AreaReader::official_only`), so
mods installed do not change the numbers; models that the game folder holds
as loose files still count. The cells (`benchmark_places` in
`xtask/src/reference_places.rs`):

- Whiterun, the city: Tamriel 5,-2;
- Whiterun, stables and gate: Tamriel 4,-3;
- Whiterun, the plains east of the gate: Tamriel 6,-2;
- Riverwood: Tamriel 7,-3;
- Breezehome, a small house: the interior `WhiterunBreezehome`.

Seven more were added on 2026-12-18 and are **not** among the cells the
generator was tuned on; they differ in kind from the five:

- Windhelm, a city of stone: Tamriel 32,9;
- Heljarchen Hall, snowy hills with boulders: Tamriel 7,9;
- Falkreath, a pine wood: Tamriel -8,-13;
- Markarth's outskirts, mountain and stone: Tamriel -42,0;
- Nightgate Inn, a snowy slope: Tamriel 18,11;
- Mzinchaleft, a Dwemer ruin: the interior `Mzinchaleft01`;
- Dragonsreach, a Nordic hall: the interior `WhiterunDragonsreach`.

Tune a rule on the five and check it on these; a rule that wins on the five
and loses on the seven is a fit to the five. Keep the mean of the five and the
mean of the seven apart when reporting.

Each is run twice:

- **from scratch**: the generator is given the models' collision and the land
  and none of Bethesda's paths, as for a cell a mod made without any. It makes
  whole new meshes for the cell (`generate`, ADR 0119), with door triangles for
  the doors there, and the benchmark takes them as they are
  (`generated_meshes`). The doors and markers standing in the cell
  are handed over as the cell's own whatever worldspace the game files them
  in (Whiterun's belong to `WhiterunWorld`, its paths to Tamriel), as the
  score counts them by where they stand (`in_this_place`; since 2026-12-17).
- **regrown**: the paths in the middle of the cell (half its side; inside,
  the middle half of what the mesh covers) are cut out of Bethesda's, the
  objects standing there are handed over as new ones, and what it lays
  joins what is left (`join`).

Items, lights and plants are left out of what stops paths, as the Creation Kit
does it; a model without collision stops nobody. In an interior the doors are
left out too (they open).

What is measured, against Bethesda's mesh of the same square
(`crates/mallet-analysis/src/navmesh_quality.rs`):

| Number | Meaning |
|---|---|
| triangles | generated of Bethesda's, in the square |
| area | ground covered by the generated paths over ground covered by Bethesda's (1 is the same amount) |
| overlap | intersection over union on a grid of 32-unit columns, a column counting as the same where heights differ by at most 40 (one step) |
| walls | mean distance between the edges that end the paths (walls, drops) of both, both ways, in game units; each at most 256 |
| reach | doors and map markers the game's paths reach that the generated paths reach too (`reach_spots_in_main_net`: a spot counts where it stands on the largest connected part of the paths, by triangles; a door on a small net of its own is cut off, for the game's meshes and the generated ones alike; since 2026-12-18, before every triangle with a way out was a source) |
| score | 0 to 100: overlap 50 %, walls 25 % (nothing at 128 units apart or more), reach 25 %; a part that cannot be measured (no walls, no doors or markers there) is left out and the rest counts in full |

The numbers on the reference machine, from scratch and regrown. When the
benchmark was added (the builder of ADR 0118; from scratch it laid nothing):

| Place | From scratch | Regrown |
|---|---|---|
| Whiterun, the city | 0.0 | 40.2 |
| Whiterun, stables and gate | 0.0 | 45.5 |
| Whiterun, plains east of the gate | 0.0 | 18.6 |
| Riverwood | 0.0 | 46.1 |
| Breezehome | 0.0 | 66.7 |

With the generator of ADR 0119 (2026-12-16):

| Place | From scratch | Overlap | Area | Walls | Reach | Regrown | Overlap | Area | Walls | Reach |
|---|---|---|---|---|---|---|---|---|---|---|
| Whiterun, the city | 58.2 | 0.47 | 1.75 | 47 | 9/12 | 62.4 | 0.49 | 0.97 | 62 | 3/3 |
| Whiterun, stables and gate | 63.7 | 0.65 | 1.14 | 97 | 4/4 | 72.4 | 0.69 | 1.19 | 62 | 4/4 |
| Whiterun, plains east of the gate | 55.0 | 0.48 | 1.38 | 55 | 6/9 | 65.9 | 0.56 | 1.04 | 61 | 2/2 |
| Riverwood | 92.8 | 0.96 | 0.99 | 26 | 4/4 | 88.2 | 0.89 | 0.98 | 32 | 2/2 |
| Breezehome | 77.5 | 0.64 | 1.02 | 23 | 5/5 | 65.2 | 0.57 | 1.08 | 23 | none |

What keeps the scores down: ground between buildings that Bethesda left out
by hand (the generated area is 1.0 to 1.8 times theirs and the overlap counts
both), the doors of a city that no group of paths reaches in a mesh of one
cell, and walls where a mod's or the game's building has a doorway or a gap
narrower than 48 units.

Since then (2026-12-17, package 17) the generator lays interior points every 48 columns instead of 16: the triangles fall by 30 % (9,814 instead of 14,017 on the five cells from scratch; Bethesda 2,667) and the scores stay (from scratch 58.1, 63.3, 55.0, 92.8, 77.5, mean 69.4; regrown 62.2, 72.8, 65.9, 88.3, 65.2). The audit fixes of 2026-12-17 changed how a build is refused and written, not what the generator lays.
Then (2026-12-17, W4, generator quality) the benchmark hands the generator the doors standing in the cell (the city went from 9 to 12 of 12 doors reached, the plains from 6 to 7 of 9; mean 71.1), land steeper than 36 degrees is no floor, outlines and heights are simplified further, small regions and slivers between levels are left out: from scratch 66.8, 66.0, 58.4, 92.9, 77.4, **mean 72.3** (target 75 not reached, see the feature book of paths), regrown 62.8, 74.0, 65.8, 87.9, 66.0 (mean 71.3), 5,781 triangles from scratch (2.1 times Bethesda's 2,747).
Then (2026-12-18, W4, sixth round) the reach counts the largest connected part only (the five from scratch: city 73.4 with 10/12 doors, stables 67.8, plains 64.0 with 6/9, Riverwood 92.6, Breezehome 77.0, **mean 75.0**, before 77.5), seven cells were added (Windhelm 65.7, Heljarchen Hall 49.0, Falkreath 55.8, Markarth 71.0, Nightgate 76.8, Mzinchaleft 59.5, Dragonsreach 72.6; mean 64.3; all twelve 68.8; regrown 67.7, 45.4, 54.7, 35.1, 73.6, 74.2, 87.6 and for the five 62.8, 74.2, 65.9, 88.8, 66.0), and the generator no longer leaves roofed regions and woods out inside (see the feature book). Triangles 13,871 against Bethesda's 8,390 (1.65 times).
Re-run the benchmark for today's numbers: they are in
`reference-places-navmesh-last.txt` and the baseline.

**What the benchmark does not measure.** It runs the generator on the game's
own plugins only, so it says nothing about a region laid anew over a mod's
conflict (the cut and join of [Paths characters walk](../features/paths.md)),
about the ratings *good*, *okay* and *experimental*, or about `NAVI`. Those are
looked at by the probes below. Nothing the generator makes has been tried in
the game.

### Looking at a run

Two environment variables are aids for a developer tuning the generator; both
only read:

| Variable | Effect |
|---|---|
| `MALLET_BENCHMARK_ONLY=<text>` | `reference-places` runs only the benchmark and only the places whose name holds the text (about 25 seconds for a place) |
| `MALLET_BENCHMARK_PICTURES=<folder>` | writes, per place and run, a picture seen from above (the game's paths red, the generated blue, both white; violet where a generated triangle lies more than 120 units over the land) and `.heights.png` with both coloured by height, and prints how far the generated paths lie above or below the game's where both cover a spot |

### Judging speed place by place (`--runs`)

The scores are the same on every run (the generator is deterministic, see the
book of paths), but the times are not: other programs and the other cores of
the machine change them by a tenth or more. One run of one place says little.
`--runs N` makes each of the two runs of each place `N` times (1 to 99; the
default is 1, so the normal command stays as fast) and prints the **median of
every stage** over the runs, place by place:

```powershell
cargo xtask reference-places --runs 5
```

- The scores and the comparison with the baseline are those of the first run
  of each place; the other runs are only timed. Each of them must give the
  same numbers as the first: a place where they do not says so (`THE RUNS DID
  NOT GIVE THE SAME NUMBERS`), which would be a bug of the generator.
- The block *Where the generator's time went* gives, for each place, the stages
  with their shares of the whole build, the median of each stage on its own
  (so the total is the median of the totals, not the sum of the medians) and
  the fastest and slowest whole build.
- *Generator time per place* is one line per place: the median of the whole
  build and of the *regions* step (floors, erosion, regions, the drop of small
  ones), from scratch and regrown, in milliseconds. It is kept in
  `reference-places-navmesh-medians.txt` and never compared with a baseline.
- To compare two builds of the generator, build both, run them one after the
  other (old, new, old, new) with the same `--runs`, and compare the medians
  of the same place: a single pair of runs says nothing about a difference of
  a few per cent.

### How it is kept and compared

The benchmark has files of its own next to the baseline of the places, so
that the baseline of the places never has to change for it:

| File | What it holds |
|---|---|
| `reference-places-navmesh-baseline.json` | The baseline of the benchmark |
| `reference-places-navmesh-last.json` | The last run |
| `reference-places-navmesh-last.txt` | The last run, to read |
| `reference-places-navmesh-times.txt` | Where the generator's time went, per place and stage |
| `reference-places-navmesh-medians.txt` | The generator's median time per place (`--runs`) |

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

## Probes beside it

Tests that read the real setup are marked `#[ignore]` and run by hand. They
only read; what they print names the user's plugins and stays out of the
repository. They are not part of `cargo xtask ci` and not of this command.

| Command | What it shows |
|---|---|
| `cargo test -p mallet-engine --release --test relay_probe -- --ignored --nocapture` | Lays the paths of every place where two nets lie over each other anew, in memory (a scan of about two minutes first), and prints the check and the rating of each |
| `cargo test -p mallet-engine --release --lib stacked_proofs -- --ignored --nocapture` | The stacked places laid anew, one line each (rating, proof, given back, new triangles over kept old ones, places lost); fails if any new triangle lies over an old one that stays. `STACKED_ONLY=<text>` limits it to places whose name holds the text. Two runs print the same lines (apart from the times) |
| `cargo test -p mallet-formats-bethesda --lib probe -- --ignored --nocapture` | The collision of models read from a folder (`MALLET_PROBE_MESHES`) or an archive (`MALLET_PROBE_BSA`) |
| `cargo test -p mallet-formats-bethesda navi_ -- --ignored --nocapture` | The navigation info map of `Skyrim.esm` read and written back, and each entry rebuilt from its mesh |
| `cargo test -p mallet-formats-bethesda cover_probe -- --ignored --nocapture` | What the cover word of the game's triangles proves |

The numbers they gave are in the book of paths.
