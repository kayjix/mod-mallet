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
