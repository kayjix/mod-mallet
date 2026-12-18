# 0124 The tile engine, its caches and its threads

- Status: accepted
- Date: 2026-12-18
- Read now: [Paths characters walk](../features/paths.md) describes how this works today ([ADR 0108](0108-feature-books-describe-the-app.md))

## Context

"Mallet your world" judges the navigation meshes of many places, up to every
cell of the world, where the app until now looked at one place at a time. On
the reference setup (379 plugins, 24 cores) the measurements of 2026-12-18
say what that costs: about 95 percent of one cell's cost is reading all the
plugins again, one read for a whole region costs a thirtieth of that per
cell, and the plugin readers (`AreaReader`) keep lazy caches behind `&mut
self`, so they cannot be shared between threads. The feature needs things the
app does not do yet:

- work on many cores, without making the game or the window stutter, and
  never as a permanent loop;
- results that are kept, so that a second run only redoes places whose
  inputs changed, and a cheap check after a scan of which places changed;
- both of those are a new kind of file Mod Mallet writes, which makes this a
  decision of its own ([ADR 0108](0108-feature-books-describe-the-app.md)).

## Decision

1. **A tile engine in `mallet-engine`** (`world/`). A run reads the setup
   once, serially, for the whole scope (the one part that is not parallel);
   it then judges the cells in parallel from that read. A tile owns 4x4
   cells by default (2 to 16) and reads one more ring of cells around them
   (the halo). The detection is a pure function of one cell
   (`CellDetector`, `CellInput` to `CellDetection`) that looks at nothing
   but the cell's own data and the objects and land of its ring, so equal
   input gives equal output. The audit of the meshes (`mallet-analysis`)
   plugs in behind that trait; analyses still depend on `mallet-core` only
   and the engine is the only place that wires them to the readers.
2. **The concurrency rule.**
   - Work starts only when the user asks, and ends: the workers are
     `std::thread::scope` threads that exist for the length of one run.
     Nothing waits in the background, nothing runs in a loop, nothing
     starts by itself after a scan.
   - The number of workers is capped: half of the logical cores by default,
     two for "few", every core only when asked for, an exact number
     otherwise; held back further by an optional memory budget (110 MB a
     worker beyond what the one read holds); never more than there are
     tiles to do. The workers ask the system for the lowest priority.
   - Whatever the workers share is immutable: the snapshot of the read, and
     the surfaces of the models, which are read once per run behind a
     `OnceLock` per model. No lock is held while a cell is judged. The
     plugin readers stay on the one reading thread; the app's global
     `Mutex<AreaReader>` is not used.
   - Stop and pause take effect between two cells; what was finished is
     kept, and the next run goes on from there. A cell whose detection
     panics has no result; the run goes on.
   - Repairs (a later package) run tile by tile in four colours of a 2x2
     checkerboard, the colours one after the other, within a colour in the
     order (priority, place, column, row), each finished tile a fixed edge
     for the next colour. The same input gives the same bytes on any number
     of threads.
3. **Two kinds of file, both caches** (new, written by the engine only):
   - `%LOCALAPPDATA%\mod-mallet\world\<game>\<place>\tile-<size>-<x>_<y>.json`:
     the results of the cells of one tile, each with the hash it was judged
     under;
   - `%LOCALAPPDATA%\mod-mallet\world\<game>\<place>\fingerprints.json`:
     for each cell the hashes of what it looked like when it was judged,
     the detector's version and the stamp of the plugins.

   They live in the app's own data folder beside `cache.sqlite` and the
   logs, never in a game, mod or mod manager folder. A file is written
   whole under another name and then moved into place, so a stopped or
   crashed run never leaves half a file; a file that cannot be read is
   treated as missing. Deleting the folder only makes the next run do the
   work again. Tile files are written by the worker that did the tile (one
   writer each); the fingerprint files by the run, after the workers.
