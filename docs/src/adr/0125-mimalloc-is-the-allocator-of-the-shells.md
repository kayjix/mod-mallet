# 0125 mimalloc is the allocator of the two shells

- Status: accepted
- Date: 2026-12-18
- Read now: [Scan and findings](../features/scan-and-findings.md) says what a scan costs today ([ADR 0108](0108-feature-books-describe-the-app.md))

## Context

[ADR 0124](0124-the-tile-engine-and-its-files.md) measured that the system
allocator of Windows is what stops threads from scaling: pure arithmetic
scales 20 times on 24 threads, while a pass over plugins, which allocates a
record at a time, scales 1.0 to 2.7 times, even from memory. It left the
global allocator "for a record of its own", because it touches every shell.
This is that record.

The same day the scan was made faster without threads (a plugin's string
table is read once, and found by an index of archive paths, not by walking
every path of every archive; two analyses share the pairs of mods that
duplicate each other). The allocator is the second half: the scan reads
hundreds of plugins and the tile engine runs workers, and both are
allocation-heavy.

Measured on the reference setup (379 plugins, 24 logical cores, release
build, a copy of the app's cache, warm, nothing else running; the median of
three runs of `mallet scan --format json --cache <copy>`, the process
started and timed from outside):

| Build | Scan | Peak working set |
|---|---|---|
| before | 74.6 s (76.5, 74.6, 74.4) | 1,916 MB |
| string tables read once, twins shared | 45.1 s (45.9, 45.1, 45.1) | 1,920 MB |
| and mimalloc | 35.5 s (34.2, 36.5, 35.5) | 1,974 MB (1,938 to 2,116) |

The report of the scan is the same in all three builds. (Terrain heights and
water of a few worlds had differed between two runs of one build; that was a
hash-map order in `terrain::Collector::finish`, fixed the same day, see
[Scan and findings](../features/scan-and-findings.md).)

## Decision

1. **`mimalloc` is the `#[global_allocator]` of the two programs**: the
   `mallet` command (`crates/mallet-cli/src/main.rs`) and the desktop app
   (`apps/desktop/src-tauri/src/main.rs`). The static is a declaration, not
   logic, so the rule that the shells contain none is kept. Default features
   of the newest version (0.1.52 at this date, mimalloc 2.x); it is declared
   once in `[workspace.dependencies]`.
2. **Nothing else changes allocator.** The libraries, the tests, the probes
   and the fuzz targets (`fuzz/`, a workspace of its own) keep the system
   allocator, so a test that measures allocation or a fuzzer that wants the
   system's behaviour sees it. A probe that wants to compare the two adds
   `mimalloc` as its own dev-dependency and the two lines of the header of
   `crates/mallet-engine/tests/world_probe.rs`; it is not done in the
   repository.
3. **The allocator is not a setting.** There is no switch to turn it off and
   no second code path; a build either has it or it does not.

## Consequences

- The scan of the reference setup takes 35.5 s instead of 45.1 s (and 74.6 s
  before the string tables and the twin pairs were fixed). The scaling of the
  tile engine (about 5.7 times on 24 threads instead of about 3) was measured
  in the experiment of [ADR 0124](0124-the-tile-engine-and-its-files.md) and
  not measured again for this record. The desktop app was compared by the
  size of its program only; no scan was run inside it (its scan code is the
  command's).
- A C build: `libmimalloc-sys` compiles mimalloc with `cc`; the bundled
  SQLite of `rusqlite` needs a C compiler already (a C compiler is on every machine that builds
  the app). `cargo deny check` passes (licence MIT). The lock file gained
  two packages (`mimalloc`, `libmimalloc-sys`) and nothing moved.
- Size of the programs (release, stripped, LTO): `mallet.exe` 18,749,952 to
  18,798,080 bytes (+48 KB, +0.3 percent); `mallet-desktop.exe` 33,691,136 to
  33,684,992 bytes (-6 KB, within what linking moves around).
- Memory: the peak working set of a scan is 1,920 MB with the system
  allocator and 1,974 MB with mimalloc (3 percent more; once 2,116 MB, 10
  percent): mimalloc keeps freed pages for the threads that freed them and
  gives them back later. A user with 8 GB sees no difference they can feel.
- A bug in mimalloc becomes a bug of Mod Mallet. The crate is widely used
  (it is the allocator of many Rust programs on Windows); a build with the
  static commented out is the first thing to try when memory is corrupted.
- Anything that looks at the process from outside and expects the system
  heap (a debugger's heap view, Application Verifier) sees mimalloc's
  pages instead.

## Alternatives considered

- **Threads over the existing reads, no new allocator.** The plugin pass
  scales 1.0 to 2.7 times with the system allocator, so threads would have
  bought little for a lot of structure; the allocator makes the same code
  scale.
- **Another allocator (`jemalloc`, `snmalloc`).** `jemalloc` has no good
  Windows support; `snmalloc` needs a C++ build. mimalloc is C, builds with
  `cc`, and is the one that was measured.
- **An allocator inside the engine, for one run only (a bump arena).** The
  readers allocate through `Vec` and `String` everywhere; an arena would
  mean threading a parameter through every parser. A global allocator needs
  two lines.
- **Leaving it out.** The scan's speed is what a user waits for after every
  change of the setup.