4. **What a fingerprint holds.** Per cell: each plugin's version of each
   navigation mesh (hashed by content, listed by the plugin's name), the
   objects, the land, the places characters walk to, and which plugin's
   version of each mesh wins; with the detector's version and the objects
   and land of the ring of neighbours. No load position and no full form ID
   goes in. A reordering that leaves every winner as it was changes nothing;
   a winner that changes counts as a changed input. The hash is a fixed
   128-bit FNV-1a of our own (it is written to disk and must not change with
   a Rust version).
5. **The check after a scan** (`changed_since`) never judges. It reads the
   cells the fingerprint store knows, hashes them and compares; if the
   plugins are the same files in the same order as at the last run (names,
   sizes and times) it reads nothing.
6. **One dependency**, `thread-priority`, for the lowest thread priority,
   which the standard library does not offer. Our code stays free of
   `unsafe` (the crate keeps its system calls inside); it passes `cargo
   deny check` and brings in only crates the tree already has.

## Consequences

- A run of the world is bounded by the one serial read (15 to 17 s for every
  mod-touched cell of Tamriel on the reference setup) plus the judging, which
  scales to about three times with the system's allocator and stops there
  (the measurements). A second run with nothing changed pays the read to
  know the fingerprints; the check after a scan does not.
- The cell is the unit that is kept, the tile the unit that is scheduled:
  changing the tile size changes the files' names but not a result.
- Model files are not part of a fingerprint (hashing them would mean
  reading them). A replaced mesh with the same path is not noticed by the
  cache; a forced run (`force`) judges everything again.
- A detector must not depend on anything beyond the ring of one cell, or the
  cache would not notice a change there.
- The files add a few megabytes for the whole of Tamriel; they are removed
  with the rest of the app's data.

## Alternatives considered

- **`rayon`.** A work-stealing pool would do the splitting, but not the
  pause, stop and fixed order that the feature needs, and it keeps threads
  alive between runs. A scope of threads with an atomic counter (the pattern
  of the archive unpacker) is enough.
- **Keeping the results in the SQLite cache.** `Store` is `Send` only and
  one writer at a time; the workers would queue on it, and the tile results
  are bulk data that is read and written whole. One file per tile has one
  writer and can be deleted alone.
- **A reader per worker.** Each would open the plugins (59 ms) and read the
  bases again (90 to 160 ms) and the whole read would be repeated for each
  tile (673 ms a cell at 1x1, 84 at 4x4, against 0.5 for one read of the
  world). One serial read is cheaper than any number of parallel ones.
- **Tiles of 6x6 as the concept proposed.** The in-object test has no
  spatial index, so the cost per cell grows with the tile (44 ms at 6x6, 36
  at 4x4, 89 at 12x12). Four is also what the repairs need (seams of 48 to
  160 units, building boxes of one or two cells).
- **A scalable global allocator (`mimalloc`).** Measured to give more than
  any threading (the scan 74 s to 47 s, the engine four times as fast) but
  it changes every shell; not decided here, left for a record of its own
  ([ADR 0125](0125-mimalloc-is-the-allocator-of-the-shells.md) decided it).
  it changes every shell; not decided here, left for a record of its own.

## Changed on 2026-12-18: the game alone as a second scene

The contract of the detector and of a fingerprint grew; the rest stands.

- **The detector gets two scenes.** `CellInput::official` is the same cell
  as the game alone has it (the official plugins, no mod): the versions of
  the meshes they use, their land, and the objects of the cell and its ring.
  The reader looks at the game alone once per run, in one more batch read of
  the official plugins on its own reader, and keeps it as a *difference* to
  the setup's data (`OfficialCell`: the mesh versions by their place in the
  cell's list, the land where it differs, the objects a mod added or changed
  and the game's own versions of them), so that a cell no mod touches holds
  almost nothing. The audit judges the second scene only for a cell where it
  found something, and leaves out what the game's own version of the mesh has
  too (`CellDetection::inherited` counts it). A detector still must not look
  beyond the ring of the cell.
- **The detector gets the land of the ring.** `CellInput::ring_ground` and
  `OfficialInput::ring_ground` hold the land of the eight cells around (the
  fingerprint already carried it): a path near the edge of a cell can lie over
  a neighbour's land. The reader keeps only the land of the worldspace
  itself, not that of a worldspace standing on its land.
- **The detector gets what no cut may come close to.** `CellInput::anchors`
  holds the activators, start points of placed characters and markers of the
  cell and its ring; they are part of the cell's fingerprint
  (`InputKind::Anchors`) and of the ring's. With the land of the ring this
  makes the detector's version `audit-4`.
- **What a fingerprint holds** now includes that difference: the objects
  the game alone has that the setup does not have as they are (and the other
  way round) go into the hash of the cell's objects, the game's land where it
  differs into the hash of its land, and which version of each mesh the game
  alone uses into the winners. The ring of neighbours carries them with the
  objects and the land.
- **Read once, not twice.** The measurements (book of the paths, *The tile
  engine*) put the extra read at about 7 s next to the setup's own 12 s on
  the reference setup, almost all of it parsing `Skyrim.esm` again; on a
  thread beside the other read the two were slower than one after the other
  (the system's allocator), so it runs after it.
- **The in-object test has a spatial grid.** `Solids` (the test the older
  detector and the repairs use) sorts its surfaces into a grid as the audit
  did already (`mallet-analysis`, `spatial.rs`), so the cost per cell no
  longer grows with the tile (the measured numbers are in the book). The
  alternative *Tiles of 6x6* above was decided on the numbers before it.
